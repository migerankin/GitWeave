//! Cherry-pick：把一个或多个提交复制到目标分支尖端。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

pub fn cherry_pick(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let target = req
        .target_branch
        .clone()
        .ok_or_else(|| "缺少目标分支".to_string())?;
    git::validate_ref_name(&target)?;
    validator::require_local_branch(facts, &target)?;

    let commits = req.commit_hashes();
    if commits.is_empty() {
        return Err("缺少要 Cherry-pick 的提交".into());
    }

    let mut ordered: Vec<String> = vec![];
    for hash in commits {
        git::validate_hash(&hash)?;
        if !git::commit_exists(root, &hash) {
            return Err(format!("提交不存在：{}", validator::short(&hash)));
        }
        let parents = git::lines(root, &["rev-list", "--parents", "-n", "1", hash.as_str()]);
        let parent_count = parents.first().map(|l| l.split_whitespace().count() - 1).unwrap_or(0);
        if parent_count > 1 {
            return Err(format!(
                "提交 {} 是 Merge Commit，Cherry-pick 需要指定 mainline，当前版本不支持",
                validator::short(&hash)
            ));
        }
        ordered.push(hash);
    }

    for i in 1..ordered.len() {
        if !git::is_ancestor(root, &ordered[i - 1], &ordered[i]) {
            return Err("批量 Cherry-pick 要求提交在同一分支上连续，且按从旧到新排列".into());
        }
    }

    let target_tip = git::branch_tip(root, &target)
        .ok_or_else(|| format!("分支不存在：{}", target))?;

    let mut to_apply: Vec<String> = vec![];
    for hash in ordered {
        if git::is_ancestor(root, &hash, &target_tip) {
            draft.info(format!(
                "{} 已包含在 {} 中，将跳过",
                validator::short(&hash),
                target
            ));
        } else {
            to_apply.push(hash);
        }
    }
    if to_apply.is_empty() {
        return Err(format!("所选提交已全部包含在 {} 中", target));
    }

    let current_is_target = facts.current_branch.as_deref() == Some(target.as_str());
    draft.title = format!(
        "Cherry-pick {} 个提交到 {}",
        to_apply.len(),
        target
    );
    draft.source = Some(validator::short(&to_apply[0]));
    draft.target = Some(target.clone());
    draft.risk_level = "medium".into();
    draft.requires_clean_worktree = true;
    draft.needs_preview = true;
    draft.affected_commits = to_apply.clone();
    draft.branch_change(&target, "move", Some(target_tip.clone()), None);

    if !current_is_target {
        draft.cmd(&["checkout", target.as_str()], "切换到目标分支");
    }
    for hash in &to_apply {
        draft.cmd(
            &["cherry-pick", hash.as_str()],
            &format!("复制提交 {}", validator::short(hash)),
        );
    }
    if !current_is_target {
        draft.restore_checkout(facts, &target);
    }

    Ok(())
}

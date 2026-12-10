//! Revert：生成抵消某次提交内容的新提交。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

pub fn revert(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let commit = req
        .commit
        .clone()
        .or_else(|| facts.head.clone())
        .ok_or_else(|| "缺少要 Revert 的提交".to_string())?;
    git::validate_hash(&commit)?;
    if !git::commit_exists(root, &commit) {
        return Err(format!("提交不存在：{}", validator::short(&commit)));
    }

    let parents = git::lines(root, &["rev-list", "--parents", "-n", "1", commit.as_str()]);
    let parent_count = parents
        .first()
        .map(|l| l.split_whitespace().count() - 1)
        .unwrap_or(0);
    if parent_count > 1 {
        return Err("Merge Commit 的 Revert 需要指定 mainline，当前版本不支持".into());
    }

    let head = facts.head.clone().ok_or_else(|| "仓库还没有任何提交".to_string())?;

    draft.title = format!("Revert 提交 {}", validator::short(&commit));
    draft.source = Some(validator::short(&commit));
    draft.target = Some(head.clone());
    draft.risk_level = "medium".into();
    draft.requires_clean_worktree = true;
    draft.needs_preview = true;
    draft.affected_commits.push(commit.clone());
    draft.cmd(
        &["revert", "--no-edit", commit.as_str()],
        "生成反向提交抵消该提交的改动",
    );

    if !git::is_ancestor(root, &commit, &head) {
        draft.warn("该提交不在当前分支的历史中，Revert 可能产生额外的冲突或不符合预期");
    }

    Ok(())
}

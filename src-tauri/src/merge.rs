//! Merge：区分 Fast-forward 与真正的 Merge Commit。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

pub fn merge(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let source = req.branch.clone().ok_or_else(|| "缺少源分支".to_string())?;
    let target = req
        .target_branch
        .clone()
        .ok_or_else(|| "缺少目标分支".to_string())?;
    git::validate_ref_name(&source)?;
    git::validate_ref_name(&target)?;
    if source == target {
        return Err("不能把分支合并到自身".into());
    }
    validator::require_local_branch(facts, &source)?;
    validator::require_local_branch(facts, &target)?;

    let source_tip = git::branch_tip(root, &source)
        .ok_or_else(|| format!("分支不存在：{}", source))?;
    let target_tip = git::branch_tip(root, &target)
        .ok_or_else(|| format!("分支不存在：{}", target))?;

    if git::is_ancestor(root, &source_tip, &target_tip) {
        return Err(format!("{} 已包含 {} 的全部提交，无需合并", target, source));
    }

    let ff_possible = git::is_ancestor(root, &target_tip, &source_tip);
    let no_ff = req.no_ff.unwrap_or(false);
    let target_is_current = facts.current_branch.as_deref() == Some(target.as_str());

    draft.title = format!("合并 {} → {}", source, target);
    draft.source = Some(source.clone());
    draft.target = Some(target.clone());
    draft.requires_clean_worktree = true;
    let range = format!("{}..{}", target, source);
    draft.affected_commits =
        git::lines(root, &["rev-list", "--max-count=200", range.as_str()]);
    draft.branch_change(&target, "move", Some(target_tip.clone()), None);

    if !target_is_current {
        draft.cmd(&["checkout", target.as_str()], "切换到目标分支");
    }

    if no_ff {
        draft.risk_level = "medium".into();
        draft.needs_preview = true;
        draft.cmd(
            &["merge", "--no-ff", "--no-edit", source.as_str()],
            "创建 Merge Commit",
        );
    } else if ff_possible {
        draft.risk_level = "low".into();
        draft.info("目标分支落后且可以快进，将执行 Fast-forward，不会创建 Merge Commit");
        draft.cmd(
            &["merge", "--ff-only", "--no-edit", source.as_str()],
            "快进合并",
        );
    } else {
        draft.risk_level = "medium".into();
        draft.needs_preview = true;
        draft.cmd(&["merge", "--no-edit", source.as_str()], "合并并创建 Merge Commit");
    }

    if !target_is_current {
        draft.restore_checkout(facts, &target);
    }

    if !ff_possible && !no_ff {
        draft.info("两条分支都有独立提交，将产生真正的 Merge Commit（两个父提交）");
    }

    Ok(())
}

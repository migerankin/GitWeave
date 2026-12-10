//! Reset 与"移动分支指针"（Fast-forward / 回退）。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

fn dropped_count(root: &Path, from: &str, to: &str) -> u32 {
    let spec = format!("{}..{}", to, from);
    match git::exec(root, &["rev-list", "--count", spec.as_str()]) {
        Ok(text) => text.trim().parse::<u32>().unwrap_or(0),
        Err(_) => 0,
    }
}

pub fn reset(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let branch = req.branch.clone().ok_or_else(|| "缺少分支".to_string())?;
    let commit = req.commit.clone().ok_or_else(|| "缺少目标提交".to_string())?;
    git::validate_ref_name(&branch)?;
    git::validate_hash(&commit)?;
    validator::require_local_branch(facts, &branch)?;
    if !git::commit_exists(root, &commit) {
        return Err(format!("提交不存在：{}", validator::short(&commit)));
    }

    let mode = req.reset_mode.clone().unwrap_or_else(|| "mixed".to_string());
    if !["soft", "mixed", "hard"].contains(&mode.as_str()) {
        return Err(format!("Reset 模式非法：{}", mode));
    }

    let tip = git::branch_tip(root, &branch).ok_or_else(|| format!("分支不存在：{}", branch))?;
    if tip == commit {
        return Err("分支已指向该提交".into());
    }

    let is_current = facts.current_branch.as_deref() == Some(branch.as_str());
    let dropped = dropped_count(root, &tip, &commit);

    draft.title = format!("Reset {} 到 {}", branch, validator::short(&commit));
    draft.source = Some(branch.clone());
    draft.target = Some(commit.clone());
    draft.affected_commits.push(commit.clone());
    draft.branch_change(&branch, "move", Some(tip.clone()), Some(commit.clone()));

    if is_current {
        match mode.as_str() {
            "hard" => {
                draft.risk_level = "high".into();
                draft.requires_clean_worktree = true;
                if !req.allow_dangerous.unwrap_or(false) {
                    draft.error(
                        "Hard Reset 属于高风险操作（会丢弃工作区改动），默认禁止执行。如确认请显式启用高风险操作",
                    );
                }
                draft.warn(format!(
                    "Hard Reset 将把分支回退 {} 个提交，并丢弃工作区未提交改动的差异",
                    dropped
                ));
                draft.cmd(
                    &["reset", "--hard", commit.as_str()],
                    "强制重置分支与工作区",
                );
            }
            "soft" => {
                draft.risk_level = "medium".into();
                draft.warn(format!(
                    "Soft Reset 将回退 {} 个提交，改动会保留在暂存区",
                    dropped
                ));
                draft.cmd(
                    &["reset", "--soft", commit.as_str()],
                    "只移动分支指针，保留暂存区",
                );
            }
            _ => {
                draft.risk_level = "medium".into();
                draft.warn(format!(
                    "Mixed Reset 将回退 {} 个提交，改动会保留在工作区",
                    dropped
                ));
                draft.cmd(
                    &["reset", "--mixed", commit.as_str()],
                    "移动分支指针并重置暂存区",
                );
            }
        }
    } else {
        draft.risk_level = "medium".into();
        draft.info("目标分支未被检出，只移动分支指针，工作区与暂存区不受影响");
        if !git::is_ancestor(root, &commit, &tip) && !git::is_ancestor(root, &tip, &commit) {
            draft.warn("目标提交与该分支已分叉，分支上原有的提交将不再被该分支引用");
        }
        draft.cmd(
            &["branch", "-f", branch.as_str(), commit.as_str()],
            "移动未检出分支的指针",
        );
    }

    Ok(())
}

pub fn move_branch(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let branch = req.branch.clone().ok_or_else(|| "缺少分支".to_string())?;
    let commit = req.commit.clone().ok_or_else(|| "缺少目标提交".to_string())?;
    git::validate_ref_name(&branch)?;
    git::validate_hash(&commit)?;
    validator::require_local_branch(facts, &branch)?;
    if !git::commit_exists(root, &commit) {
        return Err(format!("提交不存在：{}", validator::short(&commit)));
    }

    let tip = git::branch_tip(root, &branch).ok_or_else(|| format!("分支不存在：{}", branch))?;
    if tip == commit {
        return Err("分支已指向该提交".into());
    }

    let forward = git::is_ancestor(root, &tip, &commit);
    let is_current = facts.current_branch.as_deref() == Some(branch.as_str());

    draft.source = Some(branch.clone());
    draft.target = Some(commit.clone());
    draft.branch_change(&branch, "move", Some(tip.clone()), Some(commit.clone()));

    if is_current {
        if !forward {
            return Err(
                "当前分支指针不能直接回退到历史提交，请使用 Reset（Soft / Mixed）".into(),
            );
        }
        draft.title = format!("Fast-forward {} → {}", branch, validator::short(&commit));
        draft.risk_level = "low".into();
        draft.cmd(
            &["merge", "--ff-only", "--no-edit", commit.as_str()],
            "快进当前分支",
        );
        draft.info("快进不会产生新提交，也不会改写历史");
    } else {
        draft.title = format!("移动分支 {} → {}", branch, validator::short(&commit));
        draft.risk_level = if forward { "low".to_string() } else { "medium".to_string() };
        if !forward && !git::is_ancestor(root, &commit, &tip) {
            draft.warn("目标提交与该分支已分叉，分支原有提交将不再被引用");
        }
        if !forward {
            draft.warn(format!(
                "将回退分支指针，{} 个提交不再被该分支引用",
                dropped_count(root, &tip, &commit)
            ));
        }
        draft.cmd(
            &["branch", "-f", branch.as_str(), commit.as_str()],
            "移动分支指针",
        );
    }

    Ok(())
}

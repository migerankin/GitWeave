//! 分支类操作：切换、创建、删除、重命名。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

pub fn checkout(
    _root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    if let Some(branch) = req.branch.clone() {
        git::validate_ref_name(&branch)?;
        validator::require_local_branch(facts, &branch)?;
        if facts.current_branch.as_deref() == Some(branch.as_str()) {
            return Err(format!("已经位于分支 {} 上", branch));
        }
        draft.title = format!("切换到分支 {}", branch);
        draft.source = Some(branch.clone());
        draft.target = git::branch_tip(_root, &branch);
        draft.risk_level = "low".into();
        draft.cmd(&["checkout", branch.as_str()], "切换工作分支");
        return Ok(());
    }

    if let Some(commit) = req.commit.clone() {
        git::validate_hash(&commit)?;
        if !git::commit_exists(_root, &commit) {
            return Err(format!("提交不存在：{}", validator::short(&commit)));
        }
        draft.title = format!("检出提交 {}（Detached HEAD）", validator::short(&commit));
        draft.source = Some(commit.clone());
        draft.risk_level = "medium".into();
        draft.affected_commits.push(commit.clone());
        draft.cmd(&["checkout", "--detach", commit.as_str()], "检出提交并进入分离 HEAD");
        draft.warn("将进入 Detached HEAD 状态，此时的新提交不属于任何分支");
        return Ok(());
    }

    Err("缺少分支名或提交 Hash".into())
}

pub fn create(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let name = req.name.clone().ok_or_else(|| "缺少新分支名称".to_string())?;
    git::validate_ref_name(&name)?;
    if facts.local_branches.iter().any(|b| b == &name) {
        return Err(format!("分支已存在：{}", name));
    }
    let base = req
        .commit
        .clone()
        .or_else(|| facts.head.clone())
        .ok_or_else(|| "仓库还没有任何提交，无法创建分支".to_string())?;
    git::validate_hash(&base)?;
    if !git::commit_exists(root, &base) {
        return Err(format!("提交不存在：{}", validator::short(&base)));
    }

    draft.title = format!("在 {} 上创建分支 {}", validator::short(&base), name);
    draft.source = Some(name.clone());
    draft.target = Some(base.clone());
    draft.risk_level = "low".into();
    draft.affected_commits.push(base.clone());
    draft.branch_change(&name, "create", None, Some(base.clone()));
    draft.cmd(&["branch", name.as_str(), base.as_str()], "创建分支（不切换）");
    Ok(())
}

pub fn delete(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let name = req.branch.clone().ok_or_else(|| "缺少分支名称".to_string())?;
    git::validate_ref_name(&name)?;
    validator::require_local_branch(facts, &name)?;
    if facts.current_branch.as_deref() == Some(name.as_str()) {
        return Err("当前检出的分支不能删除".into());
    }

    let tip = git::branch_tip(root, &name).ok_or_else(|| format!("分支不存在：{}", name))?;
    let merged = match &facts.head {
        Some(head) => git::is_ancestor(root, &tip, head),
        None => false,
    };

    draft.title = format!("删除分支 {}", name);
    draft.source = Some(name.clone());
    draft.target = Some(tip.clone());
    draft.branch_change(&name, "delete", Some(tip.clone()), None);
    draft.affected_commits.push(tip.clone());

    if merged {
        draft.risk_level = "medium".into();
        draft.cmd(&["branch", "-d", name.as_str()], "删除已合并分支");
    } else if req.allow_dangerous.unwrap_or(false) {
        draft.risk_level = "high".into();
        draft.warn(format!(
            "分支 {} 包含未合并到当前 HEAD 的提交，强制删除会丢失这些提交",
            name
        ));
        draft.cmd(&["branch", "-D", name.as_str()], "强制删除未合并分支");
    } else {
        draft.risk_level = "high".into();
        draft.error(format!(
            "分支 {} 包含未合并提交，默认禁止删除。如确认丢弃这些提交，请显式启用高风险操作",
            name
        ));
    }

    Ok(())
}

pub fn rename(
    _root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let old = req.branch.clone().ok_or_else(|| "缺少原分支名称".to_string())?;
    let new = req.name.clone().ok_or_else(|| "缺少新分支名称".to_string())?;
    git::validate_ref_name(&old)?;
    git::validate_ref_name(&new)?;
    validator::require_local_branch(facts, &old)?;
    if facts.local_branches.iter().any(|b| b == &new) {
        return Err(format!("分支已存在：{}", new));
    }

    draft.title = format!("重命名分支 {} → {}", old, new);
    draft.source = Some(old.clone());
    draft.target = Some(new.clone());
    draft.risk_level = "low".into();
    draft.branch_change(&old, "rename", Some(old.clone()), Some(new.clone()));
    draft.cmd(&["branch", "-m", old.as_str(), new.as_str()], "重命名分支");
    Ok(())
}

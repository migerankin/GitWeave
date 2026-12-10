//! 标签操作。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

pub fn create(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let name = req.name.clone().ok_or_else(|| "缺少标签名称".to_string())?;
    git::validate_ref_name(&name)?;
    if git::tag_tip(root, &name).is_some() {
        return Err(format!("标签已存在：{}", name));
    }
    let commit = req
        .commit
        .clone()
        .or_else(|| facts.head.clone())
        .ok_or_else(|| "仓库还没有任何提交，无法创建标签".to_string())?;
    git::validate_hash(&commit)?;
    if !git::commit_exists(root, &commit) {
        return Err(format!("提交不存在：{}", validator::short(&commit)));
    }

    let message = req.message.clone().unwrap_or_default();
    draft.title = format!("在 {} 上创建标签 {}", validator::short(&commit), name);
    draft.source = Some(name.clone());
    draft.target = Some(commit.clone());
    draft.risk_level = "low".into();
    draft.affected_commits.push(commit.clone());

    if message.trim().is_empty() {
        draft.cmd(&["tag", name.as_str(), commit.as_str()], "创建轻量标签");
    } else {
        draft.cmd(
            &["tag", "-a", name.as_str(), "-m", message.as_str(), commit.as_str()],
            "创建附注标签",
        );
    }
    Ok(())
}

pub fn delete(
    root: &Path,
    _facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let name = req.name.clone().ok_or_else(|| "缺少标签名称".to_string())?;
    git::validate_ref_name(&name)?;
    let tip = git::tag_tip(root, &name).ok_or_else(|| format!("标签不存在：{}", name))?;

    draft.title = format!("删除标签 {}", name);
    draft.source = Some(name.clone());
    draft.target = Some(tip);
    draft.risk_level = "medium".into();
    draft.warn("删除标签不会删除提交，但标签引用会从仓库中消失");
    draft.cmd(&["tag", "-d", name.as_str()], "删除本地标签");
    Ok(())
}

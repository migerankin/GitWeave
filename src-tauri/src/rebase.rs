//! Rebase 家族：Rebase、Squash、Reorder、Amend。
//! 全部属于历史重写，会改变提交 Hash，因此必须经过真实预演。

use std::path::Path;

use crate::git;
use crate::model::OperationRequest;
use crate::operations::PlanDraft;
use crate::validator::{self, Facts};

fn subject_of(root: &Path, hash: &str) -> String {
    git::exec(root, &["log", "-1", "--format=%s", hash])
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn has_upstream(root: &Path, branch: &str) -> bool {
    let spec = format!("{}@{{upstream}}", branch);
    git::is_ok(root, &["rev-parse", "--abbrev-ref", spec.as_str()])
}

fn first_parent_chain(root: &Path, branch: &str, count: usize) -> Vec<String> {
    // 返回从尖端向历史方向的提交（新 → 旧）
    let limit = format!("--max-count={}", count);
    git::lines(root, &["rev-list", "--first-parent", limit.as_str(), branch])
}

pub fn rebase(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let branch = req.branch.clone().ok_or_else(|| "缺少待变基的分支".to_string())?;
    git::validate_ref_name(&branch)?;
    validator::require_local_branch(facts, &branch)?;

    let onto = match (&req.commit, &req.target_branch) {
        (Some(commit), _) => {
            git::validate_hash(commit)?;
            commit.clone()
        }
        (None, Some(target)) => {
            git::validate_ref_name(target)?;
            validator::require_local_branch(facts, target)?;
            git::branch_tip(root, target).ok_or_else(|| format!("分支不存在：{}", target))?
        }
        (None, None) => return Err("缺少 Rebase 目标（提交或分支）".into()),
    };

    if !git::commit_exists(root, &onto) {
        return Err(format!("目标提交不存在：{}", validator::short(&onto)));
    }

    let tip = git::branch_tip(root, &branch).ok_or_else(|| format!("分支不存在：{}", branch))?;
    if onto == tip {
        return Err("目标提交就是该分支尖端，无需 Rebase".into());
    }
    if git::is_ancestor(root, &onto, &tip) {
        return Err("目标提交已经在分支历史中，无需 Rebase".into());
    }

    let boundary = match req.boundary.clone() {
        Some(b) => {
            git::validate_hash(&b)?;
            b
        }
        None => git::merge_base(root, &tip, &onto)
            .ok_or_else(|| "两个分支没有共同祖先，无法 Rebase".to_string())?,
    };

    if !git::is_ancestor(root, &boundary, &tip) {
        return Err("Rebase 的重放边界不是分支的祖先，操作语义不明确".into());
    }
    if boundary == tip {
        return Err("没有需要重放的提交".into());
    }

    let range = format!("{}..{}", boundary, branch);
    let replay: Vec<String> =
        git::lines(root, &["rev-list", "--reverse", "--max-count=200", range.as_str()]);

    draft.title = format!("Rebase {} 到 {}", branch, validator::short(&onto));
    draft.source = Some(branch.clone());
    draft.target = Some(onto.clone());
    draft.risk_level = "high".into();
    draft.requires_clean_worktree = true;
    draft.needs_preview = true;
    draft.affected_commits = replay.clone();
    draft.branch_change(&branch, "move", Some(tip.clone()), None);

    draft.cmd(
        &["rebase", "--onto", onto.as_str(), boundary.as_str(), branch.as_str()],
        "把分支区间重放到目标提交之上",
    );

    if facts.current_branch.as_deref() != Some(branch.as_str()) {
        draft.restore_checkout(facts, &branch);
    }

    draft.warn(format!(
        "Rebase 会重写 {} 个提交的 Hash 与父子关系，提交内容本身不变",
        replay.len()
    ));
    if has_upstream(root, &branch) {
        draft.warn(format!(
            "分支 {} 已有上游远程分支，重写后需要强制推送才能同步远端（本应用不执行 Force Push）",
            branch
        ));
    }

    Ok(())
}

pub fn squash(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let branch = req.branch.clone().ok_or_else(|| "缺少所属分支".to_string())?;
    git::validate_ref_name(&branch)?;
    validator::require_local_branch(facts, &branch)?;
    let commits = req.commits.clone().unwrap_or_default();
    if commits.len() < 2 {
        return Err("至少选择两个提交才能压缩".into());
    }

    let tip = git::branch_tip(root, &branch).ok_or_else(|| format!("分支不存在：{}", branch))?;
    for hash in &commits {
        git::validate_hash(hash)?;
        if !git::commit_exists(root, hash) {
            return Err(format!("提交不存在：{}", validator::short(hash)));
        }
        let parents = git::lines(root, &["rev-list", "--parents", "-n", "1", hash]);
        let parent_count = parents
            .first()
            .map(|l| l.split_whitespace().count() - 1)
            .unwrap_or(0);
        if parent_count > 1 {
            return Err("Merge 提交不能参与压缩".into());
        }
    }

    if commits.last() != Some(&tip) {
        return Err("只能压缩分支尖端连续的提交（最后一个提交必须是分支尖端）".into());
    }

    let expected: Vec<String> = {
        let mut chain = first_parent_chain(root, &branch, commits.len());
        chain.reverse();
        chain
    };
    if expected != commits {
        return Err("只能压缩同一分支上连续的提交".into());
    }

    let base = git::rev_parse(root, &format!("{}^", commits[0]))
        .ok_or_else(|| "初始提交不支持压缩（没有父提交）".to_string())?;

    let message = req
        .message
        .clone()
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| {
            commits
                .iter()
                .map(|h| subject_of(root, h))
                .filter(|s| !s.is_empty())
                .collect::<Vec<String>>()
                .join("\n\n")
        });

    draft.title = format!("压缩 {} 个提交为 1 个", commits.len());
    draft.source = Some(branch.clone());
    draft.target = Some(base.clone());
    draft.risk_level = "high".into();
    draft.requires_clean_worktree = true;
    draft.needs_preview = true;
    draft.affected_commits = commits.clone();
    draft.branch_change(&branch, "move", Some(tip.clone()), None);

    if facts.current_branch.as_deref() != Some(branch.as_str()) {
        draft.cmd(&["checkout", branch.as_str()], "切换到目标分支");
    }
    draft.cmd(&["reset", "--soft", base.as_str()], "把分支指针退到区间起点之前（保留改动）");
    draft.cmd(
        &["commit", "-m", message.as_str()],
        "用合并后的提交信息生成新提交",
    );
    if facts.current_branch.as_deref() != Some(branch.as_str()) {
        draft.restore_checkout(facts, &branch);
    }

    if has_upstream(root, &branch) {
        draft.warn(format!("分支 {} 已推送到远程，压缩后需要强制推送才能同步", branch));
    }

    Ok(())
}

pub fn reorder(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let branch = req.branch.clone().ok_or_else(|| "缺少所属分支".to_string())?;
    git::validate_ref_name(&branch)?;
    validator::require_local_branch(facts, &branch)?;
    let commits = req.commits.clone().unwrap_or_default();
    if commits.len() < 2 {
        return Err("至少需要两个提交才能调整顺序".into());
    }

    for hash in &commits {
        git::validate_hash(hash)?;
        if !git::commit_exists(root, hash) {
            return Err(format!("提交不存在：{}", validator::short(hash)));
        }
        let parents = git::lines(root, &["rev-list", "--parents", "-n", "1", hash]);
        let parent_count = parents
            .first()
            .map(|l| l.split_whitespace().count() - 1)
            .unwrap_or(0);
        if parent_count > 1 {
            return Err("Merge 提交不能参与顺序调整".into());
        }
    }

    let mut chain = first_parent_chain(root, &branch, commits.len());
    chain.reverse();
    let mut expected_sorted = chain.clone();
    expected_sorted.sort();
    let mut provided_sorted = commits.clone();
    provided_sorted.sort();
    if expected_sorted != provided_sorted {
        return Err("只能重排同一分支尖端连续区间内的提交".into());
    }
    if chain == commits {
        return Err("提交顺序没有变化".into());
    }

    let base = git::rev_parse(root, &format!("{}^", chain[0]))
        .ok_or_else(|| "初始提交不支持重排（没有父提交）".to_string())?;
    let tip = git::branch_tip(root, &branch).ok_or_else(|| format!("分支不存在：{}", branch))?;

    draft.title = format!("调整 {} 个提交的顺序", commits.len());
    draft.source = Some(branch.clone());
    draft.target = Some(base.clone());
    draft.risk_level = "high".into();
    draft.requires_clean_worktree = true;
    draft.needs_preview = true;
    draft.affected_commits = commits.clone();
    draft.branch_change(&branch, "move", Some(tip), None);

    draft.cmd(&["checkout", "--detach", base.as_str()], "从区间起点的父提交开始重放");
    for hash in &commits {
        draft.cmd(
            &["cherry-pick", hash.as_str()],
            &format!("按新顺序重放 {}", validator::short(hash)),
        );
    }
    draft.cmd(&["branch", "-f", branch.as_str(), "HEAD"], "把分支指针指向重放结果");

    match &facts.current_branch {
        Some(current) if current == &branch => {
            draft.cmd(&["checkout", branch.as_str()], "切回分支并更新工作区");
        }
        _ => {
            draft.restore_checkout(facts, &branch);
        }
    }

    Ok(())
}

pub fn amend(
    root: &Path,
    facts: &Facts,
    req: &OperationRequest,
    draft: &mut PlanDraft,
) -> Result<(), String> {
    let branch = facts
        .current_branch
        .clone()
        .ok_or_else(|| "Detached HEAD 状态下不支持 Amend".to_string())?;
    let commit = req
        .commit
        .clone()
        .or_else(|| facts.head.clone())
        .ok_or_else(|| "仓库还没有任何提交".to_string())?;
    git::validate_hash(&commit)?;

    let tip = git::branch_tip(root, &branch).ok_or_else(|| format!("分支不存在：{}", branch))?;
    if tip != commit {
        return Err("Amend 只能修改当前分支的最新提交".into());
    }
    if !facts.clean {
        return Err("工作区或暂存区存在未提交修改，禁止 Amend".into());
    }

    draft.title = format!("修改最新提交 {}", validator::short(&commit));
    draft.source = Some(branch.clone());
    draft.target = Some(commit.clone());
    draft.risk_level = "high".into();
    draft.requires_clean_worktree = true;
    draft.needs_preview = true;
    draft.affected_commits.push(commit.clone());

    match &req.message {
        Some(message) if !message.trim().is_empty() => {
            draft.cmd(&["commit", "--amend", "-m", message.as_str()], "修改提交信息");
        }
        _ => {
            draft.cmd(&["commit", "--amend", "--no-edit"], "重写最新提交（保持信息不变）");
        }
    }

    if has_upstream(root, &branch) {
        draft.warn(format!("分支 {} 已推送到远程，Amend 会产生新的 Hash", branch));
    }

    Ok(())
}

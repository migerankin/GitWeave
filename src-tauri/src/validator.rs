//! 安全验证所需的事实采集与基础断言。

use std::path::Path;

use crate::git;

#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub current_branch: Option<String>,
    pub head: Option<String>,
    pub clean: bool,
    pub in_progress: Option<String>,
    pub local_branches: Vec<String>,
}

pub fn collect(root: &Path) -> Facts {
    let status = crate::status::load(root);
    Facts {
        current_branch: git::current_branch(root),
        head: git::head_hash(root),
        clean: git::is_worktree_clean(root),
        in_progress: status.in_progress,
        local_branches: git::local_branches(root),
    }
}

pub fn require_local_branch(facts: &Facts, name: &str) -> Result<(), String> {
    if facts.local_branches.iter().any(|b| b == name) {
        Ok(())
    } else {
        Err(format!("本地分支不存在：{}", name))
    }
}

pub fn short(hash: &str) -> String {
    hash.chars().take(7).collect()
}

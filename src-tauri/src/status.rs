//! 工作区与仓库状态读取。

use std::path::Path;

use crate::git;
use crate::model::RepositoryStatus;

fn parse_count(text: &str, key: &str) -> u32 {
    if let Some(pos) = text.find(key) {
        let rest = &text[pos + key.len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        return digits.parse::<u32>().unwrap_or(0);
    }
    0
}

pub fn in_progress_kind(git_dir: &Path) -> Option<String> {
    if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        return Some("rebase".into());
    }
    if git_dir.join("MERGE_HEAD").exists() {
        return Some("merge".into());
    }
    if git_dir.join("CHERRY_PICK_HEAD").exists() {
        return Some("cherry-pick".into());
    }
    if git_dir.join("REVERT_HEAD").exists() {
        return Some("revert".into());
    }
    if git_dir.join("BISECT_LOG").exists() {
        return Some("bisect".into());
    }
    None
}

pub fn load(root: &Path) -> RepositoryStatus {
    let mut staged = 0u32;
    let mut unstaged = 0u32;
    let mut untracked = 0u32;
    let mut ahead = 0u32;
    let mut behind = 0u32;

    if let Ok(out) = git::run_str(
        root,
        &["status", "--porcelain=v1", "--branch", "--untracked-files=normal"],
    ) {
        if out.ok() {
            for (index, line) in out.stdout.lines().enumerate() {
                if index == 0 && line.starts_with("##") {
                    ahead = parse_count(line, "ahead ");
                    behind = parse_count(line, "behind ");
                    continue;
                }
                if line.starts_with("??") {
                    untracked += 1;
                    continue;
                }
                let bytes = line.as_bytes();
                if bytes.len() < 2 {
                    continue;
                }
                let x = bytes[0] as char;
                let y = bytes[1] as char;
                if x != ' ' && x != '?' {
                    staged += 1;
                }
                if y != ' ' && y != '?' {
                    unstaged += 1;
                }
            }
        }
    }

    let git_dir = git::git_dir(root).ok();
    let in_progress = git_dir.as_deref().and_then(in_progress_kind);

    RepositoryStatus {
        is_dirty: staged > 0 || unstaged > 0,
        staged,
        unstaged,
        untracked,
        in_progress,
        ahead,
        behind,
        remotes: git::lines(root, &["remote"]),
        is_bare: git::is_bare(root),
        git_version: git::git_version(root),
    }
}

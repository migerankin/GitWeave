//! 仓库识别与打开。

use std::path::Path;

use crate::git;
use crate::model::RepoInfo;

pub fn open(path: &str) -> Result<RepoInfo, String> {
    let root = git::resolve_repo(path)?;
    let bare = git::is_bare(&root);
    if bare {
        return Err("GitWeave 需要带工作区的仓库，暂不支持裸仓库（bare repository）".into());
    }
    let git_dir = git::git_dir(&root)?;
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "repository".to_string());
    Ok(RepoInfo {
        path: root.to_string_lossy().to_string(),
        name,
        git_dir: git_dir.to_string_lossy().to_string(),
        git_version: git::git_version(&root),
        is_bare: bare,
    })
}

/// 命令入口统一的仓库校验
pub fn require(path: &str) -> Result<std::path::PathBuf, String> {
    let root = git::resolve_repo(path)?;
    if git::is_bare(&root) {
        return Err("不支持在裸仓库上执行历史操作".into());
    }
    Ok(root)
}

pub fn display_name(root: &Path) -> String {
    root.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "repository".to_string())
}

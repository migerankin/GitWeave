//! 操作预演：把计划里的 Git 命令放进一个临时克隆仓库真实执行，
//! 以此判断是否冲突、并得到"操作后"的真实 DAG。预演结束立即清理临时仓库。
//!
//! 为什么用临时克隆而不是 git worktree：worktree 与原仓库共享 refs，
//! 预演中的 `git branch -f` / `git reset` 会污染真实仓库，因此不可用。

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::git;
use crate::history;
use crate::model::{CommandPreview, Graph, RewrittenCommit};

#[derive(Debug)]
pub struct PreviewOutcome {
    /// none | detected | unknown
    pub status: String,
    pub details: Vec<String>,
    pub graph: Option<Graph>,
    pub error: Option<String>,
    pub duration_ms: u64,
}

fn temp_path() -> PathBuf {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("gitweave-preview-{}-{}", std::process::id(), nanos))
}

fn cleanup(tmp: &Path) {
    let _ = std::fs::remove_dir_all(tmp);
}

/// Windows 驱动器路径必须转成 file:// URL 再交给 git clone，
/// 否则 git 会把 `C:\...` 当成 scp 风格 URL（host:path）解析。
fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') {
        format!("file://{}", text)
    } else {
        format!("file:///{}", text)
    }
}

/// 依次尝试多种克隆方式，任一成功即可
fn clone_for_preview(parent: &Path, root: &Path, tmp: &Path) -> Result<(), String> {
    let dest = tmp.to_string_lossy().to_string();
    let url = file_url(root);
    let plain = root.to_string_lossy().to_string();

    let candidates: [(&str, String); 3] = [
        ("--shared", url.clone()),
        ("", url),
        ("--shared", plain),
    ];

    let mut last_error = String::from("临时仓库创建失败：未知原因");
    for (mode, source) in candidates {
        let _ = std::fs::remove_dir_all(tmp);
        let mut args: Vec<String> = vec!["clone".into(), "--quiet".into()];
        if !mode.is_empty() {
            args.push(mode.to_string());
        }
        args.push(source);
        args.push(dest.clone());

        match git::run_in(parent, &args) {
            Ok(out) => {
                if out.ok() {
                    return Ok(());
                }
                last_error = format!("临时仓库创建失败：{}", out.combined());
            }
            Err(e) => {
                last_error = format!("临时仓库创建失败：{}", e);
            }
        }
    }
    Err(last_error)
}

fn abort_all(tmp: &Path) {
    let _ = git::run_str(tmp, &["rebase", "--abort"]);
    let _ = git::run_str(tmp, &["cherry-pick", "--abort"]);
    let _ = git::run_str(tmp, &["merge", "--abort"]);
    let _ = git::run_str(tmp, &["revert", "--abort"]);
    let _ = git::run_str(tmp, &["reset", "--hard"]);
}

pub fn simulate(root: &Path, commands: &[CommandPreview]) -> PreviewOutcome {
    let started = Instant::now();
    let tmp = temp_path();

    let outcome = simulate_in(root, &tmp, commands, started);

    cleanup(&tmp);
    outcome
}

fn simulate_in(
    root: &Path,
    tmp: &Path,
    commands: &[CommandPreview],
    started: Instant,
) -> PreviewOutcome {
    let duration = || started.elapsed().as_millis() as u64;
    let parent = tmp.parent().map(|p| p.to_path_buf()).unwrap_or_else(std::env::temp_dir);

    // 1. 本地克隆（优先 --shared 共享对象库，速度快，且不触碰原仓库 refs）
    if let Err(e) = clone_for_preview(&parent, root, tmp) {
        return PreviewOutcome {
            status: "unknown".into(),
            details: vec![],
            graph: None,
            error: Some(e),
            duration_ms: duration(),
        };
    }

    // 2. 在临时仓库中补齐所有本地分支（clone 只检出默认分支）
    for branch in git::local_branches(root) {
        if let Some(tip) = git::branch_tip(root, &branch) {
            let args: Vec<String> = vec!["branch".into(), "-f".into(), branch, tip];
            let _ = git::run_in(tmp, &args);
        }
    }

    // 3. 依次执行命令，任何一步失败都停止
    for command in commands {
        let result = git::run_in(tmp, &command.args);
        let output = match result {
            Ok(out) => out,
            Err(e) => {
                abort_all(tmp);
                return PreviewOutcome {
                    status: "unknown".into(),
                    details: vec![],
                    graph: None,
                    error: Some(e),
                    duration_ms: duration(),
                }
            }
        };

        if !output.ok() {
            let conflicts = git::has_conflicts(tmp);
            let text = output.combined();
            let conflict_hint = conflicts
                || text.contains("CONFLICT")
                || text.contains("conflict")
                || text.to_lowercase().contains("needs merge");
            abort_all(tmp);
            if conflict_hint {
                return PreviewOutcome {
                    status: "detected".into(),
                    details: vec![format!("{}：{}", command.description, text)],
                    graph: None,
                    error: None,
                    duration_ms: duration(),
                };
            }
            return PreviewOutcome {
                status: "unknown".into(),
                details: vec![],
                graph: None,
                error: Some(format!("{} 失败：{}", command.description, text)),
                duration_ms: duration(),
            };
        }
    }

    // 4. 读取预演后的真实 DAG
    let graph = match history::build_graph(tmp) {
        Ok(g) => g,
        Err(e) => {
            return PreviewOutcome {
                status: "unknown".into(),
                details: vec![],
                graph: None,
                error: Some(format!("预演仓库状态读取失败：{}", e)),
                duration_ms: duration(),
            }
        }
    };

    PreviewOutcome {
        status: "none".into(),
        details: vec![],
        graph: Some(graph),
        error: None,
        duration_ms: duration(),
    }
}

/// 通过 (提交信息, 作者时间) 把旧提交映射到预演后的新提交。
pub fn map_rewritten(root: &Path, old_hashes: &[String], graph: &Graph) -> Vec<RewrittenCommit> {
    let mut result: Vec<RewrittenCommit> = vec![];
    for old in old_hashes {
        let meta = git::exec(root, &["log", "-1", "--format=%s%x1f%at", old]).unwrap_or_default();
        let trimmed = meta.trim_end();
        let mut parts = trimmed.split('\u{1f}');
        let subject = parts.next().unwrap_or("").trim().to_string();
        let timestamp = parts
            .next()
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0);

        if graph.commits.iter().any(|c| &c.hash == old) {
            result.push(RewrittenCommit {
                old_hash: old.clone(),
                new_hash: Some(old.clone()),
                message: subject,
            });
            continue;
        }

        let found = graph
            .commits
            .iter()
            .find(|c| c.message == subject && c.timestamp == timestamp);
        result.push(RewrittenCommit {
            old_hash: old.clone(),
            new_hash: found.map(|c| c.hash.clone()),
            message: subject,
        });
    }
    result
}

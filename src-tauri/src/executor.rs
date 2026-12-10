//! 真实 Git 执行：执行前保存引用快照，执行后重新读取仓库状态。
//! 绝不在前端伪造成功状态。

use std::path::{Path, PathBuf};

use crate::git;
use crate::history;
use crate::model::{ExecuteResult, OperationRecord, OperationRequest};
use crate::operations;

fn hash_path(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:016x}", hash)
}

fn log_file(base: &Path, root: &Path) -> PathBuf {
    let dir = base.join("operation-log");
    let _ = std::fs::create_dir_all(&dir);
    let key = hash_path(&root.to_string_lossy().to_lowercase());
    dir.join(format!("{}.json", key))
}

fn read_log(file: &Path) -> Vec<OperationRecord> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str::<Vec<OperationRecord>>(&text).unwrap_or_default(),
        Err(_) => vec![],
    }
}

fn write_log(file: &Path, records: &[OperationRecord]) {
    let limited: Vec<OperationRecord> = records.iter().take(100).cloned().collect();
    if let Ok(text) = serde_json::to_string_pretty(&limited) {
        let _ = std::fs::write(file, text);
    }
}

fn abort_kind(op_type: &str) -> &'static str {
    match op_type {
        "merge" => "merge",
        "cherry-pick" => "cherry-pick",
        "squash" | "reorder" => "cherry-pick",
        "rebase" => "rebase",
        "revert" => "revert",
        _ => "",
    }
}

pub fn execute(
    base: &Path,
    path: &str,
    request: &OperationRequest,
    allow_dangerous: bool,
) -> ExecuteResult {
    let root = match crate::repository::require(path) {
        Ok(root) => root,
        Err(e) => return ExecuteResult::failed(e),
    };

    let mut effective = request.clone();
    if allow_dangerous {
        effective.allow_dangerous = Some(true);
    }

    // 执行前重新校验并重新预演，避免绕过冲突阻断
    let path_text = root.to_string_lossy().to_string();
    let plan = match operations::build_plan(&path_text, &effective, true) {
        Ok(plan) => plan,
        Err(e) => return ExecuteResult::failed(e),
    };

    let errors: Vec<String> = plan
        .validation_messages
        .iter()
        .filter(|m| m.level == "error")
        .map(|m| m.message.clone())
        .collect();
    if !errors.is_empty() {
        return ExecuteResult::failed(errors.join("；"));
    }
    if plan.commands.is_empty() {
        return ExecuteResult::failed("操作计划为空，未执行任何 Git 命令");
    }

    let snapshot = plan.snapshot_refs.clone();
    let mut executed: Vec<String> = vec![];
    let mut output = String::new();

    for command in &plan.commands {
        executed.push(format!("git {}", command.args.join(" ")));
        match git::run_in(&root, &command.args) {
            Ok(out) => {
                let text = out.combined();
                if !text.trim().is_empty() {
                    output.push_str(&text);
                    output.push('\n');
                }
                if !out.ok() {
                    let kind = abort_kind(&plan.op_type);
                    if !kind.is_empty() {
                        git::abort_in_progress(&root, kind);
                    }
                    let graph = history::build_graph(&root).ok();
                    return ExecuteResult {
                        success: false,
                        error: Some(format!("{} 失败：{}", command.description, text)),
                        graph,
                        executed_commands: executed,
                        undo_id: None,
                        output,
                    };
                }
            }
            Err(e) => {
                let graph = history::build_graph(&root).ok();
                return ExecuteResult {
                    success: false,
                    error: Some(e),
                    graph,
                    executed_commands: executed,
                    undo_id: None,
                    output,
                };
            }
        }
    }

    let post = git::snapshot_refs(&root);
    let record = OperationRecord {
        id: format!("op-{}", history::now_millis()),
        op_type: plan.op_type.clone(),
        title: plan.title.clone(),
        timestamp: history::now_millis(),
        restored: false,
        snapshot_refs: snapshot,
        post_refs: post,
    };

    let file = log_file(base, &root);
    let mut records = read_log(&file);
    records.insert(0, record.clone());
    write_log(&file, &records);

    let graph = history::build_graph(&root).ok();
    ExecuteResult {
        success: true,
        error: None,
        graph,
        executed_commands: executed,
        undo_id: Some(record.id),
        output,
    }
}

pub fn undo(base: &Path, path: &str) -> ExecuteResult {
    let root = match crate::repository::require(path) {
        Ok(root) => root,
        Err(e) => return ExecuteResult::failed(e),
    };

    let file = log_file(base, &root);
    let mut records = read_log(&file);
    let index = match records.iter().position(|r| !r.restored) {
        Some(index) => index,
        None => return ExecuteResult::failed("没有可撤销的操作记录"),
    };
    let record = records[index].clone();

    if !git::is_worktree_clean(&root) {
        return ExecuteResult::failed("工作区或暂存区存在未提交修改，禁止撤销（避免覆盖未提交内容）");
    }

    let current = git::snapshot_refs(&root);
    for post in &record.post_refs {
        match current.iter().find(|r| r.refname == post.refname) {
            Some(cur) if cur.hash != post.hash => {
                return ExecuteResult::failed(format!(
                    "引用 {} 在操作后又被修改，无法安全撤销",
                    post.refname
                ))
            }
            None => {
                return ExecuteResult::failed(format!("引用 {} 已不存在，无法安全撤销", post.refname))
            }
            _ => {}
        }
    }

    let mut executed: Vec<String> = vec![];

    for post in &record.post_refs {
        if !record.snapshot_refs.iter().any(|s| s.refname == post.refname) {
            let args: Vec<String> =
                vec!["update-ref".into(), "-d".into(), post.refname.clone()];
            executed.push(format!("git {}", args.join(" ")));
            let _ = git::run_in(&root, &args);
        }
    }

    for snapshot in &record.snapshot_refs {
        let args: Vec<String> = vec![
            "update-ref".into(),
            snapshot.refname.clone(),
            snapshot.hash.clone(),
        ];
        executed.push(format!("git {}", args.join(" ")));
        if let Err(e) = git::run_in(&root, &args) {
            return ExecuteResult::failed(format!("恢复引用失败：{}", e));
        }
    }

    if let Some(branch) = git::current_branch(&root) {
        if git::branch_tip(&root, &branch).is_some() {
            let target = format!("refs/heads/{}", branch);
            executed.push(format!("git reset --hard {}", target));
            let _ = git::run_str(&root, &["reset", "--hard", target.as_str()]);
        }
    } else if let Some(head) = git::head_hash(&root) {
        executed.push(format!("git reset --hard {}", head));
        let _ = git::run_str(&root, &["reset", "--hard", head.as_str()]);
    }

    records[index].restored = true;
    write_log(&file, &records);

    let graph = history::build_graph(&root).ok();
    ExecuteResult {
        success: true,
        error: None,
        graph,
        executed_commands: executed,
        undo_id: Some(records[index].id.clone()),
        output: "已按操作前的引用快照恢复".into(),
    }
}

pub fn records(base: &Path, path: &str) -> Vec<OperationRecord> {
    let root = match crate::repository::require(path) {
        Ok(root) => root,
        Err(_) => return vec![],
    };
    read_log(&log_file(base, &root))
}

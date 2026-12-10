//! 真实 Git 集成测试：在临时仓库上验证数据模型、校验、预演与执行结果。
//! 需要系统安装 Git（CI 的 windows-latest / ubuntu-latest 均自带）。

use std::path::{Path, PathBuf};
use std::process::Command;

use gitweave_lib::model::OperationRequest;
use gitweave_lib::{executor, history, operations};

fn unique(tag: &str) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}-{}", tag, std::process::id(), nanos)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git 无法执行");
    if !output.status.success() {
        panic!(
            "git {} 失败：{}{}",
            args.join(" "),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn init_repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(unique(tag));
    std::fs::create_dir_all(&dir).expect("创建临时目录失败");
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@gitweave.local"]);
    git(&dir, &["config", "user.name", "GitWeave Test"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    git(&dir, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    dir
}

fn write_file(dir: &Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).expect("写入文件失败");
}

fn commit(dir: &Path, file: &str, content: &str, message: &str) -> String {
    write_file(dir, file, content);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
    git(dir, &["rev-parse", "HEAD"]).trim().to_string()
}

fn path_of(dir: &Path) -> String {
    dir.to_string_lossy().to_string()
}

fn log_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("gitweave-test-logs");
    std::fs::create_dir_all(&dir).ok();
    dir
}

fn request(op: &str) -> OperationRequest {
    let mut req = OperationRequest::default();
    req.op_type = op.to_string();
    req
}

#[test]
fn linear_history_and_refs_are_loaded() {
    let dir = init_repo("linear");
    let c1 = commit(&dir, "a.txt", "1", "first");
    let c2 = commit(&dir, "a.txt", "2", "second");
    let c3 = commit(&dir, "a.txt", "3", "third");
    git(&dir, &["tag", "v1.0.0", &c1]);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    assert_eq!(graph.commits.len(), 3);
    assert_eq!(graph.head.mode, "branch");
    assert_eq!(graph.head.hash.as_deref(), Some(c3.as_str()));
    assert_eq!(graph.current_branch.as_deref(), Some("main"));
    assert_eq!(graph.tags.len(), 1);
    assert_eq!(graph.tags[0].commit_hash, c1);

    let head_commit = graph
        .commits
        .iter()
        .find(|c| c.hash == c3)
        .expect("找不到 HEAD 提交");
    assert!(head_commit.is_head);
    assert_eq!(head_commit.parent_hashes, vec![c2.clone()]);

    let second = graph.commits.iter().find(|c| c.hash == c2).unwrap();
    assert_eq!(second.child_hashes, vec![c3.clone()]);
}

#[test]
fn create_branch_plan_and_execute() {
    let dir = init_repo("create-branch");
    commit(&dir, "a.txt", "1", "first");

    let mut req = request("create-branch");
    req.name = Some("feature/demo".into());

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(plan.is_valid, "计划应当合法: {:?}", plan.validation_messages);
    assert_eq!(plan.affected_branches.len(), 1);

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "执行失败: {:?}", result.error);

    let branches = git(&dir, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]);
    assert!(branches.lines().any(|l| l == "feature/demo"));
}

#[test]
fn deleting_current_branch_is_blocked() {
    let dir = init_repo("delete-current");
    commit(&dir, "a.txt", "1", "first");
    git(&dir, &["branch", "other"]);

    let mut req = request("delete-branch");
    req.branch = Some("main".into());
    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(!plan.is_valid, "当前分支不允许删除");
    assert!(plan.validation_messages.iter().any(|m| m.level == "error"));
}

#[test]
fn cherry_pick_moves_commit_to_target_branch() {
    let dir = init_repo("cherry-pick");
    commit(&dir, "base.txt", "base", "base");
    git(&dir, &["checkout", "-q", "-b", "feature"]);
    let feature_tip = commit(&dir, "feature.txt", "feature", "feature work");
    git(&dir, &["checkout", "-q", "main"]);
    commit(&dir, "main.txt", "main", "main work");

    let mut req = request("cherry-pick");
    req.commits = Some(vec![feature_tip.clone()]);
    req.target_branch = Some("main".into());

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(plan.is_valid, "计划应合法: {:?}", plan.validation_messages);
    assert_eq!(plan.conflict_status, "none");
    assert!(plan.preview_graph.is_some(), "应返回真实预演的 DAG");

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "执行失败: {:?}", result.error);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    let main_tip = graph
        .branches
        .iter()
        .find(|b| b.name == "main")
        .expect("找不到 main")
        .commit_hash
        .clone();
    let tip_commit = graph.commits.iter().find(|c| c.hash == main_tip).unwrap();
    assert_eq!(tip_commit.message, "feature work");
    assert_eq!(tip_commit.parent_hashes.len(), 1);
}

#[test]
fn merge_distinguishes_fast_forward_and_merge_commit() {
    let dir = init_repo("merge");
    commit(&dir, "a.txt", "1", "base");
    git(&dir, &["checkout", "-q", "-b", "ff-branch"]);
    commit(&dir, "b.txt", "2", "ff work");
    git(&dir, &["checkout", "-q", "main"]);

    // Fast-forward：main 落后于 ff-branch
    let mut req = request("merge");
    req.branch = Some("ff-branch".into());
    req.target_branch = Some("main".into());
    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(plan.is_valid, "{:?}", plan.validation_messages);
    assert_eq!(plan.risk_level, "low");

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "{:?}", result.error);

    // 两条分支都有独立提交 → 真正的 Merge Commit
    git(&dir, &["checkout", "-q", "-b", "diverged"]);
    commit(&dir, "c.txt", "3", "diverged work");
    git(&dir, &["checkout", "-q", "main"]);
    commit(&dir, "d.txt", "4", "main work");

    let mut req2 = request("merge");
    req2.branch = Some("diverged".into());
    req2.target_branch = Some("main".into());
    let plan2 = operations::plan(&path_of(&dir), &req2).expect("生成计划失败");
    assert!(plan2.is_valid, "{:?}", plan2.validation_messages);
    assert!(plan2.preview_graph.is_some());

    let result2 = executor::execute(&log_dir(), &path_of(&dir), &req2, false);
    assert!(result2.success, "{:?}", result2.error);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    let main_tip = graph.branches.iter().find(|b| b.name == "main").unwrap().commit_hash.clone();
    let tip = graph.commits.iter().find(|c| c.hash == main_tip).unwrap();
    assert!(tip.is_merge, "应产生 Merge Commit");
    assert_eq!(tip.parent_hashes.len(), 2);
}

#[test]
fn conflicting_rebase_is_blocked_by_real_preview() {
    let dir = init_repo("rebase-conflict");
    commit(&dir, "shared.txt", "line1\nline2\nline3\n", "base");
    git(&dir, &["checkout", "-q", "-b", "topic"]);
    commit(&dir, "shared.txt", "topic-1\ntopic-2\ntopic-3\n", "topic change");
    git(&dir, &["checkout", "-q", "main"]);
    commit(&dir, "shared.txt", "main-1\nmain-2\nmain-3\n", "main change");

    let mut req = request("rebase");
    req.branch = Some("topic".into());
    req.target_branch = Some("main".into());

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert_eq!(plan.conflict_status, "detected", "预演应检测到冲突");
    assert!(!plan.is_valid, "冲突必须阻断执行");

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(!result.success, "冲突操作不得执行");

    // 真实仓库不应进入冲突状态
    let status = git(&dir, &["status", "--porcelain"]);
    assert!(status.trim().is_empty(), "仓库不应留下冲突状态");
}

#[test]
fn rebase_rewrites_hashes_and_previews_mapping() {
    let dir = init_repo("rebase-ok");
    commit(&dir, "a.txt", "1", "base");
    git(&dir, &["checkout", "-q", "-b", "topic"]);
    let topic1 = commit(&dir, "topic1.txt", "t1", "topic one");
    let topic2 = commit(&dir, "topic2.txt", "t2", "topic two");
    git(&dir, &["checkout", "-q", "main"]);
    commit(&dir, "main.txt", "m", "main one");

    let mut req = request("rebase");
    req.branch = Some("topic".into());
    req.target_branch = Some("main".into());

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(plan.is_valid, "{:?}", plan.validation_messages);
    assert_eq!(plan.conflict_status, "none");
    assert_eq!(plan.affected_commits.len(), 2);
    assert!(plan.preview_graph.is_some());

    // 预览中的新 Hash 与原 Hash 不同（重写）
    let rewritten: Vec<_> = plan
        .rewritten_commits
        .iter()
        .filter(|r| r.new_hash.as_deref() != Some(r.old_hash.as_str()))
        .collect();
    assert_eq!(rewritten.len(), 2, "预演应给出重写映射");

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "{:?}", result.error);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    let topic_tip = graph
        .branches
        .iter()
        .find(|b| b.name == "topic")
        .unwrap()
        .commit_hash
        .clone();
    assert_ne!(topic_tip, topic2, "Rebase 后 Hash 必须变化");
    let tip = graph.commits.iter().find(|c| c.hash == topic_tip).unwrap();
    assert_eq!(tip.message, "topic two");
    // 重放后的第一个提交接在 main 尖端之上，不再是 topic1 的原始 Hash
    let parent = graph
        .commits
        .iter()
        .find(|c| c.hash == tip.parent_hashes[0])
        .unwrap();
    assert_eq!(parent.message, "topic one");
    assert_ne!(parent.hash, topic1, "重写后不应保留旧 Hash 的父子关系");
}

#[test]
fn squash_compresses_commits() {
    let dir = init_repo("squash");
    commit(&dir, "a.txt", "1", "base");
    let c1 = commit(&dir, "b.txt", "2", "second");
    let c2 = commit(&dir, "c.txt", "3", "third");

    let mut req = request("squash");
    req.branch = Some("main".into());
    req.commits = Some(vec![c1.clone(), c2.clone()]);
    req.message = Some("squashed commit".into());

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(plan.is_valid, "{:?}", plan.validation_messages);

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "{:?}", result.error);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    assert_eq!(graph.commits.len(), 2, "两个提交应压缩为一个");
    let tip = graph
        .commits
        .iter()
        .find(|c| c.hash == graph.head.hash.clone().unwrap())
        .unwrap();
    assert_eq!(tip.message, "squashed commit");
}

#[test]
fn dirty_worktree_blocks_history_rewrite() {
    let dir = init_repo("dirty");
    commit(&dir, "a.txt", "1", "base");
    let c1 = commit(&dir, "b.txt", "2", "second");
    let c2 = commit(&dir, "c.txt", "3", "third");
    write_file(&dir, "c.txt", "dirty");

    let mut req = request("squash");
    req.branch = Some("main".into());
    req.commits = Some(vec![c1, c2]);

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(!plan.is_valid, "工作区不干净时必须阻断历史重写");
    assert!(plan
        .validation_messages
        .iter()
        .any(|m| m.level == "error" && m.message.contains("未提交")));
}

#[test]
fn hard_reset_requires_explicit_dangerous_confirmation() {
    let dir = init_repo("hard-reset");
    let c1 = commit(&dir, "a.txt", "1", "first");
    commit(&dir, "b.txt", "2", "second");

    let mut req = request("reset");
    req.branch = Some("main".into());
    req.commit = Some(c1.clone());
    req.reset_mode = Some("hard".into());

    let blocked = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(!blocked.is_valid, "Hard Reset 默认必须阻断");
    assert_eq!(blocked.risk_level, "high");

    req.allow_dangerous = Some(true);
    let allowed = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(allowed.is_valid, "{:?}", allowed.validation_messages);

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, true);
    assert!(result.success, "{:?}", result.error);
    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    assert_eq!(graph.head.hash.as_deref(), Some(c1.as_str()));
}

#[test]
fn undo_restores_branch_pointers() {
    let dir = init_repo("undo");
    let c1 = commit(&dir, "a.txt", "1", "first");
    let c2 = commit(&dir, "b.txt", "2", "second");

    let mut req = request("reset");
    req.branch = Some("main".into());
    req.commit = Some(c1.clone());
    req.reset_mode = Some("mixed".into());

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "{:?}", result.error);

    let undone = executor::undo(&log_dir(), &path_of(&dir));
    assert!(undone.success, "撤销失败: {:?}", undone.error);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    assert_eq!(graph.head.hash.as_deref(), Some(c2.as_str()));
}

#[test]
fn detached_head_is_reported() {
    let dir = init_repo("detached");
    let c1 = commit(&dir, "a.txt", "1", "first");
    commit(&dir, "b.txt", "2", "second");
    git(&dir, &["checkout", "-q", &c1]);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    assert_eq!(graph.head.mode, "detached");
    assert_eq!(graph.head.hash.as_deref(), Some(c1.as_str()));
    assert!(graph.current_branch.is_none());
}

#[test]
fn reorder_swaps_adjacent_commits() {
    let dir = init_repo("reorder");
    commit(&dir, "a.txt", "1", "base");
    let c1 = commit(&dir, "b.txt", "2", "second");
    let c2 = commit(&dir, "c.txt", "3", "third");

    let mut req = request("reorder");
    req.branch = Some("main".into());
    req.commit = Some(c2.clone());
    req.commits = Some(vec![c2.clone(), c1.clone()]);

    let plan = operations::plan(&path_of(&dir), &req).expect("生成计划失败");
    assert!(plan.is_valid, "{:?}", plan.validation_messages);

    let result = executor::execute(&log_dir(), &path_of(&dir), &req, false);
    assert!(result.success, "{:?}", result.error);

    let graph = history::load_graph(&path_of(&dir)).expect("读取历史失败");
    let head = graph.head.hash.clone().unwrap();
    let tip = graph.commits.iter().find(|c| c.hash == head).unwrap();
    assert_eq!(tip.message, "second");
}

//! Git CLI 调用封装：一律使用参数数组，不经过 shell。

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct GitOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl GitOutput {
    pub fn ok(&self) -> bool {
        self.code == 0
    }

    pub fn combined(&self) -> String {
        let mut text = String::new();
        if !self.stdout.trim().is_empty() {
            text.push_str(self.stdout.trim());
        }
        if !self.stderr.trim().is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(self.stderr.trim());
        }
        text
    }
}

/// Windows 上隐藏子进程控制台窗口
fn configure(cmd: &mut Command) {
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.env("GIT_OPTIONAL_LOCKS", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

/// 在指定目录执行 git，参数为字符串数组
pub fn run_in(dir: &Path, args: &[String]) -> Result<GitOutput, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir);
    cmd.args(args);
    configure(&mut cmd);
    let output = cmd
        .output()
        .map_err(|e| format!("无法执行 git 命令：{}（请确认系统已安装 Git 并加入 PATH）", e))?;
    Ok(GitOutput {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

pub fn run_str(dir: &Path, args: &[&str]) -> Result<GitOutput, String> {
    let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    run_in(dir, &owned)
}

/// 执行并要求退出码为 0，返回 stdout
pub fn exec(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = run_str(dir, args)?;
    if !out.ok() {
        return Err(format!(
            "git {} 失败：{}",
            args.join(" "),
            out.combined().trim()
        ));
    }
    Ok(out.stdout)
}

pub fn exec_vec(dir: &Path, args: &[String]) -> Result<String, String> {
    let out = run_in(dir, args)?;
    if !out.ok() {
        return Err(format!("git {} 失败：{}", args.join(" "), out.combined().trim()));
    }
    Ok(out.stdout)
}

pub fn is_ok(dir: &Path, args: &[&str]) -> bool {
    match run_str(dir, args) {
        Ok(out) => out.ok(),
        Err(_) => false,
    }
}

pub fn lines(dir: &Path, args: &[&str]) -> Vec<String> {
    match run_str(dir, args) {
        Ok(out) if out.ok() => out
            .stdout
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        _ => vec![],
    }
}

/// Windows 上 `canonicalize()` 返回 `\\?\C:\...` 形式的 verbatim 路径，
/// git 会把这种字符串当成 scp 风格 URL（host:path）解析，从而报 "hostname contains invalid characters"。
/// 因此所有交给 git 的路径都先还原成普通路径。
pub fn normalize_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().to_string();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{}", rest));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest.to_string());
    }
    path
}

/// 校验仓库路径并规范化
pub fn resolve_repo(path: &str) -> Result<PathBuf, String> {
    let raw = path.trim();
    if raw.is_empty() {
        return Err("仓库路径为空".into());
    }
    let candidate = PathBuf::from(raw);
    if !candidate.exists() {
        return Err(format!("路径不存在：{}", raw));
    }
    let canonical = normalize_path(
        candidate
            .canonicalize()
            .map_err(|e| format!("无法解析路径：{}（{}）", raw, e))?,
    );
    if !canonical.is_dir() {
        return Err(format!("不是目录：{}", raw));
    }
    let out = run_str(&canonical, &["rev-parse", "--git-dir"])?;
    if !out.ok() {
        return Err(format!("不是有效的 Git 仓库：{}", raw));
    }
    Ok(canonical)
}

pub fn git_dir(root: &Path) -> Result<PathBuf, String> {
    let text = exec(root, &["rev-parse", "--git-dir"])?;
    let rel = text.trim();
    let path = PathBuf::from(rel);
    let absolute = if path.is_absolute() { path } else { root.join(path) };
    Ok(absolute)
}

pub fn is_bare(root: &Path) -> bool {
    match exec(root, &["rev-parse", "--is-bare-repository"]) {
        Ok(text) => text.trim() == "true",
        Err(_) => false,
    }
}

pub fn git_version(root: &Path) -> String {
    match exec(root, &["--version"]) {
        Ok(text) => text.trim().to_string(),
        Err(e) => e,
    }
}

/// 分支名 / 标签名合法性（比 git check-ref-format 更严格，避免任何注入）
pub fn validate_ref_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("名称不能为空".into());
    }
    if name.starts_with('-') {
        return Err("名称不能以 - 开头".into());
    }
    if name.starts_with('/') || name.ends_with('/') {
        return Err("名称不能以 / 开头或结尾".into());
    }
    if name.ends_with('.') || name.ends_with(".lock") {
        return Err("名称不能以 . 或 .lock 结尾".into());
    }
    if name.contains("..") || name.contains("//") || name.contains("@{") {
        return Err("名称包含非法字符序列".into());
    }
    for ch in name.chars() {
        if ch.is_control() || ch.is_whitespace() {
            return Err("名称不能包含空白或控制字符".into());
        }
        if "~^:?*[\\".contains(ch) {
            return Err(format!("名称不能包含字符 {}", ch));
        }
    }
    Ok(())
}

pub fn validate_hash(hash: &str) -> Result<(), String> {
    let trimmed = hash.trim();
    if trimmed.len() < 4 || trimmed.len() > 40 {
        return Err(format!("提交 Hash 长度非法：{}", trimmed));
    }
    if !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("提交 Hash 非法：{}", trimmed));
    }
    Ok(())
}

/// 提交对象是否存在且为 commit
pub fn commit_exists(root: &Path, hash: &str) -> bool {
    let spec = format!("{}^{{commit}}", hash);
    is_ok(root, &["cat-file", "-e", spec.as_str()])
}

pub fn rev_parse(root: &Path, rev: &str) -> Option<String> {
    match exec(root, &["rev-parse", "--verify", "-q", rev]) {
        Ok(text) => {
            let t = text.trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        }
        Err(_) => None,
    }
}

pub fn branch_tip(root: &Path, name: &str) -> Option<String> {
    rev_parse(root, &format!("refs/heads/{}", name))
}

pub fn tag_tip(root: &Path, name: &str) -> Option<String> {
    rev_parse(root, &format!("refs/tags/{}", name))
}

pub fn is_ancestor(root: &Path, ancestor: &str, descendant: &str) -> bool {
    is_ok(root, &["merge-base", "--is-ancestor", ancestor, descendant])
}

pub fn merge_base(root: &Path, a: &str, b: &str) -> Option<String> {
    let text = exec(root, &["merge-base", a, b]).ok()?;
    let t = text.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

pub fn current_branch(root: &Path) -> Option<String> {
    let out = run_str(root, &["symbolic-ref", "--short", "-q", "HEAD"]).ok()?;
    if !out.ok() {
        return None;
    }
    let name = out.stdout.trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

pub fn head_hash(root: &Path) -> Option<String> {
    rev_parse(root, "HEAD")
}

pub fn local_branches(root: &Path) -> Vec<String> {
    lines(root, &["for-each-ref", "--format=%(refname:short)", "refs/heads"])
}

pub fn snapshot_refs(root: &Path) -> Vec<crate::model::RefSnapshot> {
    let out = match run_str(
        root,
        &["for-each-ref", "--format=%(refname) %(objectname)", "refs/heads", "refs/tags"],
    ) {
        Ok(o) if o.ok() => o,
        _ => return vec![],
    };
    out.stdout
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let refname = parts.next()?.to_string();
            let hash = parts.next()?.to_string();
            Some(crate::model::RefSnapshot { refname, hash })
        })
        .collect()
}

/// 检测冲突：索引中存在未合并条目
pub fn has_conflicts(dir: &Path) -> bool {
    match exec(dir, &["ls-files", "-u"]) {
        Ok(text) => !text.trim().is_empty(),
        Err(_) => false,
    }
}

/// 工作区是否存在未提交修改（不含未跟踪文件）
pub fn is_worktree_clean(root: &Path) -> bool {
    match exec(root, &["status", "--porcelain=v1", "--untracked-files=no"]) {
        Ok(text) => text.trim().is_empty(),
        Err(_) => false,
    }
}

/// 终止进行中的操作，让仓库回到可操作状态
pub fn abort_in_progress(root: &Path, kind: &str) {
    match kind {
        "merge" => {
            let _ = run_str(root, &["merge", "--abort"]);
        }
        "rebase" => {
            let _ = run_str(root, &["rebase", "--abort"]);
        }
        "cherry-pick" => {
            let _ = run_str(root, &["cherry-pick", "--abort"]);
        }
        "revert" => {
            let _ = run_str(root, &["revert", "--abort"]);
        }
        _ => {}
    }
}

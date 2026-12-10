//! 提交历史读取：把结构化 Git 信息组装成 DAG 模型。

use std::collections::HashMap;
use std::path::Path;

use crate::git;
use crate::model::{Branch, Commit, CommitDetail, Graph, HeadState, Tag};

/// 单次读取的提交上限，避免超大仓库阻塞 UI
pub const MAX_COMMITS: usize = 6000;

#[derive(Debug, Clone)]
pub struct NamedRef {
    pub name: String,
    pub hash: String,
    pub annotated: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RefsInfo {
    pub heads: Vec<NamedRef>,
    pub remotes: Vec<NamedRef>,
    pub tags: Vec<NamedRef>,
}

fn parse_hash_ref_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let mut it = line.split_whitespace();
            let hash = it.next()?.to_string();
            let name = it.next()?.to_string();
            if hash.len() < 7 || name.is_empty() {
                return None;
            }
            Some((hash, name))
        })
        .collect()
}

fn show_ref(root: &Path, args: &[&str]) -> Vec<(String, String)> {
    match git::run_str(root, args) {
        Ok(out) if out.ok() => parse_hash_ref_lines(&out.stdout),
        _ => vec![],
    }
}

/// for-each-ref 支持前缀匹配，用于按 refs 命名空间枚举
fn for_each_ref(root: &Path, prefix: &str) -> Vec<(String, String)> {
    match git::run_str(root, &["for-each-ref", "--format=%(objectname) %(refname)", prefix]) {
        Ok(out) if out.ok() => parse_hash_ref_lines(&out.stdout),
        _ => vec![],
    }
}

/// 收集本地分支、远程跟踪分支、标签（标签解引用到 commit）
pub fn collect_refs(root: &Path) -> RefsInfo {
    let mut info = RefsInfo::default();

    for (hash, name) in show_ref(root, &["show-ref", "--heads"]) {
        if let Some(short) = name.strip_prefix("refs/heads/") {
            info.heads.push(NamedRef { name: short.to_string(), hash, annotated: false });
        }
    }

    for (hash, name) in for_each_ref(root, "refs/remotes") {
        if let Some(short) = name.strip_prefix("refs/remotes/") {
            if short.ends_with("/HEAD") {
                continue;
            }
            info.remotes.push(NamedRef { name: short.to_string(), hash, annotated: false });
        }
    }

    let mut peeled: HashMap<String, String> = HashMap::new();
    let mut annotated: Vec<String> = vec![];
    for (hash, name) in show_ref(root, &["show-ref", "--tags", "--dereference"]) {
        if let Some(base) = name.strip_suffix("^{}") {
            peeled.insert(base.to_string(), hash);
            annotated.push(base.to_string());
        }
    }
    for (hash, name) in show_ref(root, &["show-ref", "--tags"]) {
        if name.ends_with("^{}") {
            continue;
        }
        if let Some(short) = name.strip_prefix("refs/tags/") {
            let commit_hash = peeled.get(&name).cloned().unwrap_or(hash);
            let is_annotated = annotated.iter().any(|a| a == &name);
            info.tags.push(NamedRef {
                name: short.to_string(),
                hash: commit_hash,
                annotated: is_annotated,
            });
        }
    }

    info
}

fn upstream_of(root: &Path, branch: &str) -> Option<String> {
    let spec = format!("{}@{{upstream}}", branch);
    match git::exec(root, &["rev-parse", "--abbrev-ref", spec.as_str()]) {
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

fn ahead_behind(root: &Path, branch: &str, upstream: &str) -> (u32, u32) {
    let spec = format!("{}...{}", branch, upstream);
    match git::exec(root, &["rev-list", "--left-right", "--count", spec.as_str()]) {
        Ok(text) => {
            let mut parts = text.split_whitespace();
            let ahead = parts.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let behind = parts.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            (ahead, behind)
        }
        Err(_) => (0, 0),
    }
}

fn parse_commits(raw: &str) -> (Vec<Commit>, bool) {
    let mut commits: Vec<Commit> = vec![];
    let mut truncated = false;

    for record in raw.split('\u{1e}') {
        let rec = record.trim_matches(|c| c == '\n' || c == '\r' || c == ' ');
        if rec.is_empty() {
            continue;
        }
        let fields: Vec<&str> = rec.split('\u{1f}').collect();
        if fields.len() < 7 {
            continue;
        }
        if commits.len() >= MAX_COMMITS {
            truncated = true;
            break;
        }
        let parents: Vec<String> = fields[2]
            .split_whitespace()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        commits.push(Commit {
            hash: fields[0].to_string(),
            short_hash: fields[1].to_string(),
            message: fields[6].trim().to_string(),
            author: fields[3].to_string(),
            author_email: fields[4].to_string(),
            timestamp: fields[5].parse::<i64>().unwrap_or(0),
            is_merge: parents.len() > 1,
            parent_hashes: parents,
            child_hashes: vec![],
            is_head: false,
            branches: vec![],
            tags: vec![],
        });
    }

    (commits, truncated)
}

pub fn build_graph(root: &Path) -> Result<Graph, String> {
    let status = crate::status::load(root);
    let current = git::current_branch(root);
    let head = git::head_hash(root);

    let head_state = match (&current, &head) {
        (Some(branch), _) => HeadState {
            mode: "branch".into(),
            branch: Some(branch.clone()),
            hash: head.clone(),
        },
        (None, Some(hash)) => HeadState {
            mode: "detached".into(),
            branch: None,
            hash: Some(hash.clone()),
        },
        (None, None) => HeadState { mode: "unborn".into(), branch: None, hash: None },
    };

    let out = git::run_str(
        root,
        &[
            "log",
            "--all",
            "--topo-order",
            "--no-show-signature",
            "--pretty=format:%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1e",
        ],
    )?;

    let mut commits = if out.ok() { parse_commits(&out.stdout).0 } else { vec![] };
    let truncated = commits.len() >= MAX_COMMITS;

    let refs = collect_refs(root);

    let mut child_map: HashMap<String, Vec<String>> = HashMap::new();
    for commit in &commits {
        for parent in &commit.parent_hashes {
            child_map.entry(parent.clone()).or_default().push(commit.hash.clone());
        }
    }

    let mut branch_names: HashMap<String, Vec<String>> = HashMap::new();
    for item in refs.heads.iter().chain(refs.remotes.iter()) {
        branch_names.entry(item.hash.clone()).or_default().push(item.name.clone());
    }
    let mut tag_names: HashMap<String, Vec<String>> = HashMap::new();
    for tag in &refs.tags {
        tag_names.entry(tag.hash.clone()).or_default().push(tag.name.clone());
    }

    let head_hash_value = head.clone();
    for commit in &mut commits {
        commit.child_hashes = child_map.get(&commit.hash).cloned().unwrap_or_default();
        commit.is_head = match &head_hash_value {
            Some(h) => h == &commit.hash,
            None => false,
        };
        let mut names = branch_names.get(&commit.hash).cloned().unwrap_or_default();
        names.sort_by_key(|n| n.contains('/'));
        commit.branches = names;
        commit.tags = tag_names.get(&commit.hash).cloned().unwrap_or_default();
    }

    let mut branches: Vec<Branch> = vec![];
    for item in &refs.heads {
        let upstream = upstream_of(root, &item.name);
        let (ahead, behind) = match &upstream {
            Some(up) => ahead_behind(root, &item.name, up),
            None => (0, 0),
        };
        branches.push(Branch {
            name: item.name.clone(),
            commit_hash: item.hash.clone(),
            is_current: current.as_deref() == Some(item.name.as_str()),
            is_remote: false,
            upstream,
            is_protected: false,
            ahead,
            behind,
        });
    }
    for item in &refs.remotes {
        branches.push(Branch {
            name: item.name.clone(),
            commit_hash: item.hash.clone(),
            is_current: false,
            is_remote: true,
            upstream: None,
            is_protected: true,
            ahead: 0,
            behind: 0,
        });
    }

    let tags: Vec<Tag> = refs
        .tags
        .iter()
        .map(|t| Tag {
            name: t.name.clone(),
            commit_hash: t.hash.clone(),
            is_annotated: t.annotated,
        })
        .collect();

    Ok(Graph {
        commits,
        branches,
        tags,
        head: head_state,
        current_branch: current,
        repository_status: status,
        loaded_at: now_millis(),
        truncated,
    })
}

pub fn load_graph(path: &str) -> Result<Graph, String> {
    let root = crate::repository::require(path)?;
    build_graph(&root)
}

fn parse_shortstat(text: &str) -> (u32, u32, u32) {
    let mut files = 0u32;
    let mut insertions = 0u32;
    let mut deletions = 0u32;
    for line in text.lines() {
        let lower = line.trim();
        if lower.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = lower.split_whitespace().collect();
        let mut i = 0;
        while i + 1 < tokens.len() {
            let value = tokens[i].parse::<u32>().ok();
            if let Some(number) = value {
                let next = tokens[i + 1];
                if next.starts_with("file") {
                    files = number;
                } else if next.starts_with("insertion") {
                    insertions = number;
                } else if next.starts_with("deletion") {
                    deletions = number;
                }
            }
            i += 1;
        }
    }
    (files, insertions, deletions)
}

pub fn commit_detail(path: &str, hash: &str) -> Result<CommitDetail, String> {
    let root = crate::repository::require(path)?;
    git::validate_hash(hash)?;
    if !git::commit_exists(&root, hash) {
        return Err(format!("提交不存在：{}", hash));
    }

    let raw = git::exec(
        &root,
        &[
            "show",
            "-s",
            "--no-show-signature",
            "--format=%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%at%x1f%ct%x1f%P%x1f%B",
            hash,
        ],
    )?;
    let trimmed = raw.trim_end_matches(|c| c == '\n' || c == '\r');
    let fields: Vec<&str> = trimmed.split('\u{1f}').collect();
    if fields.len() < 9 {
        return Err("无法解析提交信息".into());
    }

    let parents: Vec<String> = fields[7]
        .split_whitespace()
        .map(|p| p.to_string())
        .filter(|p| !p.is_empty())
        .collect();

    let stat_text = git::exec(&root, &["show", "--shortstat", "--format=", "--no-renames", hash])
        .unwrap_or_default();
    let (files_changed, insertions, deletions) = parse_shortstat(&stat_text);

    let mut child_hashes: Vec<String> = vec![];
    let children_raw = git::lines(
        &root,
        &["rev-list", "--all", "--children", "--max-count=6000"],
    );
    for line in children_raw {
        let mut parts = line.split_whitespace();
        if let Some(first) = parts.next() {
            if first == hash {
                child_hashes = parts.map(|c| c.to_string()).collect();
                break;
            }
        }
    }

    let refs = collect_refs(&root);
    let branches = refs
        .heads
        .iter()
        .chain(refs.remotes.iter())
        .filter(|r| r.hash == hash)
        .map(|r| r.name.clone())
        .collect();
    let tags = refs
        .tags
        .iter()
        .filter(|r| r.hash == hash)
        .map(|r| r.name.clone())
        .collect();

    Ok(CommitDetail {
        hash: fields[0].to_string(),
        message: fields[8].trim_end().to_string(),
        author: fields[1].to_string(),
        author_email: fields[2].to_string(),
        committer: fields[3].to_string(),
        committer_email: fields[4].to_string(),
        authored_at: fields[5].parse::<i64>().unwrap_or(0),
        committed_at: fields[6].parse::<i64>().unwrap_or(0),
        parent_hashes: parents.clone(),
        child_hashes,
        branches,
        tags,
        files_changed,
        insertions,
        deletions,
        is_merge: parents.len() > 1,
    })
}

pub fn now_millis() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

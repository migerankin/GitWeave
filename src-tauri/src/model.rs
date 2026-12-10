//! 与前端共享的数据模型（serde camelCase）。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub hash: String,
    pub short_hash: String,
    pub message: String,
    pub author: String,
    pub author_email: String,
    /// Unix 秒
    pub timestamp: i64,
    pub parent_hashes: Vec<String>,
    pub child_hashes: Vec<String>,
    pub is_merge: bool,
    pub is_head: bool,
    pub branches: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub commit_hash: String,
    pub is_current: bool,
    pub is_remote: bool,
    pub upstream: Option<String>,
    pub is_protected: bool,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub name: String,
    pub commit_hash: String,
    pub is_annotated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadState {
    /// branch | detached | unborn
    pub mode: String,
    pub branch: Option<String>,
    pub hash: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryStatus {
    pub is_dirty: bool,
    pub staged: u32,
    pub unstaged: u32,
    pub untracked: u32,
    /// merge | rebase | cherry-pick | revert | bisect | null
    pub in_progress: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub remotes: Vec<String>,
    pub is_bare: bool,
    pub git_version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub commits: Vec<Commit>,
    pub branches: Vec<Branch>,
    pub tags: Vec<Tag>,
    pub head: HeadState,
    pub current_branch: Option<String>,
    pub repository_status: RepositoryStatus,
    pub loaded_at: i64,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    pub path: String,
    pub name: String,
    pub git_dir: String,
    pub git_version: String,
    pub is_bare: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub hash: String,
    pub message: String,
    pub author: String,
    pub author_email: String,
    pub committer: String,
    pub committer_email: String,
    pub authored_at: i64,
    pub committed_at: i64,
    pub parent_hashes: Vec<String>,
    pub child_hashes: Vec<String>,
    pub branches: Vec<String>,
    pub tags: Vec<String>,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub is_merge: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OperationRequest {
    #[serde(rename = "type")]
    pub op_type: String,
    pub commit: Option<String>,
    pub commits: Option<Vec<String>>,
    pub branch: Option<String>,
    pub target_branch: Option<String>,
    pub name: Option<String>,
    pub message: Option<String>,
    pub reset_mode: Option<String>,
    pub no_ff: Option<bool>,
    pub allow_dangerous: Option<bool>,
    pub simulate: Option<bool>,
    pub boundary: Option<String>,
}

impl OperationRequest {
    pub fn commit_hashes(&self) -> Vec<String> {
        let mut result: Vec<String> = self.commits.clone().unwrap_or_default();
        if result.is_empty() {
            if let Some(single) = &self.commit {
                result.push(single.clone());
            }
        }
        result
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationMessage {
    /// error | warning | info
    pub level: String,
    pub message: String,
}

impl ValidationMessage {
    pub fn error(message: impl Into<String>) -> Self {
        ValidationMessage { level: "error".into(), message: message.into() }
    }
    pub fn warning(message: impl Into<String>) -> Self {
        ValidationMessage { level: "warning".into(), message: message.into() }
    }
    pub fn info(message: impl Into<String>) -> Self {
        ValidationMessage { level: "info".into(), message: message.into() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandPreview {
    pub args: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchChange {
    pub name: String,
    /// move | create | delete | rename
    pub action: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RewrittenCommit {
    pub old_hash: String,
    pub new_hash: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefSnapshot {
    pub refname: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationPlan {
    pub id: String,
    #[serde(rename = "type")]
    pub op_type: String,
    pub title: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub affected_commits: Vec<String>,
    pub affected_branches: Vec<BranchChange>,
    pub commands: Vec<CommandPreview>,
    pub preview_graph: Option<Graph>,
    pub risk_level: String,
    pub conflict_status: String,
    pub conflict_details: Vec<String>,
    pub is_valid: bool,
    pub validation_messages: Vec<ValidationMessage>,
    pub rewritten_commits: Vec<RewrittenCommit>,
    pub snapshot_refs: Vec<RefSnapshot>,
    pub undoable: bool,
    pub involves_remote: bool,
    pub requires_clean_worktree: bool,
    pub preview_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteResult {
    pub success: bool,
    pub error: Option<String>,
    pub graph: Option<Graph>,
    pub executed_commands: Vec<String>,
    pub undo_id: Option<String>,
    pub output: String,
}

impl ExecuteResult {
    pub fn failed(message: impl Into<String>) -> Self {
        ExecuteResult {
            success: false,
            error: Some(message.into()),
            graph: None,
            executed_commands: vec![],
            undo_id: None,
            output: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationRecord {
    pub id: String,
    #[serde(rename = "type")]
    pub op_type: String,
    pub title: String,
    /// Unix 毫秒
    pub timestamp: i64,
    pub restored: bool,
    pub snapshot_refs: Vec<RefSnapshot>,
    pub post_refs: Vec<RefSnapshot>,
}

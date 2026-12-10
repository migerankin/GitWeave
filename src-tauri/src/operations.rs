//! Operation Interpreter 的后端侧：把操作请求编译成"操作计划"。
//! 计划包含校验结果、影响范围、将要执行的 Git 命令，以及真实预演得到的 DAG。

use std::path::Path;

use crate::model::{
    BranchChange, CommandPreview, OperationPlan, OperationRequest, RewrittenCommit,
    ValidationMessage,
};
use crate::{branch, cherry_pick, git, merge, preview, rebase, reset as reset_op, revert, tag, validator};

/// 需要工作区干净的历史操作
const REWRITE_OPS: [&str; 9] = [
    "rebase",
    "cherry-pick",
    "merge",
    "reset",
    "squash",
    "reorder",
    "amend",
    "revert",
    "move-branch",
];

/// 判断计划中是否真的会产生新提交（决定是否必须校验提交身份）
fn creates_commit(draft: &PlanDraft) -> bool {
    draft.commands.iter().any(|command| {
        let first = command.args.first().map(|s| s.as_str()).unwrap_or("");
        match first {
            "commit" | "cherry-pick" | "revert" | "rebase" => true,
            "merge" => !command.args.iter().any(|a| a == "--ff-only"),
            _ => false,
        }
    })
}

pub struct PlanDraft {
    pub op_type: String,
    pub title: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub commands: Vec<CommandPreview>,
    pub affected_commits: Vec<String>,
    pub affected_branches: Vec<BranchChange>,
    pub risk_level: String,
    pub requires_clean_worktree: bool,
    pub involves_remote: bool,
    pub undoable: bool,
    pub needs_preview: bool,
    pub messages: Vec<ValidationMessage>,
}

impl PlanDraft {
    pub fn new(op_type: &str) -> Self {
        PlanDraft {
            op_type: op_type.to_string(),
            title: op_type.to_string(),
            source: None,
            target: None,
            commands: vec![],
            affected_commits: vec![],
            affected_branches: vec![],
            risk_level: "low".into(),
            requires_clean_worktree: false,
            involves_remote: false,
            undoable: true,
            needs_preview: false,
            messages: vec![],
        }
    }

    pub fn cmd(&mut self, args: &[&str], description: &str) {
        self.commands.push(CommandPreview {
            args: args.iter().map(|a| a.to_string()).collect(),
            description: description.to_string(),
        });
    }

    pub fn cmd_vec(&mut self, args: Vec<String>, description: &str) {
        self.commands.push(CommandPreview { args, description: description.to_string() });
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.messages.push(ValidationMessage::error(message));
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.messages.push(ValidationMessage::warning(message));
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.messages.push(ValidationMessage::info(message));
    }

    pub fn branch_change(
        &mut self,
        name: &str,
        action: &str,
        from: Option<String>,
        to: Option<String>,
    ) {
        self.affected_branches.push(BranchChange {
            name: name.to_string(),
            action: action.to_string(),
            from,
            to,
        });
    }

    pub fn valid(&self) -> bool {
        !self.messages.iter().any(|m| m.level == "error")
    }

    /// 切回用户原本所在的位置（命令序列里中途 checkout 过别的分支）
    pub fn restore_checkout(&mut self, facts: &validator::Facts, branch_used: &str) {
        match &facts.current_branch {
            Some(current) if current != branch_used => {
                self.cmd(&["checkout", current.as_str()], "切换回原分支");
            }
            None => {
                if let Some(head) = &facts.head {
                    self.cmd(&["checkout", "--detach", head.as_str()], "恢复分离 HEAD 状态");
                }
            }
            _ => {}
        }
    }
}

fn unique_id(prefix: &str) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", prefix, nanos)
}

fn has_upstream(root: &Path, branch: &str) -> bool {
    let spec = format!("{}@{{upstream}}", branch);
    git::is_ok(root, &["rev-parse", "--abbrev-ref", spec.as_str()])
}

pub fn draft_for(root: &Path, req: &OperationRequest, facts: &validator::Facts) -> PlanDraft {
    let mut draft = PlanDraft::new(&req.op_type);

    let result = match req.op_type.as_str() {
        "checkout" => branch::checkout(root, facts, req, &mut draft),
        "create-branch" => branch::create(root, facts, req, &mut draft),
        "delete-branch" => branch::delete(root, facts, req, &mut draft),
        "rename-branch" => branch::rename(root, facts, req, &mut draft),
        "move-branch" => reset_op::move_branch(root, facts, req, &mut draft),
        "reset" => reset_op::reset(root, facts, req, &mut draft),
        "cherry-pick" => cherry_pick::cherry_pick(root, facts, req, &mut draft),
        "merge" => merge::merge(root, facts, req, &mut draft),
        "rebase" => rebase::rebase(root, facts, req, &mut draft),
        "squash" => rebase::squash(root, facts, req, &mut draft),
        "reorder" => rebase::reorder(root, facts, req, &mut draft),
        "amend" => rebase::amend(root, facts, req, &mut draft),
        "revert" => revert::revert(root, facts, req, &mut draft),
        "create-tag" => tag::create(root, facts, req, &mut draft),
        "delete-tag" => tag::delete(root, facts, req, &mut draft),
        other => Err(format!("不支持的操作类型：{}", other)),
    };

    if let Err(message) = result {
        draft.error(message);
    }

    // 通用安全规则
    if facts.in_progress.is_some() {
        draft.error(format!(
            "仓库存在进行中的 {} 操作，必须先在命令行完成或终止后再操作",
            facts.in_progress.clone().unwrap_or_default()
        ));
    }
    if REWRITE_OPS.contains(&req.op_type.as_str()) && draft.requires_clean_worktree && !facts.clean {
        draft.error("工作区或暂存区存在未提交修改，禁止执行该操作（未提交修改不会被静默覆盖）");
    }
    if creates_commit(&draft) && !facts.has_identity {
        draft.error(
            "仓库未配置 git user.name / user.email，Git 无法创建提交。请先配置提交身份后再操作",
        );
    }
    if draft.risk_level != "high" && !draft.valid() {
        draft.risk_level = "blocked".into();
    }
    draft
}

pub fn build_plan(path: &str, req: &OperationRequest, simulate: bool) -> Result<OperationPlan, String> {
    let root = crate::repository::require(path)?;
    let facts = validator::collect(&root);
    let mut draft = draft_for(&root, req, &facts);
    let snapshot = git::snapshot_refs(&root);

    let mut preview_graph = None;
    let mut conflict_status = "not-needed".to_string();
    let mut conflict_details: Vec<String> = vec![];
    let mut rewritten: Vec<RewrittenCommit> = vec![];
    let mut duration_ms = 0u64;

    let should_simulate =
        draft.needs_preview && draft.valid() && simulate && !draft.commands.is_empty();

    if should_simulate {
        let outcome = preview::simulate(&root, &draft.commands);
        duration_ms = outcome.duration_ms;
        conflict_status = outcome.status.clone();
        conflict_details = outcome.details.clone();
        let outcome_error = outcome.error.clone();

        if outcome.status == "detected" {
            draft.error(format!(
                "预演检测到冲突，已阻断执行：{}",
                outcome.details.join("；")
            ));
        } else if outcome.status == "unknown" {
            draft.error(format!(
                "无法完成安全的 Git 预演，已阻断执行：{}",
                outcome_error.unwrap_or_else(|| "未知原因".into())
            ));
        } else if let Some(graph) = outcome.graph {
            rewritten = preview::map_rewritten(&root, &draft.affected_commits, &graph);

            // Squash / Amend 会改变提交信息，无法按 (信息, 时间) 映射，
            // 但语义上它们都收敛到分支尖端的新提交
            if matches!(draft.op_type.as_str(), "squash" | "amend") {
                let branch_name = req
                    .branch
                    .clone()
                    .or_else(|| facts.current_branch.clone());
                if let Some(name) = branch_name {
                    if let Some(branch) = graph.branches.iter().find(|b| b.name == name) {
                        let tip = branch.commit_hash.clone();
                        for item in rewritten.iter_mut() {
                            if item.new_hash.is_none() {
                                item.new_hash = Some(tip.clone());
                            }
                        }
                    }
                }
            }

            for change in draft.affected_branches.iter_mut() {
                if change.action == "move" {
                    if let Some(branch) = graph.branches.iter().find(|b| b.name == change.name) {
                        change.to = Some(branch.commit_hash.clone());
                    }
                }
            }
            preview_graph = Some(graph);
        }
    }

    if draft.risk_level != "high" && !draft.valid() {
        draft.risk_level = "blocked".into();
    }

    let involves_remote = draft.involves_remote
        || req
            .branch
            .as_deref()
            .map(|b| has_upstream(&root, b))
            .unwrap_or(false)
        || req
            .target_branch
            .as_deref()
            .map(|b| has_upstream(&root, b))
            .unwrap_or(false);

    let is_valid = draft.valid();

    Ok(OperationPlan {
        id: unique_id("plan"),
        op_type: draft.op_type,
        title: draft.title,
        source: draft.source,
        target: draft.target,
        affected_commits: draft.affected_commits,
        affected_branches: draft.affected_branches,
        commands: draft.commands,
        preview_graph,
        risk_level: draft.risk_level,
        conflict_status,
        conflict_details,
        is_valid,
        validation_messages: draft.messages,
        rewritten_commits: rewritten,
        snapshot_refs: snapshot,
        undoable: draft.undoable,
        involves_remote,
        requires_clean_worktree: draft.requires_clean_worktree,
        preview_duration_ms: duration_ms,
    })
}

pub fn plan(path: &str, req: &OperationRequest) -> Result<OperationPlan, String> {
    build_plan(path, req, true)
}

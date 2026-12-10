/** Git 结构化数据模型（与 Rust 端 model.rs 保持字段一致，serde camelCase） */

export interface Commit {
  hash: string
  shortHash: string
  message: string
  author: string
  authorEmail: string
  /** Unix 秒 */
  timestamp: number
  parentHashes: string[]
  childHashes: string[]
  isMerge: boolean
  isHead: boolean
  branches: string[]
  tags: string[]
}

export interface Branch {
  /** 短名，如 main / feature/x / origin/main */
  name: string
  commitHash: string
  isCurrent: boolean
  isRemote: boolean
  /** 上游分支短名，无则为 null */
  upstream: string | null
  isProtected: boolean
  ahead: number
  behind: number
}

export interface Tag {
  name: string
  commitHash: string
  isAnnotated: boolean
}

export type HeadMode = 'branch' | 'detached' | 'unborn'

export interface HeadState {
  mode: HeadMode
  branch: string | null
  hash: string | null
}

export type GitInProgress = 'merge' | 'rebase' | 'cherry-pick' | 'revert' | 'bisect' | null

export interface RepositoryStatus {
  isDirty: boolean
  staged: number
  unstaged: number
  untracked: number
  inProgress: GitInProgress
  ahead: number
  behind: number
  remotes: string[]
  isBare: boolean
  gitVersion: string
}

export interface Graph {
  commits: Commit[]
  branches: Branch[]
  tags: Tag[]
  head: HeadState
  currentBranch: string | null
  repositoryStatus: RepositoryStatus
  /** 读取时间戳，用于检测过期 */
  loadedAt: number
  truncated: boolean
}

export interface RepoInfo {
  path: string
  name: string
  gitDir: string
  gitVersion: string
  isBare: boolean
}

/** 操作类型枚举（字符串常量，与 Rust 端保持一致） */
export type OperationType =
  | 'checkout'
  | 'create-branch'
  | 'delete-branch'
  | 'rename-branch'
  | 'move-branch'
  | 'reset'
  | 'cherry-pick'
  | 'merge'
  | 'rebase'
  | 'revert'
  | 'squash'
  | 'reorder'
  | 'amend'
  | 'create-tag'
  | 'delete-tag'

export type ResetMode = 'soft' | 'mixed' | 'hard'

/** 前端提交给后端的操作请求。字段按需填充，后端按 type 使用。 */
export interface OperationRequest {
  type: OperationType
  /** 单个目标提交 */
  commit?: string
  /** 多个提交（需按从旧到新的顺序） */
  commits?: string[]
  /** 分支名（操作主体） */
  branch?: string
  /** 目标分支名 */
  targetBranch?: string
  /** 新分支名 / 新标签名 */
  name?: string
  /** Rebase 的重放边界提交（--onto 中的 upstream） */
  boundary?: string
  /** 提交信息 */
  message?: string
  resetMode?: ResetMode
  noFf?: boolean
  /** 高风险确认（Hard Reset / 强删未合并分支） */
  allowDangerous?: boolean
  /** 冲突预演要求（默认 true） */
  simulate?: boolean
}

export type RiskLevel = 'low' | 'medium' | 'high' | 'blocked'
export type ConflictStatus = 'none' | 'detected' | 'unknown' | 'not-needed'

export interface ValidationMessage {
  level: 'error' | 'warning' | 'info'
  message: string
}

export interface CommandPreview {
  args: string[]
  description: string
}

export interface BranchChange {
  name: string
  action: 'move' | 'create' | 'delete' | 'rename'
  from: string | null
  to: string | null
}

export interface RewrittenCommit {
  oldHash: string
  newHash: string | null
  message: string
}

export interface RefSnapshot {
  refname: string
  hash: string
}

export interface OperationPlan {
  id: string
  type: OperationType
  title: string
  source: string | null
  target: string | null
  affectedCommits: string[]
  affectedBranches: BranchChange[]
  commands: CommandPreview[]
  previewGraph: Graph | null
  riskLevel: RiskLevel
  conflictStatus: ConflictStatus
  conflictDetails: string[]
  isValid: boolean
  validationMessages: ValidationMessage[]
  rewrittenCommits: RewrittenCommit[]
  snapshotRefs: RefSnapshot[]
  undoable: boolean
  involvesRemote: boolean
  requiresCleanWorktree: boolean
  /** 预演耗时（毫秒） */
  previewDurationMs: number
}

export interface ExecuteResult {
  success: boolean
  error: string | null
  graph: Graph | null
  executedCommands: string[]
  undoId: string | null
  /** 命令输出的关键信息（如 merge 结果） */
  output: string
}

export interface OperationRecord {
  id: string
  type: OperationType
  title: string
  timestamp: number
  restored: boolean
  snapshotRefs: RefSnapshot[]
  postRefs: RefSnapshot[]
}

export interface CommitDetail {
  hash: string
  message: string
  author: string
  authorEmail: string
  committer: string
  committerEmail: string
  authoredAt: number
  committedAt: number
  parentHashes: string[]
  childHashes: string[]
  branches: string[]
  tags: string[]
  filesChanged: number
  insertions: number
  deletions: number
  isMerge: boolean
}

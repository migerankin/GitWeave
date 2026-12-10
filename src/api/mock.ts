/**
 * 浏览器预览模式的假数据源。
 * 仅在非 Tauri 环境（纯浏览器）下使用，明确不做任何真实 Git 操作，
 * 执行按钮会被禁用，界面上始终显示"浏览器预览模式"提示。
 */
import type {
  Branch,
  Commit,
  CommitDetail,
  Graph,
  OperationPlan,
  OperationRecord,
  OperationRequest,
  RepositoryStatus,
  Tag,
  ValidationMessage
} from '@/types/git'

interface RawCommit {
  hash: string
  short: string
  message: string
  author: string
  email: string
  parents: string[]
  day: number
  tags?: string[]
}

const RAW: RawCommit[] = [
  {
    hash: '4f2a1b9c8d7e6f504132435465768798a9b0c1d2',
    short: '4f2a1b9',
    message: '初始化项目结构与构建配置',
    author: '林深',
    email: 'linshen@example.com',
    parents: [],
    day: 0
  },
  {
    hash: '8c31d47a2b3c4d5e6f708192a3b4c5d6e7f80912',
    short: '8c31d47',
    message: '添加登录页面与表单校验',
    author: '林深',
    email: 'linshen@example.com',
    parents: ['4f2a1b9c8d7e6f504132435465768798a9b0c1d2'],
    day: 1
  },
  {
    hash: '1de90f2b3c4d5e6f708192a3b4c5d6e7f80912a3',
    short: '1de90f2',
    message: '修复按钮在深色主题下的对比度',
    author: '周叶',
    email: 'zhouye@example.com',
    parents: ['8c31d47a2b3c4d5e6f708192a3b4c5d6e7f80912'],
    day: 2
  },
  {
    hash: '7ba22c53d4e5f60718293a4b5c6d7e8f901a2b3c',
    short: '7ba22c5',
    message: '新增统计模块骨架',
    author: '苏禾',
    email: 'suhe@example.com',
    parents: ['8c31d47a2b3c4d5e6f708192a3b4c5d6e7f80912'],
    day: 3
  },
  {
    hash: '33af8d14e5f60718293a4b5c6d7e8f901a2b3c4d',
    short: '33af8d1',
    message: '统计模块：补齐图表组件与数据聚合',
    author: '苏禾',
    email: 'suhe@example.com',
    parents: ['7ba22c53d4e5f60718293a4b5c6d7e8f901a2b3c'],
    day: 4
  },
  {
    hash: '6cc3e18f60718293a4b5c6d7e8f901a2b3c4d5e',
    short: '6cc3e18',
    message: '实验性：基于 LRU 的本地缓存层',
    author: '苏禾',
    email: 'suhe@example.com',
    parents: ['1de90f2b3c4d5e6f708192a3b4c5d6e7f80912a3'],
    day: 4
  },
  {
    hash: '9c4e6f07182930a4b5c6d7e8f901a2b3c4d5e6f7',
    short: '9c4e6f0',
    message: '合并分支 feature/stats 到 main',
    author: '林深',
    email: 'linshen@example.com',
    parents: [
      '1de90f2b3c4d5e6f708192a3b4c5d6e7f80912a3',
      '33af8d14e5f60718293a4b5c6d7e8f901a2b3c4d'
    ],
    day: 5
  },
  {
    hash: '2ab77e3829a4b5c6d7e8f901a2b3c4d5e6f70819',
    short: '2ab77e3',
    message: '优化日志输出格式，统一前缀',
    author: '周叶',
    email: 'zhouye@example.com',
    parents: ['9c4e6f07182930a4b5c6d7e8f901a2b3c4d5e6f7'],
    day: 6
  },
  {
    hash: '5fd0a42182930a4b5c6d7e8f901a2b3c4d5e6f70',
    short: '5fd0a42',
    message: '补充部署文档与发布说明',
    author: '林深',
    email: 'linshen@example.com',
    parents: ['2ab77e3829a4b5c6d7e8f901a2b3c4d5e6f70819'],
    day: 7,
    tags: ['v1.0.0', 'release']
  }
]

const BASE_TS = Math.floor(new Date('2026-11-20T09:12:00Z').getTime() / 1000)

function buildGraph(): Graph {
  const branchesRaw: { name: string; hash: string; current: boolean; remote: boolean; upstream: string | null }[] = [
    { name: 'main', hash: '5fd0a42182930a4b5c6d7e8f901a2b3c4d5e6f70', current: true, remote: false, upstream: 'origin/main' },
    { name: 'feature/stats', hash: '33af8d14e5f60718293a4b5c6d7e8f901a2b3c4d', current: false, remote: false, upstream: null },
    { name: 'experiment/cache', hash: '6cc3e18f60718293a4b5c6d7e8f901a2b3c4d5e', current: false, remote: false, upstream: null },
    { name: 'origin/main', hash: '2ab77e3829a4b5c6d7e8f901a2b3c4d5e6f70819', current: false, remote: true, upstream: null }
  ]

  const childMap = new Map<string, string[]>()
  RAW.forEach((raw) => {
    raw.parents.forEach((p) => {
      const list = childMap.get(p) ?? []
      list.push(raw.hash)
      childMap.set(p, list)
    })
  })

  const branches: Branch[] = branchesRaw.map((b) => ({
    name: b.name,
    commitHash: b.hash,
    isCurrent: b.current,
    isRemote: b.remote,
    upstream: b.upstream,
    isProtected: b.remote,
    ahead: b.name === 'main' ? 1 : 0,
    behind: b.name === 'feature/stats' ? 4 : 0
  }))

  const tags: Tag[] = [
    { name: 'v1.0.0', commitHash: '5fd0a42182930a4b5c6d7e8f901a2b3c4d5e6f70', isAnnotated: true },
    { name: 'release', commitHash: '5fd0a42182930a4b5c6d7e8f901a2b3c4d5e6f70', isAnnotated: false }
  ]

  const commits: Commit[] = RAW.map((raw) => ({
    hash: raw.hash,
    shortHash: raw.short,
    message: raw.message,
    author: raw.author,
    authorEmail: raw.email,
    timestamp: BASE_TS + raw.day * 3600 * 5,
    parentHashes: raw.parents,
    childHashes: childMap.get(raw.hash) ?? [],
    isMerge: raw.parents.length > 1,
    isHead: raw.hash === '5fd0a42182930a4b5c6d7e8f901a2b3c4d5e6f70',
    branches: branches.filter((b) => b.commitHash === raw.hash && !b.isRemote).map((b) => b.name),
    tags: tags.filter((t) => t.commitHash === raw.hash).map((t) => t.name)
  }))

  const status: RepositoryStatus = {
    isDirty: false,
    staged: 0,
    unstaged: 0,
    untracked: 1,
    inProgress: null,
    ahead: 1,
    behind: 0,
    remotes: ['origin'],
    isBare: false,
    gitVersion: '2.41.0.windows.3 (预览数据)'
  }

  return {
    commits,
    branches,
    tags,
    head: { mode: 'branch', branch: 'main', hash: '5fd0a42182930a4b5c6d7e8f901a2b3c4d5e6f70' },
    currentBranch: 'main',
    repositoryStatus: status,
    loadedAt: Date.now(),
    truncated: false
  }
}

const graph = buildGraph()

export const MOCK_REPO_PATH = 'D:\\work\\gitweave-demo'

export function mockOpenRepository(): { path: string; name: string; gitDir: string; gitVersion: string; isBare: boolean } {
  return {
    path: MOCK_REPO_PATH,
    name: 'gitweave-demo',
    gitDir: `${MOCK_REPO_PATH}\\.git`,
    gitVersion: '2.41.0 (预览数据)',
    isBare: false
  }
}

export function mockLoadGraph(): Graph {
  return { ...graph, loadedAt: Date.now() }
}

export function mockCommitDetail(hash: string): CommitDetail {
  const commit = graph.commits.find((c) => c.hash === hash) ?? graph.commits[0]
  return {
    hash: commit.hash,
    message: `${commit.message}\n\nSigned-off-by: ${commit.author} <${commit.authorEmail}>`,
    author: commit.author,
    authorEmail: commit.authorEmail,
    committer: commit.author,
    committerEmail: commit.authorEmail,
    authoredAt: commit.timestamp,
    committedAt: commit.timestamp,
    parentHashes: commit.parentHashes,
    childHashes: commit.childHashes,
    branches: commit.branches,
    tags: commit.tags,
    filesChanged: 3 + (commit.hash.charCodeAt(0) % 5),
    insertions: 40 + (commit.hash.charCodeAt(1) % 60),
    deletions: 5 + (commit.hash.charCodeAt(2) % 20),
    isMerge: commit.isMerge
  }
}

function short(hash: string | null | undefined): string {
  return hash ? hash.slice(0, 7) : '—'
}

export function mockPlan(request: OperationRequest): OperationPlan {
  const messages: ValidationMessage[] = [
    { level: 'info', message: '浏览器预览模式：以下为前端推断的计划，未经真实 Git 预演。' }
  ]
  let title: string = request.type
  const commands: { args: string[]; description: string }[] = []
  let risk: OperationPlan['riskLevel'] = 'low'

  switch (request.type) {
    case 'checkout':
      title = `切换到分支 ${request.branch ?? ''}`
      commands.push({ args: ['checkout', request.branch ?? ''], description: '切换工作分支' })
      break
    case 'create-branch':
      title = `在提交 ${short(request.commit)} 上创建分支 ${request.name ?? ''}`
      commands.push({ args: ['branch', request.name ?? '', request.commit ?? ''], description: '创建分支' })
      break
    case 'delete-branch':
      title = `删除分支 ${request.branch ?? ''}`
      risk = 'medium'
      commands.push({ args: ['branch', '-d', request.branch ?? ''], description: '删除本地分支' })
      break
    case 'rename-branch':
      title = `重命名分支 ${request.branch ?? ''} → ${request.name ?? ''}`
      commands.push({ args: ['branch', '-m', request.branch ?? '', request.name ?? ''], description: '重命名分支' })
      break
    case 'move-branch':
      title = `移动分支指针 ${request.branch ?? ''} → ${short(request.commit)}`
      risk = request.resetMode === 'hard' ? 'high' : 'medium'
      commands.push({ args: ['branch', '-f', request.branch ?? '', request.commit ?? ''], description: '移动分支指针' })
      break
    case 'reset':
      title = `Reset ${request.resetMode ?? 'mixed'} ${request.branch ?? ''} → ${short(request.commit)}`
      risk = request.resetMode === 'hard' ? 'high' : 'medium'
      commands.push({ args: ['reset', `--${request.resetMode ?? 'mixed'}`, request.commit ?? ''], description: '重置分支指针' })
      break
    case 'cherry-pick':
      title = `Cherry-pick ${(request.commits ?? []).length || 1} 个提交到 ${request.targetBranch ?? ''}`
      risk = 'medium'
      commands.push({ args: ['cherry-pick', ...(request.commits ?? []).map((c) => short(c))], description: '复制提交' })
      break
    case 'merge':
      title = `合并 ${request.branch ?? ''} → ${request.targetBranch ?? ''}`
      risk = 'medium'
      commands.push({ args: ['merge', request.branch ?? ''], description: '合并分支' })
      break
    case 'rebase':
      title = `Rebase ${request.branch ?? ''} 到 ${request.targetBranch ?? ''}`
      risk = 'high'
      commands.push({ args: ['rebase', request.targetBranch ?? ''], description: '变基' })
      messages.push({ level: 'warning', message: 'Rebase 会重写提交 Hash，已推送的提交请谨慎。' })
      break
    case 'revert':
      title = `Revert 提交 ${short(request.commit)}`
      risk = 'medium'
      commands.push({ args: ['revert', '--no-edit', request.commit ?? ''], description: '反向提交' })
      break
    case 'squash':
      title = `压缩 ${(request.commits ?? []).length} 个提交`
      risk = 'high'
      commands.push({ args: ['reset', '--soft', 'HEAD~' + (request.commits ?? []).length], description: '压缩提交' })
      break
    case 'reorder':
      title = '调整提交顺序'
      risk = 'high'
      commands.push({ args: ['rebase', '-i', 'HEAD~n'], description: '重排提交' })
      break
    case 'amend':
      title = '修改最新提交'
      risk = 'high'
      commands.push({ args: ['commit', '--amend', '--no-edit'], description: '修改最新提交' })
      break
    case 'create-tag':
      title = `创建标签 ${request.name ?? ''}`
      commands.push({ args: ['tag', request.name ?? '', request.commit ?? ''], description: '创建标签' })
      break
    case 'delete-tag':
      title = `删除标签 ${request.name ?? ''}`
      risk = 'medium'
      commands.push({ args: ['tag', '-d', request.name ?? ''], description: '删除标签' })
      break
    default:
      break
  }

  return {
    id: `mock-${Date.now()}`,
    type: request.type,
    title,
    source: request.branch ?? request.commit ?? null,
    target: request.targetBranch ?? null,
    affectedCommits: request.commits ?? (request.commit ? [request.commit] : []),
    affectedBranches: [],
    commands,
    previewGraph: null,
    riskLevel: risk,
    conflictStatus: 'unknown',
    conflictDetails: [],
    isValid: true,
    validationMessages: messages,
    rewrittenCommits: [],
    snapshotRefs: [],
    undoable: false,
    involvesRemote: false,
    requiresCleanWorktree: risk !== 'low',
    previewDurationMs: 0
  }
}

export function mockOperationLog(): OperationRecord[] {
  return []
}

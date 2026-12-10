import type { Branch, Commit, Graph } from '@/types/git'

export function indexGraph(graph: Graph) {
  const commits = new Map<string, Commit>()
  graph.commits.forEach((c) => commits.set(c.hash, c))
  const branches = new Map<string, Branch>()
  graph.branches.forEach((b) => branches.set(b.name, b))
  return { commits, branches }
}

/** ancestor 是否为 descendant 的祖先（含自身） */
export function isAncestor(graph: Graph, ancestor: string, descendant: string): boolean {
  if (ancestor === descendant) return true
  const { commits } = indexGraph(graph)
  if (!commits.has(ancestor) || !commits.has(descendant)) return false
  const seen = new Set<string>()
  const stack = [descendant]
  while (stack.length > 0) {
    const current = stack.pop()
    if (!current || seen.has(current)) continue
    seen.add(current)
    const commit = commits.get(current)
    if (!commit) continue
    for (const parent of commit.parentHashes) {
      if (parent === ancestor) return true
      stack.push(parent)
    }
  }
  return false
}

export function mergeBase(graph: Graph, a: string, b: string): string | null {
  const { commits } = indexGraph(graph)
  const ancestorsOfA = new Set<string>()
  const stack = [a]
  while (stack.length > 0) {
    const current = stack.pop()
    if (!current || ancestorsOfA.has(current)) continue
    ancestorsOfA.add(current)
    const commit = commits.get(current)
    commit?.parentHashes.forEach((p) => stack.push(p))
  }
  const queue = [b]
  const seen = new Set<string>()
  while (queue.length > 0) {
    const current = queue.shift()
    if (!current || seen.has(current)) continue
    seen.add(current)
    if (ancestorsOfA.has(current)) return current
    const commit = commits.get(current)
    commit?.parentHashes.forEach((p) => queue.push(p))
  }
  return null
}

/** 判断一组提交在图上是否构成线性相邻序列（从旧到新） */
export function isLinearSequence(graph: Graph, orderedOldToNew: string[]): boolean {
  if (orderedOldToNew.length < 2) return true
  const { commits } = indexGraph(graph)
  for (let i = 1; i < orderedOldToNew.length; i += 1) {
    const child = commits.get(orderedOldToNew[i])
    if (!child) return false
    if (!child.parentHashes.includes(orderedOldToNew[i - 1])) return false
    if (child.isMerge) return false
  }
  return true
}

/** 包含该提交（或其后代）的本地分支，按分支尖端距离排序 */
export function branchesContaining(graph: Graph, hash: string): string[] {
  return graph.branches
    .filter((b) => !b.isRemote && isAncestor(graph, hash, b.commitHash))
    .map((b) => b.name)
}

/** 提交所在的"最近分支"：包含该提交且尖端离它最近的本地分支 */
export function owningBranch(graph: Graph, hash: string): string | null {
  const { commits } = indexGraph(graph)
  const candidates = graph.branches.filter(
    (b) => !b.isRemote && isAncestor(graph, hash, b.commitHash)
  )
  if (candidates.length === 0) return null
  const distance = (tip: string): number => {
    let steps = 0
    let cursor: string | undefined = tip
    const seen = new Set<string>()
    while (cursor && !seen.has(cursor)) {
      if (cursor === hash) return steps
      seen.add(cursor)
      const commit = commits.get(cursor)
      cursor = commit?.parentHashes[0]
      steps += 1
    }
    return Number.MAX_SAFE_INTEGER
  }
  return [...candidates].sort((a, b) => distance(a.commitHash) - distance(b.commitHash))[0].name
}

/** 从 tip 沿第一父链到 stopAt（不含）的所有提交 */
export function linearSegment(graph: Graph, tip: string, stopAt: string): string[] {
  const { commits } = indexGraph(graph)
  const result: string[] = []
  let cursor: string | undefined = tip
  while (cursor && cursor !== stopAt) {
    const commit = commits.get(cursor)
    if (!commit) break
    result.push(cursor)
    cursor = commit.parentHashes[0]
  }
  return result
}

export function shortHash(hash: string | null | undefined): string {
  if (!hash) return '—'
  return hash.slice(0, 7)
}

/** 判断某提交是否已被目标分支包含（用于提示"无需 cherry-pick"） */
export function alreadyContained(graph: Graph, hash: string, branchName: string): boolean {
  const branch = graph.branches.find((b) => b.name === branchName)
  if (!branch) return false
  return isAncestor(graph, hash, branch.commitHash)
}

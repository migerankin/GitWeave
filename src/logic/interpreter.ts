/**
 * Operation Interpreter：把用户的图形拖拽/连线行为解释为明确的 Git 操作意图。
 * 这里只做"意图识别 + 粗粒度合法性提示"，真正的合法性校验、预演与执行全部在 Rust 端。
 */
import type { Graph, OperationRequest } from '@/types/git'
import {
  alreadyContained,
  branchesContaining,
  isAncestor,
  isLinearSequence,
  linearSegment,
  mergeBase,
  owningBranch,
  shortHash
} from './topology'

export interface Intent {
  valid: boolean
  hint: string
  request: OperationRequest | null
  /** 其他可行解释，供预览面板切换 */
  alternatives: { label: string; request: OperationRequest }[]
}

function invalid(hint: string): Intent {
  return { valid: false, hint, request: null, alternatives: [] }
}

function branchOfTip(graph: Graph, hash: string): string | null {
  const branch = graph.branches.find((b) => !b.isRemote && b.commitHash === hash)
  return branch ? branch.name : null
}

/** A2/A3：把提交拖到分支标签上 —— 默认 Cherry-pick，可选移动分支指针 */
export function commitDropOnBranch(
  draggedHashes: string[],
  branchName: string,
  graph: Graph
): Intent {
  const branch = graph.branches.find((b) => b.name === branchName)
  if (!branch) return invalid('目标分支不存在')
  if (branch.isRemote) return invalid('远程跟踪分支不能直接修改，请先操作本地分支')

  const hashes = draggedHashes.filter(Boolean)
  if (hashes.length === 0) return invalid('没有可操作的提交')

  const commits = hashes
    .map((h) => graph.commits.find((c) => c.hash === h))
    .filter((c): c is NonNullable<typeof c> => !!c)
    .sort((a, b) => a.timestamp - b.timestamp)

  const pending = commits.filter((c) => !alreadyContained(graph, c.hash, branchName))
  if (pending.length === 0) {
    return invalid(`所选提交已全部包含在 ${branchName} 中`)
  }
  if (!isLinearSequence(graph, pending.map((c) => c.hash))) {
    return invalid('批量 Cherry-pick 要求提交在同一分支上连续相邻')
  }

  const request: OperationRequest = {
    type: 'cherry-pick',
    commits: pending.map((c) => c.hash),
    targetBranch: branchName
  }

  const alternatives: { label: string; request: OperationRequest }[] = []
  if (commits.length === 1) {
    alternatives.push({
      label: `改为移动分支 ${branchName} 到该提交`,
      request: { type: 'move-branch', branch: branchName, commit: commits[0].hash }
    })
  }

  const hint =
    pending.length > 1
      ? `Cherry-pick ${pending.length} 个提交到 ${branchName}`
      : `Cherry-pick ${shortHash(pending[0].hash)} 到 ${branchName}`

  return { valid: true, hint, request, alternatives }
}

/** B1：把分支标签拖到提交上 —— 移动分支指针（Fast-forward / Reset） */
export function branchDropOnCommit(branchName: string, commitHash: string, graph: Graph): Intent {
  const branch = graph.branches.find((b) => b.name === branchName)
  const commit = graph.commits.find((c) => c.hash === commitHash)
  if (!branch) return invalid('分支不存在')
  if (!commit) return invalid('目标提交不存在')
  if (branch.isRemote) return invalid('远程跟踪分支不能移动，请操作本地分支')
  if (branch.commitHash === commitHash) return invalid('分支已指向该提交')
  if (isAncestor(graph, branch.commitHash, commitHash)) {
    return {
      valid: true,
      hint: `Fast-forward ${branchName} → ${shortHash(commitHash)}`,
      request: { type: 'move-branch', branch: branchName, commit: commitHash },
      alternatives: []
    }
  }
  if (isAncestor(graph, commitHash, branch.commitHash)) {
    const resetHint = branch.isCurrent
      ? `Reset ${branchName}（当前分支）→ ${shortHash(commitHash)}`
      : `移动 ${branchName} → ${shortHash(commitHash)}（回退指针）`
    return {
      valid: true,
      hint: resetHint,
      request: { type: 'reset', branch: branchName, commit: commitHash, resetMode: 'mixed' },
      alternatives: []
    }
  }
  return invalid('提交与分支已分叉，指针不能跨越分叉，请使用 Merge 或 Rebase')
}

/** B5：把分支标签拖到另一个分支标签上 —— Merge */
export function branchDropOnBranch(sourceName: string, targetName: string, graph: Graph): Intent {
  const source = graph.branches.find((b) => b.name === sourceName)
  const target = graph.branches.find((b) => b.name === targetName)
  if (!source || !target) return invalid('分支不存在')
  if (sourceName === targetName) return invalid('不能合并到自身')
  if (source.isRemote || target.isRemote) return invalid('请对本地分支执行合并')
  if (isAncestor(graph, source.commitHash, target.commitHash)) {
    return invalid(`${targetName} 已包含 ${sourceName} 的全部提交`)
  }
  const ff = isAncestor(graph, target.commitHash, source.commitHash)
  return {
    valid: true,
    hint: ff
      ? `Fast-forward 合并 ${sourceName} → ${targetName}`
      : `合并 ${sourceName} → ${targetName}`,
    request: { type: 'merge', branch: sourceName, targetBranch: targetName },
    alternatives: ff
      ? [
          {
            label: '强制生成 Merge Commit（--no-ff）',
            request: { type: 'merge', branch: sourceName, targetBranch: targetName, noFf: true }
          }
        ]
      : []
  }
}

/** A5：把提交拖到另一个提交上 —— 相邻重排 / Rebase */
export function commitDropOnCommit(sourceHash: string, targetHash: string, graph: Graph): Intent {
  if (sourceHash === targetHash) return invalid('不能放到自己身上')
  const source = graph.commits.find((c) => c.hash === sourceHash)
  const target = graph.commits.find((c) => c.hash === targetHash)
  if (!source || !target) return invalid('提交不存在')
  if (source.isMerge || target.isMerge) return invalid('Merge 提交不能参与重排')
  if (target.parentHashes.includes(sourceHash) || source.parentHashes.includes(targetHash)) {
    return invalid('两个提交已经是父子关系，顺序无需调整')
  }

  const sourceBranch = owningBranch(graph, sourceHash)
  const targetBranch = owningBranch(graph, targetHash)

  if (sourceBranch && sourceBranch === targetBranch) {
    const tip = graph.branches.find((b) => b.name === sourceBranch)?.commitHash
    if (tip) {
      const segment = linearSegment(graph, tip, mergeBase(graph, sourceHash, targetHash) ?? '')
      if (segment.length >= 2 && segment.includes(sourceHash) && segment.includes(targetHash)) {
        const withoutSource = segment.filter((h) => h !== sourceHash)
        const targetIndex = withoutSource.indexOf(targetHash)
        const ordered = [...withoutSource]
        ordered.splice(targetIndex + 1, 0, sourceHash)
        if (isLinearSequence(graph, ordered)) {
          return {
            valid: true,
            hint: `调整提交顺序：${shortHash(sourceHash)} 移到 ${shortHash(targetHash)} 之后`,
            request: {
              type: 'reorder',
              branch: sourceBranch,
              commit: sourceHash,
              commits: ordered
            },
            alternatives: []
          }
        }
      }
    }
  }

  const ontoBranch = branchesContaining(graph, targetHash)[0] ?? targetBranch
  if (sourceBranch && ontoBranch && sourceBranch !== ontoBranch) {
    const boundary = mergeBase(graph, sourceHash, targetHash)
    return {
      valid: true,
      hint: `Rebase ${sourceBranch} 到 ${shortHash(targetHash)}`,
      request: {
        type: 'rebase',
        branch: sourceBranch,
        commit: targetHash,
        boundary: boundary ?? undefined
      },
      alternatives: []
    }
  }
  return invalid('无法从这两个提交的位置推断出安全的 Git 操作')
}

/** C1/C3：从提交拖出连线到另一个提交 —— Merge（自动识别源/目标分支） */
export function connectCommits(sourceHash: string, targetHash: string, graph: Graph): Intent {
  if (sourceHash === targetHash) return invalid('不能连接自身')
  const sourceTipBranch = branchOfTip(graph, sourceHash)
  const targetTipBranch = branchOfTip(graph, targetHash)
  const sourceBranch = sourceTipBranch ?? owningBranch(graph, sourceHash)
  const targetBranch = targetTipBranch ?? owningBranch(graph, targetHash)
  if (!sourceBranch || !targetBranch) return invalid('两个提交不在任何本地分支上，无法确定合并方向')
  if (sourceBranch === targetBranch) return invalid('同一分支内不能创建合并连线')
  const source = graph.branches.find((b) => b.name === sourceBranch)
  const target = graph.branches.find((b) => b.name === targetBranch)
  if (!source || !target) return invalid('分支不存在')
  if (isAncestor(graph, source.commitHash, target.commitHash)) {
    return invalid(`${targetBranch} 已包含 ${sourceBranch}`)
  }
  return {
    valid: true,
    hint: `合并 ${sourceBranch} → ${targetBranch}`,
    request: { type: 'merge', branch: sourceBranch, targetBranch },
    alternatives: []
  }
}

/** C2：拖动分叉连线到新的父提交 —— Rebase */
export function edgeReconnect(oldParent: string, child: string, newParent: string, graph: Graph): Intent {
  if (newParent === oldParent) return invalid('父提交未变化')
  if (newParent === child) return invalid('不能把提交连到自己')
  if (isAncestor(graph, child, newParent)) return invalid('不能连接到自己的后代，会产生环')
  const owning = branchesContaining(graph, child)[0] ?? owningBranch(graph, child)
  if (!owning) return invalid('该提交不属于任何本地分支，无法 Rebase')
  return {
    valid: true,
    hint: `Rebase：把 ${shortHash(child)} 及其之后的提交改接到 ${shortHash(newParent)}`,
    request: {
      type: 'rebase',
      branch: owning,
      commit: newParent,
      boundary: oldParent
    },
    alternatives: []
  }
}

/** B4：把分支标签拖到删除区 */
export function branchDropOnTrash(branchName: string, graph: Graph): Intent {
  const branch = graph.branches.find((b) => b.name === branchName)
  if (!branch) return invalid('分支不存在')
  if (branch.isRemote) return invalid('远程跟踪分支不能删除')
  if (branch.isCurrent) return invalid('当前检出的分支不能删除')
  return {
    valid: true,
    hint: `删除分支 ${branchName}`,
    request: { type: 'delete-branch', branch: branchName },
    alternatives: []
  }
}

/** A4：多选提交 —— Squash */
export function squashIntent(graph: Graph, hashes: string[]): Intent {
  const commits = hashes
    .map((h) => graph.commits.find((c) => c.hash === h))
    .filter((c): c is NonNullable<typeof c> => !!c)
    .sort((a, b) => a.timestamp - b.timestamp)
  if (commits.length < 2) return invalid('至少选择两个提交')
  if (!isLinearSequence(graph, commits.map((c) => c.hash))) {
    return invalid('只能压缩同一分支上连续的提交')
  }
  if (commits.some((c) => c.isMerge)) return invalid('Merge 提交不能压缩')
  const branch = owningBranch(graph, commits[0].hash)
  if (!branch) return invalid('无法确定所属分支')
  return {
    valid: true,
    hint: `压缩 ${commits.length} 个提交`,
    request: {
      type: 'squash',
      branch,
      commits: commits.map((c) => c.hash),
      message: commits.map((c) => c.message).join('\n\n')
    },
    alternatives: []
  }
}

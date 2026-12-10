import ELK from 'elkjs/lib/elk.bundled.js'
import type { Commit } from '@/types/git'

export const NODE_WIDTH = 268
export const NODE_HEIGHT = 76

const elk = new ELK()

export interface Point {
  x: number
  y: number
}

/**
 * 使用 ELK layered 算法对 DAG 自动布局。
 * 方向 RIGHT：提交时间从左（旧）到右（新）。
 */
export async function computeLayout(commits: Commit[]): Promise<Map<string, Point>> {
  const positions = new Map<string, Point>()
  if (commits.length === 0) return positions

  const known = new Set(commits.map((c) => c.hash))
  const children = commits.map((c) => ({
    id: c.hash,
    width: NODE_WIDTH,
    height: NODE_HEIGHT
  }))
  const edges: { id: string; sources: string[]; targets: string[] }[] = []
  commits.forEach((c) => {
    c.parentHashes.forEach((parent, idx) => {
      if (!known.has(parent)) return
      edges.push({ id: `${parent}->${c.hash}#${idx}`, sources: [parent], targets: [c.hash] })
    })
  })

  try {
    const result = await elk.layout({
      id: 'root',
      layoutOptions: {
        'elk.algorithm': 'layered',
        'elk.direction': 'RIGHT',
        'elk.layered.nodePlacement.strategy': 'NETWORK_SIMPLEX',
        'elk.layered.crossingMinimization.strategy': 'LAYER_SWEEP',
        'elk.layered.considerModelOrder.strategy': 'NODES_AND_EDGES',
        'elk.layered.compaction.connectedComponents': 'true',
        'elk.edgeRouting': 'NONE',
        'elk.spacing.nodeNode': '26',
        'elk.layered.spacing.nodeNodeBetweenLayers': '104',
        'elk.spacing.edgeNode': '18',
        'elk.spacing.edgeEdge': '14'
      },
      children,
      edges
    })
    ;(result.children ?? []).forEach((n) => {
      positions.set(n.id, { x: n.x ?? 0, y: n.y ?? 0 })
    })
  } catch {
    // 布局失败时退化为简单分层：按最大父链深度排列
    const depth = new Map<string, number>()
    const parentMap = new Map<string, string[]>()
    commits.forEach((c) => parentMap.set(c.hash, c.parentHashes))
    const compute = (hash: string, guard = 0): number => {
      if (depth.has(hash)) return depth.get(hash) ?? 0
      if (guard > 2000) return 0
      const parents = (parentMap.get(hash) ?? []).filter((p) => known.has(p))
      const d = parents.length === 0 ? 0 : Math.max(...parents.map((p) => compute(p, guard + 1))) + 1
      depth.set(hash, d)
      return d
    }
    const rows = new Map<number, number>()
    commits.forEach((c) => {
      const d = compute(c.hash)
      const row = rows.get(d) ?? 0
      rows.set(d, row + 1)
      positions.set(c.hash, { x: d * (NODE_WIDTH + 104), y: row * (NODE_HEIGHT + 26) })
    })
  }

  return positions
}

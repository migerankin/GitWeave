import type { Edge, Node } from '@vue-flow/core'
import type { Branch, Commit, Graph, Tag } from '@/types/git'
import { assignLaneColors } from './colors'
import { computeLayout } from './layout'

export interface CommitNodeData {
  commit: Commit
  color: string
  branches: Branch[]
  tags: Tag[]
  isHead: boolean
  dimmed: boolean
  selected: boolean
  laneColor: string
}

export interface WeaveEdgeData {
  color: string
  dimmed: boolean
  mergeSide: boolean
}

export type CommitFlowNode = Node<CommitNodeData>

export interface BuildOptions {
  matched: Set<string>
  selectedHashes: string[]
}

export async function buildFlow(
  graph: Graph,
  options: BuildOptions
): Promise<{ nodes: CommitFlowNode[]; edges: Edge[] }> {
  const positions = await computeLayout(graph.commits)
  const refTips: { name: string; hash: string; isRemote: boolean }[] = [
    ...graph.branches.map((b) => ({ name: b.name, hash: b.commitHash, isRemote: b.isRemote })),
    ...graph.tags.map((t) => ({ name: `tag:${t.name}`, hash: t.commitHash, isRemote: false }))
  ]
  const laneColors = assignLaneColors(graph.commits, refTips)
  const searching = options.matched.size > 0

  const nodes: CommitFlowNode[] = graph.commits.map((commit) => {
    const color = laneColors.get(commit.hash) ?? '#8a8f99'
    const pos = positions.get(commit.hash) ?? { x: 0, y: 0 }
    return {
      id: commit.hash,
      type: 'commit',
      position: { ...pos },
      data: {
        commit,
        color,
        laneColor: color,
        branches: graph.branches.filter((b) => b.commitHash === commit.hash),
        tags: graph.tags.filter((t) => t.commitHash === commit.hash),
        isHead: commit.isHead,
        dimmed: searching && !options.matched.has(commit.hash),
        selected: options.selectedHashes.includes(commit.hash)
      },
      draggable: true,
      selectable: true
    }
  })

  const edges: Edge[] = []
  graph.commits.forEach((commit) => {
    commit.parentHashes.forEach((parent, index) => {
      const color = laneColors.get(parent) ?? '#8a8f99'
      const dimmed =
        searching && !(options.matched.has(commit.hash) && (index === 0 || options.matched.has(parent)))
      edges.push({
        id: `${parent}->${commit.hash}:${index}`,
        source: parent,
        target: commit.hash,
        type: 'weave',
        data: { color, dimmed, mergeSide: index > 0 } satisfies WeaveEdgeData,
        updatable: true,
        selectable: true,
        zIndex: index > 0 ? 2 : 1
      } as Edge)
    })
  })

  return { nodes, edges }
}

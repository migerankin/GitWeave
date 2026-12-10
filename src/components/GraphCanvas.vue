<template>
  <div class="canvas">
    <VueFlow
      :nodes="nodes"
      :edges="edges"
      :node-types="nodeTypes"
      :edge-types="edgeTypes"
      :min-zoom="0.15"
      :max-zoom="2.2"
      :default-viewport="{ x: 40, y: 40, zoom: 0.9 }"
      :edges-updatable="true"
      :nodes-draggable="true"
      :zoom-on-double-click="false"
      :delete-key-code="null"
      :elevate-nodes-on-select="true"
      class="flow"
      @node-drag-stop="onNodeDragStop"
      @edge-update-end="onEdgeUpdateEnd"
      @connect="onConnect"
      @pane-click="onPaneClick"
      @edge-click="onEdgeClick"
      @node-click="onNodeClick"
      @viewport-change="onViewportChange"
    >
      <Background :gap="22" :size="1.4" :pattern-color="patternColor" />
      <MiniMap pannable zoomable :node-color="minimapColor" :height="120" :width="200" />
    </VueFlow>

    <div
      v-if="drag.state.kind === 'branch'"
      class="trash-zone"
      :class="{ active: drag.state.hoverType === 'trash' }"
      data-drop="trash"
    >
      <svg width="18" height="18" viewBox="0 0 16 16" fill="none">
        <path d="M2 4h12M6 4V2.5h4V4M4 4l.7 9.2h6.6L12 4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </svg>
      <span>拖到此处删除分支</span>
    </div>

    <div
      v-if="drag.state.active && drag.state.hoverType !== 'none'"
      class="drop-hint"
      :class="drag.state.hoverValid ? 'ok' : 'bad'"
    >
      {{ drag.state.hoverHint || '此处不支持该操作' }}
    </div>

    <div v-if="drag.state.active && drag.state.kind === 'branch'" class="drag-tip">
      拖动分支标签：放到提交上 → 移动指针；放到分支上 → 合并；放到删除区 → 删除
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, markRaw, nextTick, onMounted, ref, watch } from 'vue'
import {
  VueFlow,
  useVueFlow,
  type Connection,
  type Edge,
  type EdgeTypesObject,
  type NodeTypesObject
} from '@vue-flow/core'
import { Background } from '@vue-flow/background'
import { MiniMap } from '@vue-flow/minimap'
import { Message } from '@arco-design/web-vue'
import CommitNode from './nodes/CommitNode.vue'
import WeaveEdge from './edges/WeaveEdge.vue'
import { buildFlow, type CommitFlowNode, type WeaveEdgeData } from '@/graph/model'
import { NODE_HEIGHT, NODE_WIDTH, computeLayout, type Point } from '@/graph/layout'
import { canvasApi } from '@/graph/canvasApi'
import { useRepoStore } from '@/stores/repo'
import { useViewStore } from '@/stores/view'
import { useDragStore } from '@/stores/drag'
import { useOpsStore } from '@/stores/ops'
import { hitTestDrop } from '@/composables/useRefDrag'
import {
  commitDropOnBranch,
  commitDropOnCommit,
  connectCommits,
  edgeReconnect,
  type Intent
} from '@/logic/interpreter'

interface NodeDragStopPayload {
  event: MouseEvent | TouchEvent
  node: { id: string }
}

interface EdgeUpdatePayload {
  edge: Edge
  connection: Connection
}

interface NodeClickPayload {
  node: { id: string }
  event: MouseEvent | TouchEvent
}

interface EdgeClickPayload {
  edge: Edge
}

const repo = useRepoStore()
const view = useViewStore()
const drag = useDragStore()
const ops = useOpsStore()

const nodeTypes = { commit: markRaw(CommitNode) } as unknown as NodeTypesObject
const edgeTypes = { weave: markRaw(WeaveEdge) } as unknown as EdgeTypesObject

const nodes = ref<CommitFlowNode[]>([])
const edges = ref<Edge[]>([])
const layoutPositions = new Map<string, Point>()

const { fitView, zoomIn, zoomOut, setCenter } = useVueFlow()

const patternColor = computed(() => (view.theme === 'dark' ? '#32363d' : '#d9dde3'))

function minimapColor(node: { data?: unknown }): string {
  const data = node.data as { laneColor?: string } | undefined
  return data?.laneColor ?? '#8a8f99'
}

function pointerOf(event: MouseEvent | TouchEvent): { x: number; y: number } {
  if ('clientX' in event) return { x: event.clientX, y: event.clientY }
  const touch = event.touches[0] ?? event.changedTouches[0]
  return { x: touch?.clientX ?? 0, y: touch?.clientY ?? 0 }
}

async function rebuild() {
  const graph = repo.graph
  if (!graph) {
    nodes.value = []
    edges.value = []
    layoutPositions.clear()
    return
  }
  const built = await buildFlow(graph, {
    matched: view.matchesSearch,
    selectedHashes: view.selectedHashes
  })
  layoutPositions.clear()
  built.nodes.forEach((n) => layoutPositions.set(n.id, { ...n.position }))
  nodes.value = built.nodes
  edges.value = built.edges
  await nextTick()
  window.setTimeout(() => fitView({ padding: 0.18, duration: 260 }), 30)
}

function rebuildEdges() {
  const graph = repo.graph
  if (!graph) return
  const searching = view.matchesSearch.size > 0
  const next: Edge[] = []
  graph.commits.forEach((commit) => {
    commit.parentHashes.forEach((parent, index) => {
      const parentNode = nodes.value.find((n) => n.id === parent)
      next.push({
        id: `${parent}->${commit.hash}:${index}`,
        source: parent,
        target: commit.hash,
        type: 'weave',
        data: {
          color: parentNode?.data?.laneColor ?? '#8a8f99',
          dimmed:
            searching &&
            !(view.matchesSearch.has(commit.hash) && (index === 0 || view.matchesSearch.has(parent))),
          mergeSide: index > 0
        } satisfies WeaveEdgeData,
        updatable: true,
        selectable: true,
        zIndex: index > 0 ? 2 : 1
      } as Edge)
    })
  })
  edges.value = next
}

function syncDecorations() {
  const matched = view.matchesSearch
  const searching = matched.size > 0
  const selected = view.selectedHashes
  nodes.value.forEach((n) => {
    if (!n.data) return
    n.data.selected = selected.includes(n.id)
    n.data.dimmed = searching && !matched.has(n.id)
  })
  edges.value.forEach((e) => {
    const data = e.data as WeaveEdgeData | undefined
    if (!data) return
    data.dimmed = searching && !(matched.has(e.target) && matched.has(e.source))
  })
}

function onViewportChange(vp: { zoom: number }) {
  view.zoom = vp.zoom
}

function onNodeClick(e: NodeClickPayload) {
  const additive =
    e.event instanceof MouseEvent && (e.event.ctrlKey || e.event.metaKey || e.event.shiftKey)
  view.selectCommit(e.node.id, additive)
}

function onEdgeClick(e: EdgeClickPayload) {
  view.selectEdge(e.edge.id)
}

function onPaneClick() {
  view.clearSelection()
}

function onNodeDragStop(raw: unknown) {
  const e = raw as NodeDragStopPayload
  const graph = repo.graph
  const position = pointerOf(e.event)
  const draggedHash = e.node.id
  const hit = hitTestDrop(position.x, position.y, draggedHash)

  const original = layoutPositions.get(draggedHash)
  if (original) {
    const list = nodes.value as unknown as { id: string; position: Point }[]
    const node = list.find((n) => n.id === draggedHash)
    if (node) node.position = { ...original }
  }

  if (!graph || !hit) return
  const hashes =
    view.selectedHashes.length > 1 && view.selectedHashes.includes(draggedHash)
      ? view.selectedHashes
      : [draggedHash]

  let intent: Intent | null = null
  if (hit.type === 'branch') {
    intent = commitDropOnBranch(hashes, hit.id, graph)
  } else if (hit.type === 'commit' && hit.id !== draggedHash) {
    intent = commitDropOnCommit(draggedHash, hit.id, graph)
  } else if (hit.type === 'trash') {
    intent = { valid: false, hint: '提交不能拖入删除区', request: null, alternatives: [] }
  }

  if (!intent) return
  if (intent.valid && intent.request) {
    void ops.requestPlan(intent.request)
  } else {
    Message.warning(intent.hint)
  }
}

function onEdgeUpdateEnd(raw: unknown) {
  const e = raw as EdgeUpdatePayload
  const graph = repo.graph
  const edge = e.edge
  const connection = e.connection
  let newParent: string | null = null
  if (connection.source && connection.source !== edge.source) newParent = connection.source
  else if (connection.target && connection.target !== edge.target) newParent = connection.target

  rebuildEdges()
  if (!graph || !newParent) return

  const intent = edgeReconnect(edge.source, edge.target, newParent, graph)
  if (intent.valid && intent.request) {
    void ops.requestPlan(intent.request)
  } else {
    Message.warning(intent.hint)
  }
}

function onConnect(connection: Connection) {
  const graph = repo.graph
  if (!graph || !connection.source || !connection.target) return
  const intent = connectCommits(connection.source, connection.target, graph)
  if (intent.valid && intent.request) {
    void ops.requestPlan(intent.request)
  } else {
    Message.warning(intent.hint)
  }
}

async function autoLayout() {
  const graph = repo.graph
  if (!graph) return
  const positions = await computeLayout(graph.commits)
  layoutPositions.clear()
  positions.forEach((p, id) => layoutPositions.set(id, { ...p }))
  const list = nodes.value as unknown as { id: string; position: Point }[]
  list.forEach((n) => {
    const p = positions.get(n.id)
    if (p) n.position = { ...p }
  })
  await nextTick()
  fitView({ padding: 0.18, duration: 300 })
}

onMounted(() => {
  canvasApi.zoomIn = () => {
    void zoomIn({ duration: 150 })
  }
  canvasApi.zoomOut = () => {
    void zoomOut({ duration: 150 })
  }
  canvasApi.fitView = () => {
    void fitView({ padding: 0.18, duration: 260 })
  }
  canvasApi.autoLayout = async () => {
    await autoLayout()
  }
  canvasApi.resetPositions = async () => {
    await autoLayout()
  }
  canvasApi.focusNode = (hash: string) => {
    const node = nodes.value.find((n) => n.id === hash)
    if (!node) return
    void setCenter(node.position.x + NODE_WIDTH / 2, node.position.y + NODE_HEIGHT / 2, {
      zoom: Math.max(view.zoom, 0.8),
      duration: 320
    })
  }
  if (repo.graph) void rebuild()
})

watch(
  () => repo.graph,
  () => {
    void rebuild()
  }
)

watch(
  [() => view.selectedHashes, () => view.matchesSearch],
  () => {
    syncDecorations()
    const matched = view.matchesSearch
    if (matched.size > 0) {
      window.setTimeout(() => {
        void fitView({ nodes: [...matched], padding: 0.4, duration: 300, maxZoom: 1.1 })
      }, 40)
    }
  },
  { deep: true }
)

defineExpose({ focusCommit: (hash: string) => canvasApi.focusNode(hash) })
</script>

<style scoped>
.canvas {
  width: 100%;
  height: 100%;
  position: relative;
}

.flow {
  width: 100%;
  height: 100%;
}

.trash-zone {
  position: absolute;
  right: 228px;
  bottom: 18px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 14px;
  border-radius: 8px;
  border: 1px dashed var(--danger);
  background: color-mix(in srgb, var(--danger) 8%, var(--bg-panel));
  color: var(--danger);
  font-size: 12px;
  z-index: 20;
  pointer-events: auto;
  transition: transform 0.12s ease, box-shadow 0.12s ease;
}

.trash-zone.active {
  transform: scale(1.04);
  box-shadow: 0 0 0 3px rgba(217, 63, 76, 0.2);
}

.drop-hint {
  position: absolute;
  left: 50%;
  top: 14px;
  transform: translateX(-50%);
  padding: 6px 14px;
  border-radius: 999px;
  font-size: 12px;
  z-index: 21;
  pointer-events: none;
  border: 1px solid transparent;
  box-shadow: var(--shadow-md);
  max-width: 70%;
  text-align: center;
}

.drop-hint.ok {
  background: var(--ok);
  color: #fff;
}

.drop-hint.bad {
  background: var(--danger);
  color: #fff;
}

.drag-tip {
  position: absolute;
  left: 50%;
  bottom: 16px;
  transform: translateX(-50%);
  font-size: 11.5px;
  color: var(--text-3);
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: 999px;
  padding: 5px 12px;
  z-index: 20;
  pointer-events: none;
  box-shadow: var(--shadow-sm);
}

:deep(.vue-flow__node) {
  width: auto;
}
</style>

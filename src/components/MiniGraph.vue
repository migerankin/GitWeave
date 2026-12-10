<template>
  <div class="mini-graph" :class="{ empty: !graph }">
    <svg v-if="graph && boxes.length" :viewBox="`0 0 ${boxWidth} ${boxHeight}`" preserveAspectRatio="xMidYMid meet">
      <path
        v-for="edge in edgePaths"
        :key="edge.id"
        :d="edge.d"
        :style="{ stroke: edge.color, strokeWidth: 1.1, strokeDasharray: edge.dashed ? '3 2' : undefined, fill: 'none' }"
        opacity="0.85"
      />
      <g v-for="box in boxes" :key="box.id">
        <rect
          :x="box.x"
          :y="box.y"
          :width="box.w"
          :height="box.h"
          rx="2.6"
          :style="{ fill: box.fill, stroke: box.stroke, strokeWidth: box.emphasized ? 1.4 : 0.8 }"
        />
        <text
          :x="box.x + box.w / 2"
          :y="box.y + box.h / 2 + 2.4"
          :style="{ fontSize: '4.6px', fill: box.text }"
          text-anchor="middle"
        >
          {{ box.label }}
        </text>
      </g>
    </svg>
    <div v-else class="placeholder">无图形预览</div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Graph } from '@/types/git'
import { computeLayout, NODE_HEIGHT, NODE_WIDTH, type Point } from '@/graph/layout'
import { assignLaneColors } from '@/graph/colors'

const props = withDefaults(
  defineProps<{
    graph: Graph | null
    highlight?: string[]
    scale?: number
  }>(),
  { highlight: () => [], scale: 0.3 }
)

const positions = ref<Map<string, Point>>(new Map())
const laneColors = ref<Map<string, string>>(new Map())

const s = computed(() => props.scale)
const w = computed(() => NODE_WIDTH * s.value)
const h = computed(() => NODE_HEIGHT * s.value)

async function recompute() {
  const graph = props.graph
  if (!graph) {
    positions.value = new Map()
    laneColors.value = new Map()
    return
  }
  positions.value = await computeLayout(graph.commits)
  laneColors.value = assignLaneColors(
    graph.commits,
    graph.branches.map((b) => ({ name: b.name, hash: b.commitHash, isRemote: b.isRemote }))
  )
}

watch(() => props.graph, recompute, { immediate: true })

interface Box {
  id: string
  x: number
  y: number
  w: number
  h: number
  fill: string
  stroke: string
  text: string
  label: string
  emphasized: boolean
}

const boxes = computed<Box[]>(() => {
  const graph = props.graph
  if (!graph) return []
  const list: Box[] = []
  const hl = new Set(props.highlight)
  graph.commits.forEach((commit) => {
    const pos = positions.value.get(commit.hash)
    if (!pos) return
    const color = laneColors.value.get(commit.hash) ?? '#8a8f99'
    const emphasized = hl.has(commit.hash)
    list.push({
      id: commit.hash,
      x: pos.x * s.value,
      y: pos.y * s.value,
      w: w.value,
      h: h.value,
      fill: emphasized ? 'var(--accent-weak)' : 'var(--bg-panel)',
      stroke: emphasized ? 'var(--accent)' : color,
      text: emphasized ? 'var(--accent)' : 'var(--text-2)',
      label: commit.shortHash,
      emphasized
    })
  })
  return list
})

const boxWidth = computed(() => {
  const maxX = Math.max(0, ...boxes.value.map((b) => b.x + b.w))
  return Math.ceil(maxX + 8)
})

const boxHeight = computed(() => {
  const maxY = Math.max(0, ...boxes.value.map((b) => b.y + b.h))
  return Math.ceil(maxY + 8)
})

const edgePaths = computed(() => {
  const graph = props.graph
  if (!graph) return []
  const paths: { id: string; d: string; color: string; dashed: boolean }[] = []
  graph.commits.forEach((commit) => {
    const childBox = boxes.value.find((b) => b.id === commit.hash)
    if (!childBox) return
    commit.parentHashes.forEach((parent, index) => {
      const parentBox = boxes.value.find((b) => b.id === parent)
      if (!parentBox) return
      const x1 = parentBox.x + parentBox.w
      const y1 = parentBox.y + parentBox.h / 2
      const x2 = childBox.x
      const y2 = childBox.y + childBox.h / 2
      const dx = Math.max(6, (x2 - x1) / 2)
      paths.push({
        id: `${parent}->${commit.hash}:${index}`,
        d: `M${x1},${y1} C${x1 + dx},${y1} ${x2 - dx},${y2} ${x2},${y2}`,
        color: laneColors.value.get(parent) ?? '#8a8f99',
        dashed: index > 0
      })
    })
  })
  return paths
})
</script>

<style scoped>
.mini-graph {
  width: 100%;
  height: 210px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg-subtle);
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  padding: 6px;
}

.mini-graph svg {
  width: 100%;
  height: 100%;
}

.placeholder {
  font-size: 12px;
  color: var(--text-3);
}
</style>

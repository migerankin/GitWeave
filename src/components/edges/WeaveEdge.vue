<template>
  <g class="weave-edge" :class="{ dimmed: edgeData?.dimmed }">
    <defs>
      <marker
        :id="markerId"
        markerWidth="7"
        markerHeight="7"
        refX="6"
        refY="3.5"
        orient="auto"
        markerUnits="userSpaceOnUse"
      >
        <path d="M0,0 L7,3.5 L0,7 Z" :fill="color" opacity="0.85" />
      </marker>
    </defs>
    <path
      :d="path"
      fill="none"
      :stroke="color"
      :stroke-width="strokeWidth"
      :stroke-dasharray="edgeData?.mergeSide ? '5 4' : undefined"
      :marker-end="`url(#${markerId})`"
      class="weave-path"
    />
  </g>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { getBezierPath, type EdgeProps } from '@vue-flow/core'
import type { WeaveEdgeData } from '@/graph/model'

const props = defineProps<EdgeProps>()

const edgeData = computed<WeaveEdgeData | null>(() => (props.data as WeaveEdgeData | undefined) ?? null)
const color = computed(() => edgeData.value?.color ?? '#8a8f99')
const markerId = computed(() => `weave-arrow-${props.id.replace(/[^a-zA-Z0-9_-]/g, '_')}`)
const strokeWidth = computed(() => (props.selected ? 2.8 : edgeData.value?.mergeSide ? 1.6 : 2))

const path = computed(() => {
  const [d] = getBezierPath({
    sourceX: props.sourceX,
    sourceY: props.sourceY,
    targetX: props.targetX,
    targetY: props.targetY,
    sourcePosition: props.sourcePosition,
    targetPosition: props.targetPosition,
    curvature: 0.32
  })
  return d
})
</script>

<style scoped>
.weave-path {
  opacity: 0.92;
  transition: opacity 0.15s ease, stroke-width 0.12s ease;
}

.weave-edge.dimmed .weave-path {
  opacity: 0.16;
}

.weave-edge:hover .weave-path {
  opacity: 1;
  stroke-width: 3;
}

.weave-edge {
  cursor: pointer;
}
</style>

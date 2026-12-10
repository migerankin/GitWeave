<template>
  <div
    v-if="drag.state.active && drag.state.kind !== 'none'"
    class="ghost"
    :class="validityClass"
    :style="{ left: `${drag.state.x + 14}px`, top: `${drag.state.y + 12}px` }"
  >
    <span class="ghost-kind">{{ kindLabel }}</span>
    <span class="ghost-label">{{ drag.state.label }}</span>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { useDragStore } from '@/stores/drag'

const drag = useDragStore()

const kindLabel = computed(() => {
  switch (drag.state.kind) {
    case 'branch':
      return '分支'
    case 'tag':
      return '标签'
    case 'commit':
      return '提交'
    default:
      return ''
  }
})

const validityClass = computed(() => {
  if (drag.state.hoverType === 'none') return ''
  return drag.state.hoverValid ? 'ok' : 'bad'
})
</script>

<style scoped>
.ghost {
  position: fixed;
  z-index: 9999;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 9px;
  border-radius: 6px;
  background: var(--bg-elev);
  border: 1px solid var(--border-strong);
  box-shadow: var(--shadow-lg);
  font-size: 12px;
  pointer-events: none;
  white-space: nowrap;
}

.ghost.ok {
  border-color: var(--ok);
  box-shadow: 0 0 0 2px rgba(23, 166, 115, 0.2), var(--shadow-lg);
}

.ghost.bad {
  border-color: var(--danger);
  box-shadow: 0 0 0 2px rgba(217, 63, 76, 0.2), var(--shadow-lg);
}

.ghost-kind {
  font-size: 10px;
  padding: 0 4px;
  border-radius: 3px;
  background: var(--bg-subtle);
  color: var(--text-3);
}

.ghost-label {
  font-weight: 600;
}
</style>

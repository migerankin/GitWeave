<template>
  <div
    class="commit-node"
    :class="{
      'is-merge': data.commit.isMerge,
      'is-head': data.isHead,
      'is-selected': selected || data.selected,
      'is-dimmed': data.dimmed,
      'drop-ok': dropState === 'ok',
      'drop-bad': dropState === 'bad'
    }"
    :data-drop="'commit'"
    :data-drop-id="data.commit.hash"
    @click.stop="onClick($event)"
    @dblclick.stop="onDblClick"
  >
    <div class="accent" :style="{ background: data.laneColor }" />
    <Handle type="target" :position="Position.Left" class="handle-left" />
    <div class="body">
      <div class="line1">
        <span class="hash mono">{{ data.commit.shortHash }}</span>
        <span class="msg" :title="data.commit.message">{{ data.commit.message }}</span>
        <span v-if="data.commit.isMerge" class="merge-mark" title="Merge Commit">M</span>
      </div>
      <div class="line2">
        <span class="author">{{ data.commit.author }}</span>
        <span class="dot">·</span>
        <span class="time">{{ relativeTime(data.commit.timestamp) }}</span>
        <span class="actions nodrag">
          <button class="mini" title="在此提交上创建分支" @click.stop="view.openCreateBranch(data.commit.hash)">+</button>
          <button class="mini" title="在此提交上创建标签" @click.stop="view.openCreateTag(data.commit.hash)">
            <svg width="10" height="10" viewBox="0 0 16 16" fill="none">
              <path
                d="M8.6 1.4 14 6.8a1.4 1.4 0 0 1 0 2L9 13.8a1.4 1.4 0 0 1-2 0L1.6 8.4V2.4a1 1 0 0 1 1-1h6z"
                stroke="currentColor"
                stroke-width="1.4"
              />
              <circle cx="5" cy="5" r="1.1" fill="currentColor" />
            </svg>
          </button>
        </span>
      </div>
      <div v-if="visibleChips" class="line3 nodrag">
        <span v-if="data.isHead" class="chip head" :title="headTitle">HEAD</span>
        <span
          v-for="branch in visibleBranches"
          :key="branch.name"
          class="chip branch"
          :class="{ current: branch.isCurrent, remote: branch.isRemote }"
          :style="branchStyle(branch.name)"
          :data-drop="'branch'"
          :data-drop-id="branch.name"
          :title="`拖动 ${branch.name} 到提交/分支：移动指针或合并；双击切换分支`"
          @pointerdown="startBranchDrag(branch.name, $event)"
          @dblclick.stop="view.selectBranch(branch.name)"
          @click.stop="view.selectBranch(branch.name)"
        >
          <svg v-if="branch.isRemote" width="9" height="9" viewBox="0 0 16 16" fill="none">
            <path d="M2 8a6 6 0 0 1 12 0 6 6 0 0 1-12 0zM2 8h12M8 2c2 2 2 10 0 12M8 2C6 4 6 12 8 14" stroke="currentColor" stroke-width="1.2" />
          </svg>
          {{ branch.name }}
        </span>
        <span v-for="tag in visibleTags" :key="tag.name" class="chip tag" :title="`标签 ${tag.name}`">
          <svg width="9" height="9" viewBox="0 0 16 16" fill="none">
            <path d="M8.6 1.4 14 6.8a1.4 1.4 0 0 1 0 2L9 13.8a1.4 1.4 0 0 1-2 0L1.6 8.4V2.4a1 1 0 0 1 1-1h6z" stroke="currentColor" stroke-width="1.3" />
          </svg>
          {{ tag.name }}
        </span>
        <span v-if="overflow > 0" class="chip more">+{{ overflow }}</span>
      </div>
    </div>
    <Handle type="source" :position="Position.Right" class="handle-right" />
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { Handle, Position } from '@vue-flow/core'
import type { CommitNodeData } from '@/graph/model'
import { relativeTime } from '@/utils/format'
import { colorForName } from '@/graph/colors'
import { useViewStore } from '@/stores/view'
import { useDragStore } from '@/stores/drag'
import { useRefDrag } from '@/composables/useRefDrag'

const props = defineProps<{
  data: CommitNodeData
  selected?: boolean
}>()

const view = useViewStore()
const drag = useDragStore()
const { startRefDrag } = useRefDrag()

const visibleBranches = computed(() => props.data.branches.slice(0, 3))
const visibleTags = computed(() => props.data.tags.slice(0, 2))
const overflow = computed(
  () => props.data.branches.length - visibleBranches.value.length + Math.max(0, props.data.tags.length - visibleTags.value.length)
)
const visibleChips = computed(
  () => props.data.isHead || props.data.branches.length > 0 || props.data.tags.length > 0
)

const headTitle = computed(() => {
  const head = props.data.isHead
  return head ? '当前 HEAD 指向该提交' : ''
})

const dropState = computed(() => {
  if (!drag.state.active) return ''
  if (drag.state.hoverType !== 'commit' || drag.state.hoverId !== props.data.commit.hash) return ''
  return drag.state.hoverValid ? 'ok' : 'bad'
})

function branchStyle(name: string) {
  const color = colorForName(name)
  return {
    color,
    borderColor: `${color}55`,
    background: `${color}14`
  }
}

function onClick(event: MouseEvent) {
  const additive = event.ctrlKey || event.metaKey || event.shiftKey
  view.selectCommit(props.data.commit.hash, additive)
}

function onDblClick() {
  view.selectCommit(props.data.commit.hash)
}

function startBranchDrag(name: string, event: PointerEvent) {
  startRefDrag('branch', name, event)
}
</script>

<style scoped>
.commit-node {
  width: 100%;
  height: 100%;
  display: flex;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--bg-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
  position: relative;
  transition: border-color 0.12s ease, box-shadow 0.12s ease, opacity 0.15s ease;
  cursor: pointer;
}

.commit-node:hover {
  border-color: var(--border-strong);
  box-shadow: var(--shadow-md);
}

.commit-node.is-selected {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-weak), var(--shadow-md);
}

.commit-node.is-head {
  border-color: var(--ok);
}

.commit-node.is-dimmed {
  opacity: 0.28;
}

.commit-node.drop-ok {
  border-color: var(--ok);
  box-shadow: 0 0 0 3px rgba(23, 166, 115, 0.22);
}

.commit-node.drop-bad {
  border-color: var(--danger);
  box-shadow: 0 0 0 3px rgba(217, 63, 76, 0.18);
}

.accent {
  width: 4px;
  flex: 0 0 4px;
  opacity: 0.9;
}

.body {
  flex: 1;
  min-width: 0;
  padding: 7px 10px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.line1 {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.hash {
  font-size: 11px;
  color: var(--text-3);
  flex: 0 0 auto;
}

.msg {
  font-size: 12.5px;
  font-weight: 500;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex: 1;
  min-width: 0;
}

.merge-mark {
  flex: 0 0 auto;
  font-size: 9px;
  font-weight: 700;
  color: var(--accent);
  border: 1px solid var(--accent);
  border-radius: 4px;
  padding: 0 3px;
  line-height: 13px;
}

.line2 {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: var(--text-3);
}

.author {
  max-width: 88px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dot {
  opacity: 0.6;
}

.time {
  flex: 1;
}

.actions {
  display: none;
  gap: 3px;
  align-items: center;
}

.commit-node:hover .actions {
  display: flex;
}

.mini {
  width: 17px;
  height: 17px;
  border-radius: 4px;
  border: 1px solid var(--border);
  background: var(--bg-subtle);
  color: var(--text-2);
  font-size: 11px;
  line-height: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  padding: 0;
}

.mini:hover {
  background: var(--accent-weak);
  color: var(--accent);
  border-color: var(--accent);
}

.line3 {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  height: 18px;
}

.chip.head {
  background: var(--ok);
  color: #fff;
  font-weight: 600;
  letter-spacing: 0.3px;
}

.chip.branch {
  cursor: grab;
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
  display: inline-flex;
}

.chip.branch.current {
  font-weight: 600;
}

.chip.tag {
  background: rgba(217, 131, 36, 0.12);
  border-color: rgba(217, 131, 36, 0.4);
  color: #c67a12;
}

.chip.more {
  background: var(--bg-subtle);
  color: var(--text-3);
  border-color: var(--border);
}

.handle-left,
.handle-right {
  top: 50%;
}
</style>

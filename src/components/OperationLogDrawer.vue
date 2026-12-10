<template>
  <a-drawer
    :visible="view.showOperationLog"
    :width="420"
    title="操作记录"
    unmount-on-close
    @cancel="view.showOperationLog = false"
  >
    <div class="log-head">
      <span class="op-desc">
        仅记录由 GitWeave 执行的操作。撤销基于操作前的引用快照，只有当相关引用仍保持操作后的状态时才允许恢复。
      </span>
    </div>

    <div v-if="ops.log.length === 0" class="empty">暂无操作记录</div>

    <div v-else class="log-list">
      <div v-for="record in ops.log" :key="record.id" class="log-item" :class="{ restored: record.restored }">
        <div class="log-top">
          <span class="log-type">{{ typeLabel(record.type) }}</span>
          <span class="log-time">{{ absoluteTime(record.timestamp / 1000) }}</span>
        </div>
        <div class="log-title">{{ record.title }}</div>
        <div class="log-meta">
          <span>引用快照 {{ record.snapshotRefs.length }} 条</span>
          <span v-if="record.restored" class="restored-tag">已恢复</span>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="drawer-footer">
        <button class="op-btn small" :disabled="!ops.lastUndoable || ops.executing" @click="undo">
          撤销最近一次操作
        </button>
      </div>
    </template>
  </a-drawer>
</template>

<script setup lang="ts">
import { Message } from '@arco-design/web-vue'
import { useViewStore } from '@/stores/view'
import { useOpsStore } from '@/stores/ops'
import { absoluteTime } from '@/utils/format'
import type { OperationType } from '@/types/git'

const view = useViewStore()
const ops = useOpsStore()

const LABELS: Record<OperationType, string> = {
  checkout: '切换分支',
  'create-branch': '创建分支',
  'delete-branch': '删除分支',
  'rename-branch': '重命名分支',
  'move-branch': '移动指针',
  reset: 'Reset',
  'cherry-pick': 'Cherry-pick',
  merge: 'Merge',
  rebase: 'Rebase',
  revert: 'Revert',
  squash: 'Squash',
  reorder: 'Reorder',
  amend: 'Amend',
  'create-tag': '创建标签',
  'delete-tag': '删除标签'
}

function typeLabel(type: OperationType): string {
  return LABELS[type] ?? type
}

async function undo() {
  const result = await ops.undo()
  if (!result) return
  if (result.success) Message.success('已按引用快照恢复')
  else Message.error(result.error ?? '撤销失败')
}
</script>

<style scoped>
.log-head {
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border);
  margin-bottom: 12px;
}

.empty {
  text-align: center;
  color: var(--text-3);
  font-size: 12px;
  padding: 30px 0;
}

.log-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.log-item {
  border: 1px solid var(--border);
  border-radius: 7px;
  padding: 9px 11px;
  background: var(--bg-panel);
}

.log-item.restored {
  opacity: 0.6;
}

.log-top {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
  margin-bottom: 4px;
}

.log-type {
  font-size: 10.5px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--accent-weak);
  color: var(--accent);
  font-weight: 600;
}

.log-time {
  font-size: 10.5px;
  color: var(--text-3);
}

.log-title {
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1.5;
}

.log-meta {
  display: flex;
  gap: 8px;
  font-size: 10.5px;
  color: var(--text-3);
  margin-top: 4px;
}

.restored-tag {
  color: var(--warn);
}

.drawer-footer {
  display: flex;
  justify-content: flex-end;
}
</style>

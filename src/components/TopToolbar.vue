<template>
  <header class="topbar">
    <div class="brand">
      <div class="logo">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none">
          <circle cx="6" cy="5" r="2.4" stroke="currentColor" stroke-width="1.6" />
          <circle cx="18" cy="5" r="2.4" stroke="currentColor" stroke-width="1.6" />
          <circle cx="12" cy="19" r="2.4" stroke="currentColor" stroke-width="1.6" />
          <path d="M6 7.4v3.2c0 2 1.6 3.4 3.6 3.4H12M18 7.4v3.2c0 2-1.6 3.4-3.6 3.4H12M12 14v2.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
        </svg>
      </div>
      <span class="name">GitWeave</span>
    </div>

    <div class="divider" />

    <button class="tb-btn repo-path" :title="repo.repo?.path ?? '未打开仓库'" @click="openRepo">
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
        <path d="M1.6 4.4c0-.8.6-1.4 1.4-1.4h3l1.2 1.5h6.2c.8 0 1.4.6 1.4 1.4v5.2c0 .8-.6 1.4-1.4 1.4H3c-.8 0-1.4-.6-1.4-1.4V4.4z" stroke="currentColor" stroke-width="1.3" />
      </svg>
      <span class="ellipsis">{{ repo.repo?.name ?? '打开仓库' }}</span>
    </button>

    <button class="tb-btn icon" title="打开仓库 (Ctrl+O)" @click="openRepo">
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
        <path d="M8 2.6v10.2M3 7.6l5-5 5 5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </button>

    <button class="tb-btn icon" title="刷新仓库 (F5)" :disabled="!repo.repo || repo.loading" @click="refresh">
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none" :class="{ spin: repo.loading }">
        <path d="M13.2 8A5.2 5.2 0 1 1 11.6 4.1M13.2 2.4v3.4h-3.4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </button>

    <div v-if="repo.graph" class="divider" />

    <div v-if="repo.graph" class="head-state">
      <span class="chip branch" :class="{ detached: repo.isDetached }">
        <svg v-if="repo.isDetached" width="10" height="10" viewBox="0 0 16 16" fill="none">
          <path d="M8 1.8 14.2 14H1.8L8 1.8z" stroke="currentColor" stroke-width="1.4" />
          <path d="M8 6.4v3.2M8 11.4v.6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
        </svg>
        <svg v-else width="10" height="10" viewBox="0 0 16 16" fill="none">
          <path d="M4.4 5.6a3.6 3.6 0 1 1 0 4.8M4.4 2.6v10.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          <circle cx="11.6" cy="8" r="2.2" stroke="currentColor" stroke-width="1.4" />
        </svg>
        {{ headLabel }}
      </span>
      <span v-if="repo.status" class="status-dots">
        <span v-if="repo.status.isDirty" class="dot dirty" title="工作区或暂存区有未提交修改" />
        <span v-if="repo.status.inProgress" class="badge wip">{{ inProgressLabel }}</span>
        <span v-if="repo.status.ahead > 0" class="badge ahead">↑{{ repo.status.ahead }}</span>
        <span v-if="repo.status.behind > 0" class="badge behind">↓{{ repo.status.behind }}</span>
      </span>
    </div>

    <div class="spacer" />

    <div v-if="repo.graph" class="search">
      <a-input
        v-model="searchQuery"
        size="small"
        placeholder="搜索提交 / 作者 / Hash"
        allow-clear
        class="search-input"
      >
        <template #prefix>
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
            <circle cx="7" cy="7" r="4.4" stroke="currentColor" stroke-width="1.4" />
            <path d="M10.4 10.4 14 14" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
        </template>
      </a-input>
      <span v-if="searchQuery.trim()" class="match-count">{{ matchCount }} 条</span>
    </div>

    <div v-if="repo.graph" class="divider" />

    <button class="tb-btn" title="自动布局（ELK）" @click="autoLayout">
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
        <rect x="1.6" y="2" width="4.2" height="4.2" rx="1" stroke="currentColor" stroke-width="1.3" />
        <rect x="10.2" y="9.8" width="4.2" height="4.2" rx="1" stroke="currentColor" stroke-width="1.3" />
        <path d="M5.8 4.1h3.2a1.2 1.2 0 0 1 1.2 1.2v4.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </svg>
      <span>布局</span>
    </button>

    <div class="zoom">
      <button class="tb-btn icon" title="缩小" @click="canvasApi.zoomOut()">−</button>
      <span class="zoom-value mono">{{ Math.round(view.zoom * 100) }}%</span>
      <button class="tb-btn icon" title="放大" @click="canvasApi.zoomIn()">+</button>
      <button class="tb-btn icon" title="适应窗口" @click="canvasApi.fitView()">
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
          <path d="M2 6V2.6h3.4M14 6V2.6h-3.4M2 10v3.4h3.4M14 10v3.4h-3.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
        </svg>
      </button>
    </div>

    <div class="divider" />

    <button
      class="tb-btn"
      :disabled="!ops.lastUndoable || ops.executing || repo.isBrowserPreview"
      :title="ops.lastUndoable ? '撤销最近一次由 GitWeave 执行的操作（依据引用快照）' : '没有可安全撤销的操作'"
      @click="undo"
    >
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
        <path d="M3 7.2h6.4a3.2 3.2 0 1 1 0 6.4H6.4M3 7.2 6 4.2M3 7.2l3 3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
      <span>撤销</span>
    </button>

    <button class="tb-btn" title="操作记录" @click="view.showOperationLog = true">
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
        <path d="M2.4 8a5.6 5.6 0 1 0 5.6-5.6c-1.6 0-3 .7-4 1.8M2.4 2.6v3.2h3.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
      <span>记录</span>
    </button>

    <button class="tb-btn icon" :title="view.theme === 'light' ? '切换深色主题' : '切换浅色主题'" @click="view.toggleTheme()">
      <svg v-if="view.theme === 'light'" width="14" height="14" viewBox="0 0 16 16" fill="none">
        <path d="M13.4 9.6A5.6 5.6 0 0 1 6.4 2.6a5.6 5.6 0 1 0 7 7z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />
      </svg>
      <svg v-else width="14" height="14" viewBox="0 0 16 16" fill="none">
        <circle cx="8" cy="8" r="3.2" stroke="currentColor" stroke-width="1.4" />
        <path d="M8 1.4v1.6M8 13v1.6M1.4 8H3M13 8h1.6M3.3 3.3l1.1 1.1M11.6 11.6l1.1 1.1M12.7 3.3l-1.1 1.1M4.4 11.6l-1.1 1.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </svg>
    </button>
  </header>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { Message } from '@arco-design/web-vue'
import { pickRepository } from '@/api/bridge'
import { useRepoStore } from '@/stores/repo'
import { useViewStore } from '@/stores/view'
import { useOpsStore } from '@/stores/ops'
import { canvasApi } from '@/graph/canvasApi'

const repo = useRepoStore()
const view = useViewStore()
const ops = useOpsStore()

const searchQuery = computed({
  get: () => view.searchQuery,
  set: (v: string) => {
    view.searchQuery = v
  }
})

const matchCount = computed(() => view.matchesSearch.size)

const headLabel = computed(() => {
  if (!repo.head) return '—'
  if (repo.head.mode === 'detached') return `Detached @ ${repo.head.hash?.slice(0, 7) ?? ''}`
  if (repo.head.mode === 'unborn') return '尚无提交'
  return repo.currentBranch ?? '—'
})

const inProgressLabel = computed(() => {
  switch (repo.status?.inProgress) {
    case 'merge':
      return 'Merge 进行中'
    case 'rebase':
      return 'Rebase 进行中'
    case 'cherry-pick':
      return 'Cherry-pick 进行中'
    case 'revert':
      return 'Revert 进行中'
    case 'bisect':
      return 'Bisect 进行中'
    default:
      return ''
  }
})

async function openRepo() {
  const path = await pickRepository()
  if (!path) return
  const ok = await repo.openRepo(path)
  if (ok) {
    view.clearSelection()
    view.searchQuery = ''
    await ops.loadLog()
    Message.success(`已打开仓库 ${repo.repo?.name ?? ''}`)
  } else {
    Message.error(repo.error ?? '打开仓库失败')
  }
}

async function refresh() {
  const ok = await repo.refresh()
  if (ok) Message.success('仓库状态已刷新')
  else Message.error(repo.error ?? '刷新失败')
}

async function undo() {
  const result = await ops.undo()
  if (!result) return
  if (result.success) Message.success('已按引用快照恢复')
  else Message.error(result.error ?? '撤销失败')
}

function autoLayout() {
  void canvasApi.autoLayout()
}
</script>

<style scoped>
.topbar {
  height: 52px;
  flex: 0 0 52px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  background: var(--bg-panel);
  border-bottom: 1px solid var(--border);
  z-index: 30;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
}

.logo {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  background: var(--accent-weak);
  color: var(--accent);
  display: flex;
  align-items: center;
  justify-content: center;
}

.name {
  font-size: 13.5px;
  font-weight: 650;
  letter-spacing: 0.2px;
}

.divider {
  width: 1px;
  height: 20px;
  background: var(--border);
  flex: 0 0 1px;
  margin: 0 2px;
}

.spacer {
  flex: 1;
}

.tb-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 9px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-2);
  font-size: 12.5px;
  cursor: pointer;
  transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
  white-space: nowrap;
}

.tb-btn:hover:not(:disabled) {
  background: var(--bg-hover);
  color: var(--text);
}

.tb-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.tb-btn.icon {
  width: 30px;
  padding: 0;
  justify-content: center;
}

.repo-path {
  max-width: 210px;
  border-color: var(--border);
  background: var(--bg-subtle);
}

.ellipsis {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.head-state {
  display: flex;
  align-items: center;
  gap: 8px;
}

.chip.branch {
  background: var(--accent-weak);
  color: var(--accent);
  border-color: color-mix(in srgb, var(--accent) 30%, transparent);
  padding: 0 8px;
  height: 22px;
  font-size: 12px;
  font-weight: 600;
}

.chip.branch.detached {
  background: color-mix(in srgb, var(--warn) 14%, transparent);
  color: var(--warn);
  border-color: color-mix(in srgb, var(--warn) 40%, transparent);
}

.status-dots {
  display: flex;
  align-items: center;
  gap: 5px;
}

.dot.dirty {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--warn);
}

.badge {
  font-size: 10.5px;
  padding: 1px 5px;
  border-radius: 4px;
  line-height: 1.4;
}

.badge.ahead {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 12%, transparent);
}

.badge.behind {
  color: var(--text-2);
  background: var(--bg-subtle);
}

.badge.wip {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.search {
  display: flex;
  align-items: center;
  gap: 6px;
}

.search-input {
  width: 210px;
}

.match-count {
  font-size: 11px;
  color: var(--text-3);
  white-space: nowrap;
}

.zoom {
  display: flex;
  align-items: center;
  gap: 2px;
}

.zoom-value {
  font-size: 11.5px;
  color: var(--text-3);
  min-width: 38px;
  text-align: center;
}

.spin {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>

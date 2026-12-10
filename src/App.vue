<template>
  <div class="app-shell">
    <TopToolbar />

    <div class="workspace">
      <div class="canvas-wrap">
        <GraphCanvas v-if="repo.graph" />
        <div v-else class="empty-state">
          <div class="empty-card">
            <div class="empty-logo">
              <svg width="34" height="34" viewBox="0 0 24 24" fill="none">
                <circle cx="6" cy="5" r="2.4" stroke="currentColor" stroke-width="1.5" />
                <circle cx="18" cy="5" r="2.4" stroke="currentColor" stroke-width="1.5" />
                <circle cx="12" cy="19" r="2.4" stroke="currentColor" stroke-width="1.5" />
                <path
                  d="M6 7.4v3.2c0 2 1.6 3.4 3.6 3.4H12M18 7.4v3.2c0 2-1.6 3.4-3.6 3.4H12M12 14v2.6"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                />
              </svg>
            </div>
            <h1>把 Git 历史变成可编辑的图形</h1>
            <p class="empty-desc">
              打开一个本地 Git 仓库，提交历史会渲染为有向无环图。拖动提交、拖动分支标签、重连连线，
              每一次图形操作都会先被解释为明确的 Git 语义、校验、真实预演，确认后才执行。
            </p>
            <div class="empty-actions">
              <button class="op-btn primary empty-btn" :disabled="repo.loading" @click="openRepo">
                {{ repo.loading ? '读取中…' : '打开 Git 仓库' }}
              </button>
              <button v-if="repo.isBrowserPreview" class="op-btn empty-btn" @click="loadDemo">
                加载演示数据
              </button>
            </div>
            <div v-if="repo.isBrowserPreview" class="preview-note">
              当前运行在浏览器预览模式：可完整查看界面与交互意图，但不会执行真实 Git 操作。
            </div>
            <div v-if="repo.error" class="error-note">{{ repo.error }}</div>
            <ul class="feature-list">
              <li><span class="num">1</span>拖动提交到分支标签 = Cherry-pick</li>
              <li><span class="num">2</span>拖动分支配线 = Merge / Rebase</li>
              <li><span class="num">3</span>所有历史重写操作必须经过预览确认</li>
            </ul>
          </div>
        </div>
      </div>
      <RightPanel />
    </div>

    <RefDragGhost />
    <OperationPreviewModal />
    <OperationLogDrawer />

    <a-modal
      :visible="view.branchDialog.open"
      :title="view.branchDialog.mode === 'create' ? '创建分支' : '重命名分支'"
      :width="420"
      :footer="false"
      unmount-on-close
      @cancel="view.branchDialog.open = false"
    >
      <div class="dialog-body">
        <div class="dialog-hint">
          {{
            view.branchDialog.mode === 'create'
              ? `将在提交 ${shortHash(view.branchDialog.hash)} 上创建分支标签`
              : `将 ${view.branchDialog.currentName} 重命名为新名称`
          }}
        </div>
        <a-input v-model="view.branchDialog.name" placeholder="分支名称，例如 feature/login" allow-clear @press-enter="submitBranch" />
        <div class="dialog-footer">
          <button class="op-btn small" @click="view.branchDialog.open = false">取消</button>
          <button class="op-btn small primary" :disabled="!view.branchDialog.name.trim()" @click="submitBranch">
            生成预览
          </button>
        </div>
      </div>
    </a-modal>

    <a-modal
      :visible="view.tagDialog.open"
      title="创建标签"
      :width="440"
      :footer="false"
      unmount-on-close
      @cancel="view.tagDialog.open = false"
    >
      <div class="dialog-body">
        <div class="dialog-hint">标签将指向提交 {{ shortHash(view.tagDialog.hash) }}。填写信息会创建附注标签（annotated）。</div>
        <a-input v-model="view.tagDialog.name" placeholder="标签名，例如 v1.0.0" allow-clear @press-enter="submitTag" />
        <a-textarea
          v-model="view.tagDialog.message"
          :auto-size="{ minRows: 2, maxRows: 4 }"
          placeholder="附注信息（可选）"
        />
        <div class="dialog-footer">
          <button class="op-btn small" @click="view.tagDialog.open = false">取消</button>
          <button class="op-btn small primary" :disabled="!view.tagDialog.name.trim()" @click="submitTag">
            生成预览
          </button>
        </div>
      </div>
    </a-modal>
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch } from 'vue'
import { Message } from '@arco-design/web-vue'
import TopToolbar from './components/TopToolbar.vue'
import GraphCanvas from './components/GraphCanvas.vue'
import RightPanel from './components/RightPanel.vue'
import RefDragGhost from './components/RefDragGhost.vue'
import OperationPreviewModal from './components/OperationPreviewModal.vue'
import OperationLogDrawer from './components/OperationLogDrawer.vue'
import { pickRepository } from './api/bridge'
import { MOCK_REPO_PATH } from './api/mock'
import { useRepoStore } from './stores/repo'
import { useViewStore } from './stores/view'
import { useOpsStore } from './stores/ops'
import { shortHash } from './utils/format'

const repo = useRepoStore()
const view = useViewStore()
const ops = useOpsStore()

const THEME_KEY = 'gitweave-theme'

function applyTheme() {
  document.documentElement.dataset.theme = view.theme
  if (view.theme === 'dark') document.body.setAttribute('arco-theme', 'dark')
  else document.body.removeAttribute('arco-theme')
}

watch(
  () => view.theme,
  () => {
    applyTheme()
    window.localStorage.setItem(THEME_KEY, view.theme)
  }
)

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

async function loadDemo() {
  await repo.openRepo(MOCK_REPO_PATH)
  view.clearSelection()
  await ops.loadLog()
}

function submitBranch() {
  const dialog = view.branchDialog
  const name = dialog.name.trim()
  if (!name) return
  dialog.open = false
  if (dialog.mode === 'create') {
    void ops.requestPlan({ type: 'create-branch', name, commit: dialog.hash ?? undefined })
  } else {
    void ops.requestPlan({ type: 'rename-branch', branch: dialog.currentName, name })
  }
}

function submitTag() {
  const dialog = view.tagDialog
  const name = dialog.name.trim()
  if (!name) return
  dialog.open = false
  void ops.requestPlan({
    type: 'create-tag',
    name,
    commit: dialog.hash ?? undefined,
    message: dialog.message.trim() || undefined
  })
}

function onKeydown(event: KeyboardEvent) {
  const ctrl = event.ctrlKey || event.metaKey
  if (ctrl && event.key.toLowerCase() === 'o') {
    event.preventDefault()
    void openRepo()
    return
  }
  if (ctrl && event.key.toLowerCase() === 'z') {
    event.preventDefault()
    void ops.undo()
    return
  }
  if (event.key === 'F5') {
    event.preventDefault()
    void repo.refresh()
    return
  }
  if (event.key === 'Escape' && !view.showPreview) {
    view.clearSelection()
  }
}

let pollTimer: number | null = null

function startStaleWatch() {
  if (repo.isBrowserPreview) return
  pollTimer = window.setInterval(async () => {
    if (!repo.repo || repo.loading || ops.executing || view.showPreview) return
    const graphBefore = repo.graph
    if (!graphBefore) return
    const ok = await repo.refresh(true)
    if (!ok || !repo.graph) return
    const before = graphBefore.head.hash
    const after = repo.graph.head.hash
    const branchSigBefore = graphBefore.branches.map((b) => `${b.name}:${b.commitHash}`).join('|')
    const branchSigAfter = repo.graph.branches.map((b) => `${b.name}:${b.commitHash}`).join('|')
    if (before !== after || branchSigBefore !== branchSigAfter) {
      Message.info('检测到仓库在应用外被修改，图形已刷新')
    }
  }, 20000)
}

onMounted(() => {
  const saved = window.localStorage.getItem(THEME_KEY)
  if (saved === 'dark' || saved === 'light') view.theme = saved
  else if (window.matchMedia('(prefers-color-scheme: dark)').matches) view.theme = 'dark'
  applyTheme()
  window.addEventListener('keydown', onKeydown)
  startStaleWatch()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  if (pollTimer !== null) window.clearInterval(pollTimer)
})
</script>

<style scoped>
.empty-state {
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 40px;
}

.empty-card {
  max-width: 520px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: 14px;
  padding: 32px 34px;
  box-shadow: var(--shadow-md);
  text-align: center;
}

.empty-logo {
  width: 56px;
  height: 56px;
  border-radius: 14px;
  background: var(--accent-weak);
  color: var(--accent);
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0 auto 16px;
}

.empty-card h1 {
  font-size: 19px;
  font-weight: 650;
  margin: 0 0 10px;
}

.empty-desc {
  font-size: 12.5px;
  line-height: 1.8;
  color: var(--text-2);
  margin: 0 0 20px;
  text-align: left;
}

.empty-actions {
  display: flex;
  gap: 10px;
  justify-content: center;
  margin-bottom: 14px;
}

.empty-btn {
  width: auto;
  padding: 8px 18px;
  justify-content: center;
  align-items: center;
}

.preview-note {
  font-size: 11.5px;
  color: var(--warn);
  background: color-mix(in srgb, var(--warn) 10%, transparent);
  border-radius: 6px;
  padding: 7px 10px;
  margin-bottom: 14px;
  text-align: left;
  line-height: 1.6;
}

.error-note {
  font-size: 11.5px;
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 10%, transparent);
  border-radius: 6px;
  padding: 7px 10px;
  margin-bottom: 14px;
  text-align: left;
}

.feature-list {
  list-style: none;
  padding: 0;
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  text-align: left;
  font-size: 12px;
  color: var(--text-2);
}

.feature-list li {
  display: flex;
  align-items: center;
  gap: 8px;
}

.num {
  width: 17px;
  height: 17px;
  border-radius: 50%;
  background: var(--bg-subtle);
  color: var(--text-3);
  font-size: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: 0 0 17px;
}

.dialog-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.dialog-hint {
  font-size: 11.5px;
  color: var(--text-3);
  line-height: 1.6;
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 4px;
}

.op-btn {
  flex-direction: row;
  align-items: center;
}
</style>

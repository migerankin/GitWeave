<template>
  <a-modal
    :visible="view.showPreview"
    :width="980"
    :footer="false"
    :mask-closable="false"
    :esc-to-close="true"
    unmount-on-close
    modal-class="preview-modal"
    @cancel="close"
  >
    <template #title>
      <div class="modal-title">
        <span class="op-badge">{{ typeLabel }}</span>
        <span class="title-text">{{ ops.pendingPlan?.title ?? '操作预览' }}</span>
      </div>
    </template>

    <div v-if="ops.planning" class="state-block">
      <a-spin />
      <div class="state-text">正在校验并基于真实 Git 预演…</div>
    </div>

    <div v-else-if="plan" class="preview-body">
      <div class="summary">
        <span class="pill" :class="riskClass">{{ riskLabel }}</span>
        <span class="pill" :class="conflictClass">{{ conflictLabel }}</span>
        <span v-if="plan.involvesRemote" class="pill warn">涉及远程跟踪分支</span>
        <span v-if="plan.requiresCleanWorktree" class="pill neutral">要求工作区干净</span>
        <span v-if="plan.previewDurationMs > 0" class="pill neutral">预演 {{ plan.previewDurationMs }} ms</span>
        <span v-if="repo.isBrowserPreview" class="pill danger">浏览器预览模式</span>
      </div>

      <div v-if="repo.isBrowserPreview" class="notice info">
        当前在浏览器中运行，计划仅为前端推断结果，不执行真实 Git 操作。请在 Tauri 桌面端中使用。
      </div>

      <div v-if="messages.length" class="notices">
        <div v-for="(m, i) in messages" :key="i" class="notice" :class="m.level">
          <span class="notice-tag">{{ levelLabel(m.level) }}</span>{{ m.message }}
        </div>
      </div>

      <div class="grid">
        <div class="grid-item">
          <div class="grid-label">操作类型</div>
          <div class="grid-value">{{ typeLabel }}</div>
        </div>
        <div class="grid-item">
          <div class="grid-label">操作目标</div>
          <div class="grid-value mono">{{ plan.target ?? plan.source ?? '—' }}</div>
        </div>
        <div class="grid-item">
          <div class="grid-label">影响提交</div>
          <div class="grid-value">{{ plan.affectedCommits.length }} 个</div>
        </div>
        <div class="grid-item">
          <div class="grid-label">影响分支</div>
          <div class="grid-value">{{ plan.affectedBranches.length }} 个</div>
        </div>
      </div>

      <div v-if="plan.affectedBranches.length" class="section">
        <div class="section-title">分支指针变化</div>
        <div class="table">
          <div class="tr th">
            <span>分支</span><span>动作</span><span>原指向</span><span>新指向</span>
          </div>
          <div v-for="b in plan.affectedBranches" :key="b.name + b.action" class="tr">
            <span class="mono">{{ b.name }}</span>
            <span>{{ actionLabel(b.action) }}</span>
            <span class="mono muted">{{ b.from ? b.from.slice(0, 7) : '—' }}</span>
            <span class="mono">{{ b.to ? b.to.slice(0, 7) : '—' }}</span>
          </div>
        </div>
      </div>

      <div v-if="plan.rewrittenCommits.length" class="section">
        <div class="section-title">提交重写映射（旧 → 新）</div>
        <div class="rewrite-list">
          <div v-for="r in plan.rewrittenCommits" :key="r.oldHash" class="rewrite-row">
            <span class="mono muted">{{ r.oldHash.slice(0, 7) }}</span>
            <span class="arrow">→</span>
            <span class="mono" :class="{ gone: !r.newHash }">{{ r.newHash ? r.newHash.slice(0, 7) : '被压缩/删除' }}</span>
            <span class="rewrite-msg ellipsis">{{ r.message }}</span>
          </div>
        </div>
      </div>

      <div class="section graphs">
        <div class="graph-col">
          <div class="graph-title">操作前 DAG</div>
          <MiniGraph :graph="repo.graph" :highlight="plan.affectedCommits" />
        </div>
        <div class="graph-col">
          <div class="graph-title">操作后 DAG（真实 Git 预演）</div>
          <MiniGraph v-if="plan.previewGraph" :graph="plan.previewGraph" :highlight="newHashes" />
          <div v-else class="graph-empty">
            该操作只移动引用指针，不重写历史内容，因此无需预演 DAG 变化。
          </div>
        </div>
      </div>

      <div v-if="showMessageEditor" class="section">
        <div class="section-title">提交信息</div>
        <a-textarea v-model="messageDraft" :auto-size="{ minRows: 2, maxRows: 5 }" placeholder="填写新的提交信息" />
        <button class="text-btn" :disabled="messageDraft === (ops.pendingRequest?.message ?? '')" @click="replanWithMessage">
          应用并重新预演
        </button>
      </div>

      <div v-if="showModeSelector" class="section">
        <div class="section-title">Reset 模式</div>
        <div class="mode-row">
          <button
            v-for="mode in modes"
            :key="mode.value"
            class="mode-btn"
            :class="{ active: currentMode === mode.value, dangerous: mode.value === 'hard' }"
            :disabled="mode.value === 'hard' && !ops.allowDangerous"
            @click="switchMode(mode.value)"
          >
            <span>{{ mode.label }}</span>
            <span class="mode-desc">{{ mode.desc }}</span>
          </button>
        </div>
      </div>

      <div v-if="alternatives.length" class="section">
        <div class="section-title">其他可行解释</div>
        <div class="alt-row">
          <button v-for="(alt, i) in alternatives" :key="i" class="op-btn small" @click="runAlternative(alt.request)">
            {{ alt.label }}
          </button>
        </div>
      </div>

      <div class="section">
        <div class="section-title">
          将执行的 Git 命令
          <button class="text-btn" @click="showCommands = !showCommands">
            {{ showCommands ? '收起' : '展开' }}
          </button>
        </div>
        <pre v-if="showCommands" class="commands"><code>{{ commandLines }}</code></pre>
      </div>

      <div v-if="needsDangerConfirm" class="section danger-zone">
        <a-checkbox v-model="dangerConfirmed">
          我已确认该操作属于高风险历史重写，可能导致提交丢失或 Hash 变化
        </a-checkbox>
      </div>

      <div class="footer">
        <div class="footer-left">
          <span v-if="!plan.isValid" class="blocked-text">该操作未通过校验，无法执行</span>
          <span v-else-if="plan.conflictStatus === 'detected'" class="blocked-text">预演检测到冲突，已阻断执行</span>
          <span v-else class="ok-text">校验通过</span>
        </div>
        <div class="footer-right">
          <button class="op-btn small" :disabled="ops.executing" @click="close">取消</button>
          <button
            class="op-btn small primary"
            :disabled="!canExecute || ops.executing"
            :title="executeHint"
            @click="execute"
          >
            {{ ops.executing ? '执行中…' : '确认执行' }}
          </button>
        </div>
      </div>
    </div>

    <div v-else class="state-block">
      <div class="state-text error">{{ ops.planError ?? '无法生成操作计划' }}</div>
      <button class="op-btn small" @click="close">关闭</button>
    </div>
  </a-modal>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Message } from '@arco-design/web-vue'
import MiniGraph from './MiniGraph.vue'
import { useOpsStore } from '@/stores/ops'
import { useRepoStore } from '@/stores/repo'
import { useViewStore } from '@/stores/view'
import { formatCommand } from '@/utils/format'
import type { OperationRequest, ResetMode, RiskLevel, ConflictStatus, ValidationMessage, BranchChange } from '@/types/git'

const ops = useOpsStore()
const repo = useRepoStore()
const view = useViewStore()

const showCommands = ref(true)
const dangerConfirmed = ref(false)
const messageDraft = ref('')

const plan = computed(() => ops.pendingPlan)

const TYPE_LABELS: Record<string, string> = {
  checkout: '切换分支',
  'create-branch': '创建分支',
  'delete-branch': '删除分支',
  'rename-branch': '重命名分支',
  'move-branch': '移动分支指针',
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

const typeLabel = computed(() => (plan.value ? TYPE_LABELS[plan.value.type] ?? plan.value.type : '操作预览'))

const riskLabelMap: Record<RiskLevel, string> = {
  low: '低风险',
  medium: '中风险',
  high: '高风险',
  blocked: '已阻断'
}

const riskLabel = computed(() => (plan.value ? riskLabelMap[plan.value.riskLevel] : ''))
const riskClass = computed(() => {
  const level = plan.value?.riskLevel ?? 'low'
  return level === 'high' || level === 'blocked' ? 'danger' : level === 'medium' ? 'warn' : 'ok'
})

const conflictClass = computed(() => {
  const status = plan.value?.conflictStatus ?? 'not-needed'
  if (status === 'detected') return 'danger'
  if (status === 'unknown') return 'warn'
  return 'ok'
})

const conflictLabel = computed(() => {
  const status: ConflictStatus = plan.value?.conflictStatus ?? 'not-needed'
  switch (status) {
    case 'detected':
      return '检测到冲突'
    case 'unknown':
      return '冲突状态未知'
    case 'not-needed':
      return '无需冲突预演'
    default:
      return '无冲突'
  }
})

const messages = computed<ValidationMessage[]>(() => plan.value?.validationMessages ?? [])
const newHashes = computed(() =>
  (plan.value?.rewrittenCommits ?? []).map((r) => r.newHash).filter((h): h is string => !!h)
)

const commandLines = computed(() =>
  (plan.value?.commands ?? []).map((c) => `# ${c.description}\n${formatCommand(c.args)}`).join('\n\n')
)

const needsDangerConfirm = computed(() => {
  const p = plan.value
  if (!p) return false
  return p.riskLevel === 'high' || p.type === 'squash' || p.type === 'reorder'
})

const showModeSelector = computed(() => {
  const p = plan.value
  return !!p && (p.type === 'reset' || p.type === 'move-branch')
})

const currentMode = computed<ResetMode>(() => ops.pendingRequest?.resetMode ?? 'mixed')

const showMessageEditor = computed(() => {
  const p = plan.value
  return !!p && (p.type === 'squash' || p.type === 'amend')
})

const modes: { value: ResetMode; label: string; desc: string }[] = [
  { value: 'soft', label: 'Soft', desc: '只移动指针，保留暂存与工作区' },
  { value: 'mixed', label: 'Mixed', desc: '移动指针并重置暂存区，保留工作区文件' },
  { value: 'hard', label: 'Hard', desc: '丢弃工作区改动（高风险）' }
]

const alternatives = computed<{ label: string; request: OperationRequest }[]>(() => {
  const p = plan.value
  const request = ops.pendingRequest
  if (!p || !request) return []
  if (p.type === 'cherry-pick' && p.affectedCommits.length === 1 && request.targetBranch) {
    return [
      {
        label: `改为移动分支 ${request.targetBranch} 到该提交`,
        request: { type: 'move-branch', branch: request.targetBranch, commit: p.affectedCommits[0] }
      }
    ]
  }
  if (p.type === 'merge' && !request.noFf) {
    return [
      {
        label: '强制生成 Merge Commit（--no-ff）',
        request: { ...request, noFf: true }
      }
    ]
  }
  return []
})

const canExecute = computed(() => {
  const p = plan.value
  if (!p || repo.isBrowserPreview || ops.executing) return false
  if (!p.isValid) return false
  if (p.conflictStatus === 'detected' || p.conflictStatus === 'unknown') return false
  if (needsDangerConfirm.value && !dangerConfirmed.value) return false
  return true
})

const executeHint = computed(() => {
  const p = plan.value
  if (!p) return ''
  if (repo.isBrowserPreview) return '浏览器预览模式不执行真实 Git 操作'
  if (!p.isValid) return '计划未通过校验'
  if (p.conflictStatus === 'detected') return '预演检测到冲突，已阻断'
  if (p.conflictStatus === 'unknown') return '冲突状态未知，安全起见阻断'
  if (needsDangerConfirm.value && !dangerConfirmed.value) return '请先勾选风险确认'
  return '执行真实 Git 操作，执行后会重新读取仓库状态'
})

function levelLabel(level: ValidationMessage['level']): string {
  return level === 'error' ? '错误' : level === 'warning' ? '警告' : '信息'
}

function actionLabel(action: BranchChange['action']): string {
  return { move: '移动', create: '创建', delete: '删除', rename: '重命名' }[action]
}

function close() {
  ops.closePreview()
}

async function execute() {
  if (!canExecute.value) return
  const result = await ops.execute()
  if (!result) return
  if (result.success) Message.success('Git 操作已执行，仓库状态已刷新')
  else Message.error(result.error ?? 'Git 操作失败')
}

function switchMode(mode: ResetMode) {
  const request = ops.pendingRequest
  if (!request) return
  void ops.requestPlan({ ...request, resetMode: mode })
}

function replanWithMessage() {
  const request = ops.pendingRequest
  if (!request) return
  void ops.requestPlan({ ...request, message: messageDraft.value })
}

function runAlternative(request: OperationRequest) {
  void ops.requestPlan(request)
}

watch(
  () => ops.pendingPlan?.id,
  () => {
    dangerConfirmed.value = false
    messageDraft.value = ops.pendingRequest?.message ?? ''
    showCommands.value = true
  }
)

watch(dangerConfirmed, (value) => {
  ops.allowDangerous = value
})
</script>

<style scoped>
.modal-title {
  display: flex;
  align-items: center;
  gap: 8px;
}

.op-badge {
  font-size: 11px;
  padding: 1px 7px;
  border-radius: 4px;
  background: var(--accent-weak);
  color: var(--accent);
  font-weight: 600;
}

.title-text {
  font-size: 14px;
  font-weight: 600;
}

.state-block {
  padding: 40px 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
}

.state-text {
  font-size: 12.5px;
  color: var(--text-3);
}

.state-text.error {
  color: var(--danger);
}

.preview-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-height: 68vh;
  overflow-y: auto;
  padding-right: 4px;
}

.summary {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.pill {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid transparent;
}

.pill.ok {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 12%, transparent);
}

.pill.warn {
  color: var(--warn);
  background: color-mix(in srgb, var(--warn) 12%, transparent);
}

.pill.danger {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.pill.neutral {
  color: var(--text-2);
  background: var(--bg-subtle);
}

.notices {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.notice {
  font-size: 12px;
  padding: 7px 10px;
  border-radius: 6px;
  line-height: 1.5;
}

.notice.info {
  background: var(--accent-weak);
  color: var(--accent);
}

.notice.warning {
  background: color-mix(in srgb, var(--warn) 10%, transparent);
  color: var(--warn);
}

.notice.error {
  background: color-mix(in srgb, var(--danger) 10%, transparent);
  color: var(--danger);
}

.notice-tag {
  font-weight: 600;
  margin-right: 6px;
}

.grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
}

.grid-item {
  background: var(--bg-subtle);
  border-radius: 7px;
  padding: 8px 10px;
}

.grid-label {
  font-size: 10.5px;
  color: var(--text-3);
  margin-bottom: 3px;
}

.grid-value {
  font-size: 12.5px;
  font-weight: 550;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.section-title {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-3);
  margin-bottom: 7px;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.table {
  border: 1px solid var(--border);
  border-radius: 7px;
  overflow: hidden;
}

.tr {
  display: grid;
  grid-template-columns: 1.4fr 0.7fr 0.9fr 0.9fr;
  gap: 6px;
  padding: 6px 10px;
  font-size: 11.5px;
  border-bottom: 1px solid var(--border);
}

.tr:last-child {
  border-bottom: none;
}

.tr.th {
  background: var(--bg-subtle);
  color: var(--text-3);
  font-size: 10.5px;
}

.rewrite-list {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.rewrite-row {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 11.5px;
}

.arrow {
  color: var(--text-3);
}

.gone {
  color: var(--danger);
}

.rewrite-msg {
  color: var(--text-3);
  flex: 1;
  min-width: 0;
}

.graphs {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}

.graph-title {
  font-size: 11px;
  color: var(--text-3);
  margin-bottom: 5px;
}

.graph-empty {
  height: 210px;
  border: 1px dashed var(--border);
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 20px;
  font-size: 11.5px;
  color: var(--text-3);
  background: var(--bg-subtle);
}

.mode-row {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.mode-btn {
  display: flex;
  flex-direction: column;
  gap: 3px;
  align-items: flex-start;
  padding: 8px 10px;
  border-radius: 7px;
  border: 1px solid var(--border);
  background: var(--bg-panel);
  cursor: pointer;
  font-size: 12px;
  color: var(--text);
  text-align: left;
}

.mode-btn.active {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-weak);
}

.mode-btn.dangerous {
  color: var(--danger);
}

.mode-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.mode-desc {
  font-size: 10.5px;
  color: var(--text-3);
  line-height: 1.4;
}

.alt-row {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}

.commands {
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  border-radius: 7px;
  padding: 10px 12px;
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--text-2);
  margin: 0;
  max-height: 190px;
  overflow: auto;
  white-space: pre-wrap;
}

.text-btn {
  border: none;
  background: transparent;
  color: var(--accent);
  font-size: 11.5px;
  cursor: pointer;
  padding: 0;
}

.danger-zone {
  background: color-mix(in srgb, var(--danger) 7%, transparent);
  border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
  border-radius: 7px;
  padding: 10px 12px;
}

.footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 12px;
  border-top: 1px solid var(--border);
  gap: 12px;
}

.footer-left {
  font-size: 11.5px;
}

.footer-right {
  display: flex;
  gap: 8px;
}

.blocked-text {
  color: var(--danger);
}

.ok-text {
  color: var(--ok);
}

.muted {
  color: var(--text-3);
}

.ellipsis {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.op-btn {
  flex-direction: row;
  align-items: center;
}
</style>

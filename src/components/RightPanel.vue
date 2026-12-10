<template>
  <aside class="right-panel">
    <!-- 无选中：仓库概览 -->
    <template v-if="view.selectionState.kind === 'none'">
      <div class="panel-section">
        <div class="panel-title">仓库概览</div>
        <div v-if="repo.repo" class="kv">
          <div class="kv-row">
            <span class="k">路径</span>
            <span class="v mono ellipsis" :title="repo.repo.path">{{ repo.repo.path }}</span>
          </div>
          <div class="kv-row">
            <span class="k">Git</span>
            <span class="v">{{ repo.status?.gitVersion ?? '—' }}</span>
          </div>
          <div class="kv-row">
            <span class="k">HEAD</span>
            <span class="v">{{ headText }}</span>
          </div>
          <div class="kv-row">
            <span class="k">远程</span>
            <span class="v">{{ repo.status?.remotes.length ? repo.status.remotes.join(', ') : '无' }}</span>
          </div>
          <div class="kv-row">
            <span class="k">工作区</span>
            <span class="v">
              <span v-if="repo.status?.isDirty" class="warn-text">有未提交修改</span>
              <span v-else class="ok-text">干净</span>
              <span v-if="repo.status?.untracked" class="muted">（{{ repo.status.untracked }} 个未跟踪）</span>
            </span>
          </div>
        </div>
        <div v-else class="op-desc">尚未打开仓库。</div>
      </div>

      <div v-if="repo.graph" class="panel-section">
        <div class="panel-title">
          本地分支 <span class="count">{{ repo.localBranches.length }}</span>
        </div>
        <div class="ref-list">
          <div
            v-for="b in repo.localBranches"
            :key="b.name"
            class="ref-row"
            :class="{ current: b.isCurrent }"
            @click="view.selectBranch(b.name)"
          >
            <span class="ref-dot" :style="{ background: colorForName(b.name) }" />
            <span class="ref-name ellipsis">{{ b.name }}</span>
            <span v-if="b.isCurrent" class="mini-badge">HEAD</span>
            <span class="ref-hash mono">{{ shortHash(b.commitHash) }}</span>
            <button
              class="ref-action"
              :title="`切换到 ${b.name}`"
              :disabled="b.isCurrent || !!repo.status?.inProgress"
              @click.stop="run({ type: 'checkout', branch: b.name })"
            >
              ⇄
            </button>
          </div>
        </div>
      </div>

      <div v-if="repo.remoteBranches.length" class="panel-section">
        <div class="panel-title">远程跟踪分支</div>
        <div class="ref-list">
          <div v-for="b in repo.remoteBranches" :key="b.name" class="ref-row remote" @click="view.selectBranch(b.name)">
            <span class="ref-dot" :style="{ background: colorForName(b.name) }" />
            <span class="ref-name ellipsis">{{ b.name }}</span>
            <span class="ref-hash mono">{{ shortHash(b.commitHash) }}</span>
          </div>
        </div>
      </div>

      <div v-if="repo.tags.length" class="panel-section">
        <div class="panel-title">标签 <span class="count">{{ repo.tags.length }}</span></div>
        <div class="ref-list">
          <div v-for="t in repo.tags" :key="t.name" class="ref-row" @click="view.selectTag(t.name)">
            <span class="tag-dot" />
            <span class="ref-name ellipsis">{{ t.name }}</span>
            <span class="ref-hash mono">{{ shortHash(t.commitHash) }}</span>
          </div>
        </div>
      </div>

      <div class="panel-section">
        <div class="panel-title">图形操作速览</div>
        <ul class="tips">
          <li>双击提交：查看详情</li>
          <li>拖动提交到分支标签：Cherry-pick</li>
          <li>拖动分支标签到提交：移动指针 / Reset</li>
          <li>拖动分支标签到分支标签：Merge</li>
          <li>拖动分叉连线端点：Rebase</li>
          <li>拖动分支标签到右下删除区：删除分支</li>
          <li>Ctrl / Shift 点击提交：多选，可批量操作</li>
        </ul>
      </div>
    </template>

    <!-- 提交选中 -->
    <template v-else-if="view.selectionState.kind === 'commit' || view.selectionState.kind === 'multi'">
      <div class="panel-section commit-head">
        <div class="panel-title">
          提交
          <span class="mono hash-full">{{ shortHash(view.primaryHash) }}</span>
        </div>
        <div v-if="view.multiSelected" class="multi-note">
          已选中 <strong>{{ view.selectedCommits.length }}</strong> 个提交，可执行批量操作
        </div>
        <template v-else-if="commit">
          <div class="commit-msg" :title="commit.message">{{ commit.message }}</div>
          <div class="commit-meta">
            <span>{{ commit.author }}</span>
            <span class="dot">·</span>
            <span>{{ absoluteTime(commit.timestamp) }}</span>
          </div>
          <div v-if="commit.isMerge" class="merge-note">Merge Commit（{{ commit.parentHashes.length }} 个父提交）</div>
        </template>
      </div>

      <div v-if="!view.multiSelected && commit" class="panel-section">
        <div class="panel-title">关系</div>
        <div class="relation">
          <div class="rel-label">父提交</div>
          <div class="rel-values">
            <button
              v-for="p in commit.parentHashes"
              :key="p"
              class="link-chip mono"
              @click="focusCommit(p)"
            >
              {{ shortHash(p) }}
            </button>
            <span v-if="commit.parentHashes.length === 0" class="muted">无（初始提交）</span>
          </div>
        </div>
        <div class="relation">
          <div class="rel-label">子提交</div>
          <div class="rel-values">
            <button
              v-for="c in commit.childHashes"
              :key="c"
              class="link-chip mono"
              @click="focusCommit(c)"
            >
              {{ shortHash(c) }}
            </button>
            <span v-if="commit.childHashes.length === 0" class="muted">无</span>
          </div>
        </div>
        <div class="relation">
          <div class="rel-label">分支</div>
          <div class="rel-values">
            <span v-for="b in commit.branches" :key="b" class="chip branch" :style="branchChipStyle(b)">{{ b }}</span>
            <span v-if="commit.branches.length === 0" class="muted">不属于任何本地分支</span>
          </div>
        </div>
        <div class="relation">
          <div class="rel-label">标签</div>
          <div class="rel-values">
            <span v-for="t in commit.tags" :key="t" class="chip tag">{{ t }}</span>
            <span v-if="commit.tags.length === 0" class="muted">无</span>
          </div>
        </div>
        <div v-if="detail" class="stat-line">
          {{ detail.filesChanged }} 个文件 · <span class="ok-text">+{{ detail.insertions }}</span>
          <span class="danger-text">-{{ detail.deletions }}</span>
          <span v-if="detail.isMerge" class="muted">（合并提交不统计变更）</span>
        </div>
      </div>

      <div class="panel-section">
        <div class="panel-title">可执行操作</div>

        <div v-if="view.multiSelected" class="op-list">
          <button class="op-btn" :disabled="!squashIntentResult.valid" @click="runSquash">
            <span class="op-name">Squash 压缩提交</span>
            <span class="op-desc">{{ squashIntentResult.hint }}</span>
          </button>
          <div class="op-row">
            <a-select v-model="targetBranch" size="small" placeholder="目标分支" class="grow" :options="localBranchOptions" />
            <button class="op-btn small" :disabled="!targetBranch" @click="runCherryPick">Cherry-pick</button>
          </div>
        </div>

        <div v-else-if="commit" class="op-list">
          <div class="op-row">
            <a-select v-model="targetBranch" size="small" placeholder="Cherry-pick 到分支" class="grow" :options="cherryOptions" />
            <button class="op-btn small" :disabled="!targetBranch" @click="runCherryPick">Cherry-pick</button>
          </div>

          <button class="op-btn" @click="runRevert">
            <span class="op-name">Revert 反向提交</span>
            <span class="op-desc">生成一个抵消该提交内容的新提交</span>
          </button>

          <div class="op-row">
            <a-select v-model="resetBranch" size="small" placeholder="Reset 分支" class="grow" :options="localBranchOptions" />
            <button class="op-btn small" @click="runReset">Reset</button>
          </div>

          <div class="op-row">
            <a-select v-model="rebaseTarget" size="small" placeholder="Rebase 到分支" class="grow" :options="localBranchOptions" />
            <button class="op-btn small" :disabled="!rebaseTarget || !ownBranch" @click="runRebase">Rebase</button>
          </div>

          <div class="op-row">
            <a-select v-model="mergeTarget" size="small" placeholder="合并到的目标分支" class="grow" :options="localBranchOptions" />
            <button class="op-btn small" :disabled="!mergeTarget || !ownBranch" @click="runMerge">Merge</button>
          </div>

          <div class="op-row two">
            <button class="op-btn small" @click="view.openCreateBranch(commit.hash)">创建分支</button>
            <button class="op-btn small" @click="view.openCreateTag(commit.hash)">创建标签</button>
          </div>

          <button class="op-btn" :disabled="!isHeadCommit || !repo.canRewriteHistory" @click="runAmend">
            <span class="op-name">Amend 修改最新提交</span>
            <span class="op-desc">
              {{ isHeadCommit ? '仅修改提交信息，需要工作区干净' : '仅当前分支的最新提交可修改' }}
            </span>
          </button>

          <button class="op-btn" :disabled="commit.isMerge" @click="runCheckoutDetached">
            <span class="op-name">检出该提交（Detached HEAD）</span>
            <span class="op-desc">进入游离 HEAD 状态，应用会明确提示</span>
          </button>
        </div>
      </div>

      <div class="panel-section">
        <div class="panel-title">风险提示</div>
        <ul class="tips">
          <li>历史重写类操作（Rebase / Reset / Amend / Squash）会改变提交 Hash。</li>
          <li>所有操作都会先经过校验与真实 Git 预演，预览确认后才执行。</li>
          <li>工作区不干净时禁止历史重写，未提交修改不会被静默覆盖。</li>
        </ul>
      </div>
    </template>

    <!-- 分支选中 -->
    <template v-else-if="view.selectionState.kind === 'branch' && selectedBranch">
      <div class="panel-section">
        <div class="panel-title">
          分支
          <span class="mini-badge" v-if="selectedBranch.isCurrent">当前检出</span>
        </div>
        <div class="branch-name">
          <span class="ref-dot" :style="{ background: colorForName(selectedBranch.name) }" />
          <span class="ellipsis">{{ selectedBranch.name }}</span>
        </div>
        <div class="kv">
          <div class="kv-row">
            <span class="k">指向</span>
            <span class="v mono">{{ shortHash(selectedBranch.commitHash) }}</span>
          </div>
          <div class="kv-row">
            <span class="k">上游</span>
            <span class="v">{{ selectedBranch.upstream ?? '未设置' }}</span>
          </div>
          <div class="kv-row">
            <span class="k">领先/落后</span>
            <span class="v">
              <span class="ok-text">↑{{ selectedBranch.ahead }}</span>
              <span class="muted"> / </span>
              <span class="danger-text">↓{{ selectedBranch.behind }}</span>
            </span>
          </div>
          <div class="kv-row">
            <span class="k">类型</span>
            <span class="v">{{ selectedBranch.isRemote ? '远程跟踪分支' : '本地分支' }}</span>
          </div>
        </div>
      </div>

      <div class="panel-section">
        <div class="panel-title">分支操作</div>
        <div class="op-list">
          <button
            class="op-btn primary"
            :disabled="selectedBranch.isCurrent || selectedBranch.isRemote || !!repo.status?.inProgress"
            @click="run({ type: 'checkout', branch: selectedBranch.name })"
          >
            <span class="op-name">切换到此分支</span>
            <span class="op-desc">git checkout {{ selectedBranch.name }}</span>
          </button>

          <button class="op-btn" @click="view.openRenameBranch(selectedBranch.name)">
            <span class="op-name">重命名分支</span>
            <span class="op-desc">git branch -m</span>
          </button>

          <div class="op-row">
            <a-select v-model="mergeInto" size="small" placeholder="合并到分支" class="grow" :options="mergeTargetOptions" />
            <button class="op-btn small" :disabled="!mergeInto" @click="runMergeFromBranch">Merge</button>
          </div>

          <div class="op-row">
            <a-select v-model="rebaseOnto" size="small" placeholder="Rebase 到分支" class="grow" :options="mergeTargetOptions" />
            <button class="op-btn small" :disabled="!rebaseOnto" @click="runRebaseFromBranch">Rebase</button>
          </div>

          <button
            class="op-btn danger"
            :disabled="selectedBranch.isCurrent || selectedBranch.isRemote"
            @click="run({ type: 'delete-branch', branch: selectedBranch.name })"
          >
            <span class="op-name">删除分支</span>
            <span class="op-desc">当前检出的分支不可删除；未合并提交会被告警阻断</span>
          </button>
        </div>
      </div>
    </template>

    <!-- 标签选中 -->
    <template v-else-if="view.selectionState.kind === 'tag' && selectedTag">
      <div class="panel-section">
        <div class="panel-title">标签</div>
        <div class="branch-name">
          <span class="tag-dot" />
          <span class="ellipsis">{{ selectedTag.name }}</span>
        </div>
        <div class="kv">
          <div class="kv-row">
            <span class="k">指向</span>
            <span class="v mono">{{ shortHash(selectedTag.commitHash) }}</span>
          </div>
          <div class="kv-row">
            <span class="k">类型</span>
            <span class="v">{{ selectedTag.isAnnotated ? '附注标签（annotated）' : '轻量标签（lightweight）' }}</span>
          </div>
        </div>
      </div>
      <div class="panel-section">
        <div class="panel-title">标签操作</div>
        <div class="op-list">
          <button class="op-btn danger" @click="run({ type: 'delete-tag', name: selectedTag.name })">
            <span class="op-name">删除标签</span>
            <span class="op-desc">git tag -d {{ selectedTag.name }}</span>
          </button>
        </div>
      </div>
    </template>

    <!-- 连线选中 -->
    <template v-else-if="view.selectionState.kind === 'edge' && selectedEdge">
      <div class="panel-section">
        <div class="panel-title">提交关系连线</div>
        <div class="relation">
          <div class="rel-label">父提交</div>
          <div class="rel-values">
            <button class="link-chip mono" @click="focusCommit(selectedEdge.source)">{{ shortHash(selectedEdge.source) }}</button>
            <span class="muted">{{ commitOf(selectedEdge.source)?.message }}</span>
          </div>
        </div>
        <div class="relation">
          <div class="rel-label">子提交</div>
          <div class="rel-values">
            <button class="link-chip mono" @click="focusCommit(selectedEdge.target)">{{ shortHash(selectedEdge.target) }}</button>
            <span class="muted">{{ commitOf(selectedEdge.target)?.message }}</span>
          </div>
        </div>
        <p class="op-desc">
          父子关系不能直接修改。删除连线不会执行任何 Git 操作；请使用下面的合法操作改变历史结构。
        </p>
      </div>
      <div class="panel-section">
        <div class="panel-title">合法替代操作</div>
        <div class="op-list">
          <div class="op-row">
            <a-select v-model="rebaseOnto" size="small" placeholder="把该分支 Rebase 到提交/分支" class="grow" :options="commitOptions" />
            <button class="op-btn small" :disabled="!rebaseOnto" @click="runRebaseEdge">Rebase</button>
          </div>
          <button class="op-btn" @click="runRevertEdge">
            <span class="op-name">Revert 子提交</span>
            <span class="op-desc">用反向提交抵消 {{ shortHash(selectedEdge.target) }} 的改动</span>
          </button>
          <button class="op-btn" @click="focusCommit(selectedEdge.target)">
            <span class="op-name">定位到子提交</span>
            <span class="op-desc">查看详情与可执行操作</span>
          </button>
        </div>
      </div>
    </template>
  </aside>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { colorForName } from '@/graph/colors'
import { absoluteTime, shortHash } from '@/utils/format'
import { useRepoStore } from '@/stores/repo'
import { useViewStore } from '@/stores/view'
import { useOpsStore } from '@/stores/ops'
import { canvasApi } from '@/graph/canvasApi'
import { squashIntent } from '@/logic/interpreter'
import { branchesContaining, owningBranch } from '@/logic/topology'
import type { OperationRequest } from '@/types/git'

const repo = useRepoStore()
const view = useViewStore()
const ops = useOpsStore()

const targetBranch = ref<string | undefined>()
const resetBranch = ref<string | undefined>()
const rebaseTarget = ref<string | undefined>()
const mergeTarget = ref<string | undefined>()
const mergeInto = ref<string | undefined>()
const rebaseOnto = ref<string | undefined>()

const commit = computed(() => view.selectedCommit)
const detail = computed(() => (repo.detail?.hash === view.primaryHash ? repo.detail : null))
const selectedBranch = computed(() => repo.branchOf(view.selectedBranch))
const selectedTag = computed(() => (view.selectedTag ? repo.tagMap.get(view.selectedTag) ?? null : null))

const selectedEdge = computed(() => {
  const id = view.selectionState.edgeId
  if (!id) return null
  const match = id.match(/^(.+)->(.+):(\d+)$/)
  if (!match) return null
  return { source: match[1], target: match[2] }
})

const headText = computed(() => {
  if (!repo.head) return '—'
  if (repo.head.mode === 'detached') return `Detached HEAD @ ${shortHash(repo.head.hash)}`
  if (repo.head.mode === 'unborn') return '尚无提交'
  return repo.currentBranch ?? '—'
})

const localBranchOptions = computed(() =>
  repo.localBranches.map((b) => ({ label: b.name, value: b.name }))
)

const cherryOptions = computed(() =>
  repo.localBranches
    .filter((b) => b.name !== view.selectedBranch)
    .map((b) => ({ label: b.name, value: b.name }))
)

const mergeTargetOptions = computed(() =>
  repo.localBranches
    .filter((b) => b.name !== view.selectedBranch)
    .map((b) => ({ label: b.name, value: b.name }))
)

const commitOptions = computed(() =>
  repo.commits.slice(0, 200).map((c) => ({ label: `${c.shortHash} ${c.message.slice(0, 28)}`, value: c.hash }))
)

const ownBranch = computed(() => (view.primaryHash ? owningBranch(repo.graph!, view.primaryHash) : null))

const isHeadCommit = computed(() => {
  const b = repo.currentBranch ? repo.branchOf(repo.currentBranch) : null
  return !!commit.value && !!b && b.commitHash === commit.value.hash && !commit.value.isMerge
})

const squashIntentResult = computed(() => {
  if (!repo.graph) return { valid: false, hint: '未加载仓库', request: null, alternatives: [] }
  return squashIntent(repo.graph, view.selectedHashes)
})

const branchChipStyleCache = new Map<string, Record<string, string>>()

function branchChipStyle(name: string) {
  const cached = branchChipStyleCache.get(name)
  if (cached) return cached
  const color = colorForName(name)
  const style = { color, borderColor: `${color}55`, background: `${color}14` }
  branchChipStyleCache.set(name, style)
  return style
}

function commitOf(hash: string) {
  return repo.commitOf(hash)
}

function focusCommit(hash: string) {
  view.selectCommit(hash)
  canvasApi.focusNode(hash)
}

function run(request: OperationRequest) {
  void ops.requestPlan(request)
}

function runCherryPick() {
  if (!view.selectedCommits.length || !targetBranch.value) return
  run({
    type: 'cherry-pick',
    commits: view.selectedCommits.map((c) => c.hash),
    targetBranch: targetBranch.value
  })
}

function runSquash() {
  const intent = squashIntentResult.value
  if (intent.request) run(intent.request)
}

function runRevert() {
  if (!commit.value) return
  run({ type: 'revert', commit: commit.value.hash })
}

function runReset() {
  if (!commit.value || !resetBranch.value) return
  run({ type: 'reset', branch: resetBranch.value, commit: commit.value.hash, resetMode: 'mixed' })
}

function runRebase() {
  if (!ownBranch.value || !rebaseTarget.value) return
  run({ type: 'rebase', branch: ownBranch.value, targetBranch: rebaseTarget.value })
}

function runMerge() {
  if (!ownBranch.value || !mergeTarget.value) return
  run({ type: 'merge', branch: ownBranch.value, targetBranch: mergeTarget.value })
}

function runAmend() {
  if (!commit.value) return
  run({ type: 'amend', commit: commit.value.hash, message: commit.value.message })
}

function runCheckoutDetached() {
  if (!commit.value) return
  run({ type: 'checkout', commit: commit.value.hash })
}

function runMergeFromBranch() {
  if (!selectedBranch.value || !mergeInto.value) return
  run({ type: 'merge', branch: selectedBranch.value.name, targetBranch: mergeInto.value })
}

function runRebaseFromBranch() {
  if (!selectedBranch.value || !rebaseOnto.value) return
  run({ type: 'rebase', branch: selectedBranch.value.name, targetBranch: rebaseOnto.value })
}

function runRebaseEdge() {
  if (!selectedEdge.value || !rebaseOnto.value) return
  const branch = repo.graph ? branchesContaining(repo.graph, selectedEdge.value.target)[0] : null
  run({
    type: 'rebase',
    branch: branch ?? undefined,
    commit: rebaseOnto.value,
    boundary: selectedEdge.value.source
  })
}

function runRevertEdge() {
  if (!selectedEdge.value) return
  run({ type: 'revert', commit: selectedEdge.value.target })
}

watch(
  () => view.primaryHash,
  (hash) => {
    if (!hash) return
    targetBranch.value = undefined
    resetBranch.value = repo.currentBranch ?? undefined
    rebaseTarget.value = undefined
    mergeTarget.value = undefined
    if (!view.multiSelected) void repo.loadDetail(hash)
  },
  { immediate: true }
)

watch(
  () => view.selectedBranch,
  (name) => {
    mergeInto.value = undefined
    rebaseOnto.value = undefined
    void name
  }
)
</script>

<style scoped>
.right-panel {
  width: 356px;
  flex: 0 0 356px;
  background: var(--bg-panel);
  border-left: 1px solid var(--border);
  overflow-y: auto;
  overflow-x: hidden;
  display: flex;
  flex-direction: column;
}

.commit-head .hash-full {
  font-size: 11px;
  color: var(--text-3);
  font-weight: 400;
}

.commit-msg {
  font-size: 13px;
  font-weight: 550;
  line-height: 1.5;
  margin-bottom: 6px;
  word-break: break-word;
}

.commit-meta {
  font-size: 11.5px;
  color: var(--text-3);
  display: flex;
  gap: 4px;
  align-items: center;
}

.merge-note {
  margin-top: 8px;
  font-size: 11px;
  color: var(--accent);
  background: var(--accent-weak);
  border-radius: 5px;
  padding: 4px 8px;
}

.multi-note {
  font-size: 12px;
  color: var(--text-2);
  background: var(--bg-subtle);
  border-radius: 6px;
  padding: 8px 10px;
}

.kv {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.kv-row {
  display: flex;
  gap: 10px;
  font-size: 12px;
  align-items: baseline;
}

.k {
  color: var(--text-3);
  flex: 0 0 62px;
}

.v {
  color: var(--text);
  flex: 1;
  min-width: 0;
}

.ellipsis {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.relation {
  display: flex;
  gap: 8px;
  margin-bottom: 8px;
  font-size: 12px;
}

.rel-label {
  color: var(--text-3);
  flex: 0 0 52px;
}

.rel-values {
  display: flex;
  gap: 5px;
  flex-wrap: wrap;
  align-items: center;
  min-width: 0;
}

.link-chip {
  border: 1px solid var(--border);
  background: var(--bg-subtle);
  color: var(--accent);
  border-radius: 4px;
  padding: 1px 5px;
  font-size: 11px;
  cursor: pointer;
}

.link-chip:hover {
  border-color: var(--accent);
}

.stat-line {
  font-size: 11.5px;
  color: var(--text-2);
  margin-top: 6px;
  padding-top: 8px;
  border-top: 1px dashed var(--border);
}

.op-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.op-row {
  display: flex;
  gap: 6px;
  align-items: center;
}

.op-row.two {
  display: grid;
  grid-template-columns: 1fr 1fr;
}

.grow {
  flex: 1;
  min-width: 0;
}

.op-btn {
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
}

.op-btn.small {
  flex: 0 0 auto;
  padding: 5px 10px;
  align-items: center;
  justify-content: center;
}

.op-name {
  font-size: 12.5px;
  font-weight: 500;
}

.ref-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ref-row {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 5px 6px;
  border-radius: 5px;
  cursor: pointer;
  font-size: 12px;
}

.ref-row:hover {
  background: var(--bg-hover);
}

.ref-row.current {
  background: var(--accent-weak);
}

.ref-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex: 0 0 7px;
}

.tag-dot {
  width: 7px;
  height: 7px;
  border-radius: 2px;
  background: var(--warn);
  flex: 0 0 7px;
}

.ref-name {
  flex: 1;
  min-width: 0;
}

.ref-hash {
  font-size: 10.5px;
  color: var(--text-3);
}

.ref-action {
  width: 18px;
  height: 18px;
  border-radius: 4px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-3);
  cursor: pointer;
  font-size: 11px;
  line-height: 1;
  padding: 0;
}

.ref-action:hover:not(:disabled) {
  background: var(--bg-subtle);
  border-color: var(--border);
  color: var(--accent);
}

.ref-action:disabled {
  opacity: 0.3;
  cursor: not-allowed;
}

.mini-badge {
  font-size: 9.5px;
  padding: 1px 4px;
  border-radius: 3px;
  background: var(--ok);
  color: #fff;
  font-weight: 600;
  letter-spacing: 0.2px;
}

.count {
  font-size: 10.5px;
  color: var(--text-3);
  background: var(--bg-subtle);
  border-radius: 8px;
  padding: 1px 6px;
  font-weight: 400;
}

.tips {
  margin: 0;
  padding-left: 16px;
  font-size: 11.5px;
  color: var(--text-3);
  line-height: 1.75;
}

.ok-text {
  color: var(--ok);
}

.warn-text {
  color: var(--warn);
}

.danger-text {
  color: var(--danger);
}

.muted {
  color: var(--text-3);
  font-size: 11.5px;
}

.branch-name {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  font-weight: 600;
  margin-bottom: 10px;
}

.dot {
  opacity: 0.6;
}
</style>

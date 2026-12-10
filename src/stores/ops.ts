import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { ExecuteResult, OperationPlan, OperationRecord, OperationRequest } from '@/types/git'
import { executeOperation, operationLog, planOperation, undoLast } from '@/api/bridge'
import { useRepoStore } from './repo'
import { useViewStore } from './view'

const EMPTY_RESULT: ExecuteResult = {
  success: false,
  error: '未打开仓库',
  graph: null,
  executedCommands: [],
  undoId: null,
  output: ''
}

export const useOpsStore = defineStore('ops', () => {
  const repo = useRepoStore()
  const view = useViewStore()

  const pendingPlan = ref<OperationPlan | null>(null)
  const pendingRequest = ref<OperationRequest | null>(null)
  const planning = ref(false)
  const executing = ref(false)
  const planError = ref<string | null>(null)
  const log = ref<OperationRecord[]>([])
  const lastResult = ref<ExecuteResult | null>(null)
  const allowDangerous = ref(false)

  const lastUndoable = computed(() => {
    const first = log.value[0]
    return !!first && !first.restored
  })

  /** 生成操作计划（含真实 Git 预演），不执行任何变更 */
  async function requestPlan(request: OperationRequest) {
    if (!repo.repo) return
    planning.value = true
    planError.value = null
    allowDangerous.value = false
    try {
      const plan = await planOperation(repo.repo.path, request)
      pendingRequest.value = request
      pendingPlan.value = plan
      view.showPreview = true
    } catch (e) {
      planError.value = e instanceof Error ? e.message : String(e)
      pendingPlan.value = null
      pendingRequest.value = null
    } finally {
      planning.value = false
    }
  }

  function closePreview() {
    view.showPreview = false
    pendingPlan.value = null
    pendingRequest.value = null
    allowDangerous.value = false
  }

  /** 执行计划：只有在用户确认后调用，后端会重新校验后执行真实 Git 命令 */
  async function execute(): Promise<ExecuteResult> {
    if (!repo.repo || !pendingRequest.value) return { ...EMPTY_RESULT, error: '没有待执行的操作' }
    executing.value = true
    planError.value = null
    try {
      const result = await executeOperation(repo.repo.path, pendingRequest.value, allowDangerous.value)
      lastResult.value = result
      if (result.graph) repo.graph = result.graph
      else await repo.refresh(true)
      await loadLog()
      closePreview()
      view.clearSelection()
      if (!result.success) planError.value = result.error ?? 'Git 操作失败'
      return result
    } catch (e) {
      planError.value = e instanceof Error ? e.message : String(e)
      await repo.refresh(true)
      return { ...EMPTY_RESULT, error: planError.value ?? '执行失败' }
    } finally {
      executing.value = false
    }
  }

  async function undo() {
    if (!repo.repo) return
    executing.value = true
    planError.value = null
    try {
      const result = await undoLast(repo.repo.path)
      lastResult.value = result
      if (result.graph) repo.graph = result.graph
      else await repo.refresh(true)
      await loadLog()
      view.clearSelection()
      if (!result.success) planError.value = result.error ?? '撤销失败'
      return result
    } catch (e) {
      planError.value = e instanceof Error ? e.message : String(e)
      await repo.refresh(true)
      return
    } finally {
      executing.value = false
    }
  }

  async function loadLog() {
    if (!repo.repo) {
      log.value = []
      return
    }
    try {
      log.value = await operationLog(repo.repo.path)
    } catch {
      log.value = []
    }
  }

  function clearPlanError() {
    planError.value = null
  }

  return {
    pendingPlan,
    pendingRequest,
    planning,
    executing,
    planError,
    log,
    lastResult,
    allowDangerous,
    lastUndoable,
    requestPlan,
    closePreview,
    execute,
    undo,
    loadLog,
    clearPlanError
  }
})

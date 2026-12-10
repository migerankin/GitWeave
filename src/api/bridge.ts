/**
 * 前端与 Rust 后端的唯一通道。
 * - Tauri 环境：全部通过 invoke 调用真实 Git 实现。
 * - 浏览器环境：走 mock，仅用于界面调试，绝不伪装真实 Git 执行成功。
 */
import type {
  CommitDetail,
  ExecuteResult,
  Graph,
  OperationPlan,
  OperationRecord,
  OperationRequest,
  RepoInfo
} from '@/types/git'
import {
  MOCK_REPO_PATH,
  mockCommitDetail,
  mockLoadGraph,
  mockOpenRepository,
  mockOperationLog,
  mockPlan
} from './mock'

export const IS_TAURI =
  typeof window !== 'undefined' && Object.prototype.hasOwnProperty.call(window, '__TAURI_INTERNALS__')

async function invokeCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<T>(cmd, args)
}

export async function pickRepository(): Promise<string | null> {
  if (!IS_TAURI) return MOCK_REPO_PATH
  const { open } = await import('@tauri-apps/plugin-dialog')
  const selected = await open({
    directory: true,
    multiple: false,
    title: '选择要打开的 Git 仓库'
  })
  if (typeof selected === 'string') return selected
  return null
}

export async function openRepository(path: string): Promise<RepoInfo> {
  if (!IS_TAURI) return mockOpenRepository()
  return invokeCmd<RepoInfo>('open_repository', { path })
}

export async function loadGraph(path: string): Promise<Graph> {
  if (!IS_TAURI) return mockLoadGraph()
  return invokeCmd<Graph>('load_graph', { path })
}

export async function commitDetail(path: string, hash: string): Promise<CommitDetail> {
  if (!IS_TAURI) return mockCommitDetail(hash)
  return invokeCmd<CommitDetail>('commit_detail', { path, hash })
}

export async function planOperation(path: string, request: OperationRequest): Promise<OperationPlan> {
  if (!IS_TAURI) return mockPlan(request)
  return invokeCmd<OperationPlan>('plan_operation', { path, request })
}

export async function executeOperation(
  path: string,
  request: OperationRequest,
  allowDangerous: boolean
): Promise<ExecuteResult> {
  if (!IS_TAURI) {
    throw new Error('浏览器预览模式不执行真实 Git 操作，请在 Tauri 桌面端运行。')
  }
  return invokeCmd<ExecuteResult>('execute_operation', { path, request, allowDangerous })
}

export async function undoLast(path: string): Promise<ExecuteResult> {
  if (!IS_TAURI) {
    throw new Error('浏览器预览模式无操作可撤销。')
  }
  return invokeCmd<ExecuteResult>('undo_last', { path })
}

export async function operationLog(path: string): Promise<OperationRecord[]> {
  if (!IS_TAURI) return mockOperationLog()
  return invokeCmd<OperationRecord[]>('operation_log', { path })
}

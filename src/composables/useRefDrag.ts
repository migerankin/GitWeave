import { useDragStore, type DragKind, type DropTargetType } from '@/stores/drag'
import { useRepoStore } from '@/stores/repo'
import { useOpsStore } from '@/stores/ops'
import {
  branchDropOnBranch,
  branchDropOnCommit,
  branchDropOnTrash,
  type Intent
} from '@/logic/interpreter'

interface DropHit {
  type: DropTargetType
  id: string
}

/**
 * 命中放置目标。
 * excludeCommitId：正在被拖动的提交节点本身会跟随指针，必须跳过，否则会遮挡下方目标。
 */
export function hitTestDrop(x: number, y: number, excludeCommitId = ''): DropHit | null {
  const elements = document.elementsFromPoint(x, y)
  for (const el of elements) {
    const drop = (el as HTMLElement).dataset?.drop
    if (!drop) continue
    if (drop === 'trash') return { type: 'trash', id: '' }
    const id = (el as HTMLElement).dataset?.dropId ?? ''
    if (drop === 'commit') {
      if (id && id === excludeCommitId) continue
      return { type: 'commit', id }
    }
    if (drop === 'branch') return { type: 'branch', id }
    if (drop === 'tag') return { type: 'tag', id }
  }
  return null
}

/** 根据拖拽载荷 + 命中目标计算操作意图（供拖拽提示与落点解析共用） */
export function resolveDrop(
  kind: DragKind,
  id: string,
  hit: DropHit | null
): Intent | null {
  const repo = useRepoStore()
  const graph = repo.graph
  if (!graph || !hit) return null
  if (kind === 'branch') {
    if (hit.type === 'commit') return branchDropOnCommit(id, hit.id, graph)
    if (hit.type === 'branch') return branchDropOnBranch(id, hit.id, graph)
    if (hit.type === 'trash') return branchDropOnTrash(id, graph)
  }
  return null
}

export function useRefDrag() {
  const drag = useDragStore()
  const ops = useOpsStore()

  let raf = 0
  let lastEvent: PointerEvent | null = null

  function onMove(e: PointerEvent) {
    lastEvent = e
    if (raf) return
    raf = requestAnimationFrame(() => {
      raf = 0
      if (!lastEvent) return
      drag.move(lastEvent.clientX, lastEvent.clientY)
      const hit = hitTestDrop(lastEvent.clientX, lastEvent.clientY)
      const intent = resolveDrop(drag.state.kind, drag.state.id, hit)
      if (!hit) {
        drag.clearHover()
      } else if (intent) {
        drag.setHover(hit.type, hit.id, intent.valid, intent.hint)
      } else {
        drag.setHover(hit.type, hit.id, false, '此处不支持该操作')
      }
    })
  }

  function onUp(e: PointerEvent) {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    if (raf) {
      cancelAnimationFrame(raf)
      raf = 0
    }
    const kind = drag.state.kind
    const id = drag.state.id
    const hit = hitTestDrop(e.clientX, e.clientY)
    const intent = resolveDrop(kind, id, hit)
    drag.end()
    if (intent && intent.request) {
      void ops.requestPlan(intent.request)
    }
  }

  function startRefDrag(kind: DragKind, id: string, event: PointerEvent) {
    event.preventDefault()
    event.stopPropagation()
    drag.start({ kind, id, label: id, x: event.clientX, y: event.clientY })
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
  }

  return { startRefDrag }
}

import { ref } from 'vue'
import { defineStore } from 'pinia'

export type DragKind = 'commit' | 'branch' | 'tag' | 'edge' | 'none'
export type DropTargetType = 'commit' | 'branch' | 'tag' | 'trash' | 'none'

export interface DragState {
  kind: DragKind
  /** 拖动的主体标识（commit hash / branch name / tag name / edge id） */
  id: string
  label: string
  /** 附带信息，例如多选时的提交集合 */
  hashes: string[]
  x: number
  y: number
  active: boolean
  hoverType: DropTargetType
  hoverId: string
  /** 悬停目标是否允许放置（由解释器判定） */
  hoverValid: boolean
  hoverHint: string
}

function empty(): DragState {
  return {
    kind: 'none',
    id: '',
    label: '',
    hashes: [],
    x: 0,
    y: 0,
    active: false,
    hoverType: 'none',
    hoverId: '',
    hoverValid: false,
    hoverHint: ''
  }
}

export const useDragStore = defineStore('drag', () => {
  const state = ref<DragState>(empty())

  function start(payload: {
    kind: DragKind
    id: string
    label: string
    hashes?: string[]
    x: number
    y: number
  }) {
    state.value = {
      ...empty(),
      kind: payload.kind,
      id: payload.id,
      label: payload.label,
      hashes: payload.hashes ?? [],
      x: payload.x,
      y: payload.y,
      active: true
    }
  }

  function move(x: number, y: number) {
    state.value.x = x
    state.value.y = y
  }

  function setHover(
    hoverType: DropTargetType,
    hoverId: string,
    valid: boolean,
    hint: string
  ) {
    state.value.hoverType = hoverType
    state.value.hoverId = hoverId
    state.value.hoverValid = valid
    state.value.hoverHint = hint
  }

  function clearHover() {
    state.value.hoverType = 'none'
    state.value.hoverId = ''
    state.value.hoverValid = false
    state.value.hoverHint = ''
  }

  function end() {
    state.value = empty()
  }

  return { state, start, move, setHover, clearHover, end }
})

/** 画布对外暴露的操作入口，由 GraphCanvas 挂载时注册实现 */
export interface CanvasApi {
  zoomIn: () => void
  zoomOut: () => void
  fitView: () => void
  autoLayout: () => Promise<void>
  focusNode: (hash: string) => void
  resetPositions: () => Promise<void>
}

export const canvasApi: CanvasApi = {
  zoomIn: () => {},
  zoomOut: () => {},
  fitView: () => {},
  autoLayout: async () => {},
  focusNode: () => {},
  resetPositions: async () => {}
}

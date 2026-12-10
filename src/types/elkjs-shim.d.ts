declare module 'elkjs/lib/elk.bundled.js' {
  export interface ElkNode {
    id: string
    width?: number
    height?: number
    x?: number
    y?: number
    children?: ElkNode[]
    layoutOptions?: Record<string, string>
  }
  export interface ElkEdge {
    id: string
    sources: string[]
    targets: string[]
  }
  export interface ElkGraph extends ElkNode {
    edges?: ElkEdge[]
  }
  export default class ELK {
    constructor(options?: { workerFactory?: () => unknown })
    layout(graph: ElkGraph): Promise<ElkGraph>
  }
}

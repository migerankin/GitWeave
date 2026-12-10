/** 图形层：分支配色 */
const PALETTE = [
  '#3b7dd8',
  '#2fa88a',
  '#d98324',
  '#9b5cd6',
  '#d1526a',
  '#2f9ab8',
  '#8a9b2f',
  '#c25bb0'
]

export function colorForIndex(index: number): string {
  return PALETTE[Math.abs(index) % PALETTE.length]
}

export function colorForName(name: string): string {
  let hash = 0
  for (let i = 0; i < name.length; i += 1) {
    hash = (hash * 31 + name.charCodeAt(i)) % 100000
  }
  return colorForIndex(hash)
}

/**
 * 为每个 commit 推断"所属分支色"：从各分支尖端沿第一父链回溯，
 * 先到先得，保证同一分支的连线颜色一致。
 */
export function assignLaneColors(
  commits: { hash: string; parentHashes: string[]; isHead: boolean }[],
  refTips: { name: string; hash: string; isRemote: boolean }[]
): Map<string, string> {
  const colorMap = new Map<string, string>()
  const parentOf = new Map<string, string[]>()
  commits.forEach((c) => parentOf.set(c.hash, c.parentHashes))

  // 本地分支优先，其次远程分支，其次 HEAD
  const ordered = [...refTips].sort((a, b) => Number(a.isRemote) - Number(b.isRemote))
  ordered.forEach((tip, index) => {
    const color = colorForIndex(index)
    let cursor: string | undefined = tip.hash
    let guard = 0
    while (cursor && guard < 10000) {
      if (colorMap.has(cursor)) break
      colorMap.set(cursor, color)
      const parents = parentOf.get(cursor)
      cursor = parents && parents.length > 0 ? parents[0] : undefined
      guard += 1
    }
  })

  commits.forEach((c) => {
    if (!colorMap.has(c.hash)) colorMap.set(c.hash, '#8a8f99')
  })
  return colorMap
}

import { describe, expect, it } from 'vitest'

import { placeNewChildNear } from '../src/ui/harnessBoard/newChildPlacement'

describe('placeNewChildNear（新增下级节点就近落位）', () => {
  it('上级是分支点时，新节点落在正下方紧贴上级的位置', () => {
    const point = placeNewChildNear(
      { key: 'branch:p', kind: 'branch', cx: 300, cy: 200, w: 24, h: 24 },
      [{ key: 'branch:p', x: 288, y: 188, w: 24, h: 24 }],
      24
    )
    expect(point.x).toBe(300)
    // 24/2 + 34 + 12 = 58，中心距 58px，不再被自动布局甩到几百像素外
    expect(point.y).toBe(258)
  })

  it('正下方被别的节点占了就换右侧，仍然紧挨上级且不重叠', () => {
    const blocker = { key: 'house:b', x: 240, y: 240, w: 120, h: 120 }
    const point = placeNewChildNear(
      { key: 'house:a', kind: 'connector', cx: 300, cy: 200, w: 160, h: 80 },
      [blocker],
      24
    )
    expect(point.x).toBeGreaterThan(380)
    expect(point.y).toBe(200)
    // 新节点矩形与占位节点矩形没有交叠
    const left = point.x - 12
    const right = point.x + 12
    const overlapsBlock = right > blocker.x && left < blocker.x + blocker.w
    expect(overlapsBlock).toBe(false)
  })
})

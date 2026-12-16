/**
 * 吊线下面的吊线：分支点再分支，任意深都要画出来。
 *
 * 以前只画到第二层，第三层的接插件在图上**静默消失** —— 数据在、图上看不到，这是最坏的一种
 * 错（人以为那条支路不存在）。这里钉三件事：
 * 1. 三层、四层都还在图上（接插件块真的被摆出来了）；
 * 2. 环的名字逐层串起来（`A1` → `A1.1`），能对着结构里那个分支点的名字看；
 * 3. 环挂在母件外缘，不是挂在主干上：母件本身也是吊线接插件时，一层比一层更远。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'

function conn(id: string, code: string, cavities: number): ConnectorRow {
  return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function node(id: string, kind: string, connector = '', name = ''): TreeNodeRow {
  return { id, kind, connector, name, coord: '' }
}

function segment(from: string, to: string, lengthMm: number | null): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '' }
}

/**
 * 主干：CN1 —800→ A —700→ B —900→ CN6（B 是主干最后一个分支点，末端接插件摆右端）
 * 吊线：A —250→ CN2 —60→ A1 —150→ CN3 —50→ A1.1 —140→ CN4
 *                              └—150→ CN5
 * 另一个分支点 B 挂一台 CN7，好让 A 不是最后一支（最后一支会被摆到主干右端）
 */
function source(): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 6),
    conn('c3', 'CN3', 4),
    conn('c4', 'CN4', 2),
    conn('c5', 'CN5', 2),
    conn('c6', 'CN6', 4),
    conn('c7', 'CN7', 2)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('na1', '分支点', '', '分支点 A1'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('na11', '分支点', '', '分支点 A1.1'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('n5', '接插件', 'c5', 'HX.CN5'),
    node('nb', '分支点', '', '分支点 B'),
    node('n7', '接插件', 'c7', 'HX.CN7'),
    node('n6', '接插件', 'c6', 'HX.CN6')
  ]
  const segments = [
    segment('n1', 'na', 800),
    segment('na', 'nb', 700),
    segment('nb', 'n6', 900),
    segment('na', 'n2', 250),
    segment('n2', 'na1', 60),
    segment('na1', 'n3', 150),
    segment('n3', 'na11', 50),
    segment('na11', 'n4', 140),
    segment('na1', 'n5', 150),
    segment('nb', 'n7', 220)
  ]
  return {
    connectors,
    pins: [],
    wires: [],
    tree: { nodes, segments, problems: [] }
  }
}

describe('吊线再分支', () => {
  it('第三层的接插件在图上真的有块', () => {
    const board = buildBoard(source(), { kind: 'all' })
    const codes = board.houses.map((item) => item.code)
    expect(codes).toContain('CN2')
    expect(codes).toContain('CN3')
    expect(codes).toContain('CN4')
  })

  it('每一层的环都在，名字逐层串起来', () => {
    const board = buildBoard(source(), { kind: 'all' })
    const labels = board.sideBranches.map((item) => item.label)
    expect(labels).toContain('A1')
    expect(labels).toContain('A1.1')
  })

  it('环挂在母件外缘，一层比一层远', () => {
    const board = buildBoard(source(), { kind: 'all' })
    const first = board.sideBranches.find((item) => item.label === 'A1')
    const second = board.sideBranches.find((item) => item.label === 'A1.1')
    expect(first).toBeDefined()
    expect(second).toBeDefined()
    // A1 挂在 CN2 上，A1.1 又挂在 CN3 上 —— 母件不是主干上的接插件，环也跟着往外走
    expect(first!.parent).toBe('c2')
    expect(second!.parent).toBe('c3')
    expect(second!.y).not.toBe(first!.y)
  })
})

/**
 * 一个分支点、同一侧挂两台：**出口只有一个**。
 *
 * 两台护套要让开（否则叠成一条竖线），但线都从分支点那一点分出去。以前第二台
 * 的竖线直接落在「让开以后」的主干位置上，图上看起来像主干中间凭空长出一条线，
 * 和那个分支点毫无关系 —— HX-0101 的分支点 C 就是坏在这上面。
 */
function twoDown(): BoardSource {
  const connectors = [conn('c1', 'CN1', 4), conn('c2', 'CN2', 6), conn('c3', 'CN3', 2), conn('c4', 'CN4', 4)]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('nc', '分支点', '', '分支点 C'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('nb', '分支点', '', '分支点 B'),
    node('n4', '接插件', 'c4', 'HX.CN4')
  ]
  const segments: TreeSegmentRow[] = [
    segment('n1', 'nc', 400),
    segment('nc', 'nb', 300),
    segment('nb', 'n4', 200),
    // 同一个点、同一侧（都朝下）的两台
    { ...segment('nc', 'n2', 250), dir: '下' },
    { ...segment('nc', 'n3', 250), dir: '下' }
  ]
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}

/**
 * 吊线长度必须是**比例**，不是「统一兜底到某个长度」。
 *
 * `hx-0101` 里 CN3 的段是 200mm、CN2 是 350mm、CN4 是 750mm，以前三者都被
 * `max(mm × 0.6, 260)` 兜成同一个 260px —— 图上完全看不出「这束多长」，
 * 而这正是线束总图最该表达的信息。有线的孔才量得出来，所以每台给一根线。
 */
function threeDrops(): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 2),
    conn('c3', 'CN3', 2),
    conn('c4', 'CN4', 2)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('nb', '分支点', '', '分支点 B')
  ]
  const segments: TreeSegmentRow[] = [
    segment('n1', 'na', 800),
    segment('na', 'nb', 600),
    { ...segment('na', 'n2', 200), dir: '上' },
    { ...segment('na', 'n3', 350), dir: '下' },
    { ...segment('na', 'n4', 750), dir: '下' }
  ]
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}

describe('吊线长度按段长等比', () => {
  it('200 / 350 / 750 三段画出来是三档长度，不再是同一个数', () => {
    const board = buildBoard(threeDrops(), { kind: 'all' })
    const lengthOf = (code: string): number => {
      const house = board.houses.find((item) => item.code === code)!
      return Math.abs(house.drop!.y2 - house.drop!.y1)
    }
    const short = lengthOf('CN2')
    const mid = lengthOf('CN3')
    const long = lengthOf('CN4')
    expect(short).toBeLessThan(mid)
    expect(mid).toBeLessThan(long)
    // 750 : 350 ≈ 2.14（不是兜底之后的那种 1 : 1）
    expect(long / mid).toBeGreaterThan(1.9)
  })
})

/** 一个分支点、同一侧三台：钉「中 / 右 / 左」对称，不是从左往右斜排。 */
function threeDown(): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 4),
    conn('c3', 'CN3', 4),
    conn('c4', 'CN4', 4),
    conn('c5', 'CN5', 4)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('nc', '分支点', '', '分支点 C'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('nb', '分支点', '', '分支点 B'),
    node('n5', '接插件', 'c5', 'HX.CN5')
  ]
  const segments: TreeSegmentRow[] = [
    segment('n1', 'nc', 400),
    segment('nc', 'nb', 300),
    segment('nb', 'n5', 200),
    { ...segment('nc', 'n2', 250), dir: '下' },
    { ...segment('nc', 'n3', 250), dir: '下' },
    { ...segment('nc', 'n4', 250), dir: '下' }
  ]
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}

/**
 * 相邻两个分支点的吊件会撞：A 下三台铺到 B 的吊件跟前。
 *
 * 同一个点内部靠游标排一排就够了，跨分支点以前**没有任何检查** —— 数据一变
 * （哪段从 300 改成 900、或者中间插一台宽的），后画的那台护套就盖在前一台身上。
 * 现在的做法是：算出这台护套的矩形，撞了就挪到被撞那台的右边缘 + `SIDE_GAP`。
 */
function crowded(): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 6),
    conn('c3', 'CN3', 6),
    conn('c4', 'CN4', 6),
    conn('c5', 'CN5', 6)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('nb', '分支点', '', '分支点 B'),
    node('n5', '接插件', 'c5', 'HX.CN5')
  ]
  const segments: TreeSegmentRow[] = [
    segment('n1', 'na', 200),
    segment('na', 'nb', 400),
    { ...segment('na', 'n2', 300), dir: '下' },
    { ...segment('na', 'n3', 300), dir: '下' },
    { ...segment('na', 'n4', 300), dir: '下' },
    { ...segment('nb', 'n5', 300), dir: '下' }
  ]
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}

/**
 * 段长字不许叠：相邻两段太短时，后一个挪到上一层。
 *
 * 字是居中画在主干上方的，只有一档高度。段短到字宽以下（30mm 只画 18px）
 * 时，两个数字直接糊在一起 —— 数字糊了比不写更糟：人会把「3|0」读成别的长度。
 */
function tightLabels(): BoardSource {
  const connectors = [conn('c1', 'CN1', 2), conn('c2', 'CN2', 2)]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('nb', '分支点', '', '分支点 B'),
    node('n2', '接插件', 'c2', 'HX.CN2')
  ]
  const segments: TreeSegmentRow[] = [
    segment('n1', 'na', 30),
    segment('na', 'nb', 30),
    segment('nb', 'n2', 30)
  ]
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}

describe('段长字错层', () => {
  it('连着一串短段时，字分到两层，不再全挤在同一条线上', () => {
    const board = buildBoard(tightLabels(), { kind: 'all' })
    const rows = board.segments.filter((item) => item.text !== '')
    expect(rows.length).toBeGreaterThanOrEqual(2)
    const levels = new Set(rows.map((item) => item.y))
    expect(levels.size).toBeGreaterThan(1)
    // 同一层的字横向不许相交
    const clash: string[] = []
    for (let i = 0; i < rows.length; i += 1) {
      for (let j = i + 1; j < rows.length; j += 1) {
        if (rows[i].y !== rows[j].y) continue
        const a = rows[i].x
        const b = rows[j].x
        if (Math.abs(a - b) < (rows[i].text.length + rows[j].text.length) * 2.7) {
          clash.push(`${rows[i].text}@${a}/${rows[j].text}@${b}`)
        }
      }
    }
    expect(clash).toEqual([])
  })
})

describe('跨分支点的吊件避让', () => {
  it('后摆的那台让到前一登记护套的右边，间隙仍是 SIDE_GAP', () => {
    const board = buildBoard(crowded(), { kind: 'all' })
    const last = board.houses.find((item) => item.code === 'CN4')!
    const next = board.houses.find((item) => item.code === 'CN5')!
    // 两台都在主干下方、同一档深度 —— 横向必须真的让开
    expect(next.y).toBeCloseTo(last.y, 0)
    expect(next.x).toBeGreaterThanOrEqual(last.x + last.w + 45)
    // 让开之后它必须有一条横线接回自己的分支点，不许在主干上凭空出现
    expect(next.feed).not.toBeNull()
    expect(next.feed!.x1).toBeLessThan(next.x)
  })

  it('三台并排 + 第四台撞上来：四个护套两两不相交', () => {
    const board = buildBoard(crowded(), { kind: 'all' })
    const boxes = board.houses.map((house) => ({
      code: house.code,
      x1: house.x,
      x2: house.x + house.w,
      y1: house.y,
      y2: house.y + house.h
    }))
    const hit: string[] = []
    for (let i = 0; i < boxes.length; i += 1) {
      for (let j = i + 1; j < boxes.length; j += 1) {
        const a = boxes[i]
        const b = boxes[j]
        if (a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2) {
          hit.push(`${a.code}/${b.code}`)
        }
      }
    }
    expect(hit).toEqual([])
  })
})

describe('同一分支点分出两条（同侧）', () => {
  it('两台对称分居分支点两侧，各有一条横线接回分支点', () => {
    const board = buildBoard(twoDown(), { kind: 'all' })
    const cn2 = board.houses.find((item) => item.code === 'CN2')!
    const cn3 = board.houses.find((item) => item.code === 'CN3')!
    expect(cn2.drop).not.toBeNull()
    expect(cn3.drop).not.toBeNull()

    // 两台都不在分支点正下方（正中留空才叫对称），所以两条都要横线
    expect(cn2.feed).not.toBeNull()
    expect(cn3.feed).not.toBeNull()
    // 两条横线的起点是同一个点：分支点那个出口
    expect(cn2.feed!.x1).toBeCloseTo(cn3.feed!.x1, 1)
    // 一右一左
    expect(cn2.drop!.x).toBeGreaterThan(cn2.feed!.x1)
    expect(cn3.drop!.x).toBeLessThan(cn3.feed!.x1)
    // 横线两端同高，终点就是自己那条竖线的 x
    expect(cn2.feed!.y1).toBeCloseTo(cn2.feed!.y2, 1)
    expect(cn2.feed!.x2).toBeCloseTo(cn2.drop!.x, 1)
    expect(cn3.feed!.x2).toBeCloseTo(cn3.drop!.x, 1)
  })

  it('两台都不重叠，横线拉在基线外侧而不是压在主干上', () => {
    const board = buildBoard(twoDown(), { kind: 'all' })
    const cn2 = board.houses.find((item) => item.code === 'CN2')!
    const cn3 = board.houses.find((item) => item.code === 'CN3')!
    // 左台整体在右台左边，中间不叠
    expect(cn3.x + cn3.w).toBeLessThan(cn2.x)
    // 横线不能在主干那条线上：否则和主干重合，等于没画
    expect(cn3.feed!.y1).not.toBeCloseTo(board.trunk.y, 1)
    // 两台的竖线都从横线那儿起，不再一路落到主干
    expect(cn3.drop!.y2).toBeCloseTo(cn3.feed!.y1, 1)
    expect(cn2.drop!.y2).toBeCloseTo(cn2.feed!.y1, 1)
  })

  it('偶数台没有正中那台时，分支点到横线之间补一小段竖线（不然看着像断开）', () => {
    const board = buildBoard(twoDown(), { kind: 'all' })
    const cn2 = board.houses.find((item) => item.code === 'CN2')!
    const cn3 = board.houses.find((item) => item.code === 'CN3')!
    // 两条横线都在基线外 FEED_GAP，中间这 30 必须有人画
    expect(cn2.feed!.y1).not.toBeCloseTo(cn2.baseY, 1)
    const stem = board.stems.find((item) => Math.abs(item.x1 - cn2.feed!.x1) < 0.5)
    expect(stem, '同一个分支点应该有一条出口竖段').toBeTruthy()
    // 一头在基线（分支点），一头接在横线上
    expect(stem!.y1).toBeCloseTo(cn2.baseY, 1)
    expect(stem!.y2).toBeCloseTo(cn2.feed!.y1, 1)
    // 一左一右两条横线共用这一条出口，不许画两条叠在一起
    expect(board.stems.filter((item) => Math.abs(item.x1 - cn2.feed!.x1) < 0.5)).toHaveLength(1)
    expect(cn3.feed!.x1).toBeCloseTo(cn2.feed!.x1, 1)
  })

  it('三台时有正中那台、它的竖线已经盖住这段，不重复补', () => {
    const board = buildBoard(threeDown(), { kind: 'all' })
    const hub = board.branches.find((item) => item.name.includes('C'))!
    expect(board.stems.filter((item) => Math.abs(item.x1 - hub.x) < 0.5)).toHaveLength(0)
  })

  it('三台是「中 / 右 / 左」，不是从左往右斜排', () => {
    const board = buildBoard(threeDown(), { kind: 'all' })
    const hub = board.branches.find((item) => item.name.includes('C'))!
    const boxes = ['CN2', 'CN3', 'CN4'].map((code) => {
      const house = board.houses.find((item) => item.code === code)!
      return { code, mid: house.x + house.w / 2, top: house.y }
    })
    // 三台同一个高度档：并排吊着
    expect(boxes[1].top).toBeCloseTo(boxes[0].top, 0)
    expect(boxes[2].top).toBeCloseTo(boxes[0].top, 0)
    // 中间一台压在分支点上，另外两台一右一左（对称）
    const below = boxes.filter((item) => Math.abs(item.mid - hub.x) < 1)
    expect(below.length).toBe(1)
    const right = boxes.filter((item) => item.mid > hub.x + 1)
    const left = boxes.filter((item) => item.mid < hub.x - 1)
    expect(right.length).toBe(1)
    expect(left.length).toBe(1)
    // 左右离中心的距离不必分毫不差（护套宽度不同），但必须在同一量级
    const dr = Math.abs(right[0].mid - hub.x)
    const dl = Math.abs(left[0].mid - hub.x)
    expect(Math.max(dr, dl) / Math.min(dr, dl)).toBeLessThan(1.8)
  })
})

/**
 * 电源分配 / 接地工作台的纯函数：
 * 本地重算（改额定 / 上游边改边变）、提示条生成、搜索匹配、新盒体的本地键。
 */
import { describe, expect, it } from 'vitest'

import type {
  BoxRow,
  FuseRow,
  FuseUseRow,
  GroundRow,
  GroundUseRow,
  PinUseRow
} from '../src/api/harness'
import {
  NO_BOX,
  UNSAVED_BOX_PREFIX,
  boxFilterKey,
  fuseMatches,
  groundMatches,
  localFuseChain,
  localFuseUse,
  workbenchAlerts
} from '../src/ui/powerWorkbench'

function fuse(over: Partial<FuseRow> = {}): FuseRow {
  return {
    id: 'f-0001',
    code: 'F01',
    ratingMa: 10000,
    kind: '片式',
    upstream: 'BAT',
    place: 'IP-1',
    remark: '',
    ...over
  }
}

function ground(over: Partial<GroundRow> = {}): GroundRow {
  return {
    id: 'gp-0001',
    code: 'G1',
    place: '左前轮罩',
    kind: '车身搭铁',
    mount: '螺栓搭铁',
    remark: '',
    ...over
  }
}

function pin(over: Partial<PinUseRow> = {}): PinUseRow {
  return {
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    connectorId: 'c-0001',
    connectorCode: 'HX-0101.C01',
    pin: '1',
    signal: 'KL30',
    desc: '升降开关电源',
    kind: '电源',
    currentMa: 6000,
    title: 'HX-0101.C01 的 1 号孔 KL30',
    ...over
  }
}

describe('localFuseUse / localFuseChain', () => {
  it('改额定立刻改变 overload，但成员与负载仍用后端汇总', () => {
    const f1 = fuse()
    const base: FuseUseRow = {
      fuse: f1,
      members: [pin()],
      loadMa: 12000,
      chain: ['F01', '常电 BAT'],
      sourceText: '常电 BAT',
      overload: true
    }
    const local = localFuseUse([f1], f1, base)
    expect(local.loadMa).toBe(12000)
    expect(local.members).toHaveLength(1)
    expect(local.overload).toBe(true)

    // 把额定调到 15 A（还没保存）→ 立刻不算超载
    f1.ratingMa = 15000
    const fixed = localFuseUse([f1], f1, base)
    expect(fixed.overload).toBe(false)
  })

  it('上游链在本地跟着改，认 id 也认编号，成环会停下', () => {
    const f1 = fuse()
    const f2 = fuse({ id: 'f-0002', code: 'F02', upstream: 'f-0001', ratingMa: 5000 })
    expect(localFuseChain([f1, f2], f2)).toEqual(['F02', 'F01', '常电 BAT'])

    // 改上游成另一个保险丝的编号（F01）也认
    f2.upstream = 'F01'
    expect(localFuseChain([f1, f2], f2)).toEqual(['F02', 'F01', '常电 BAT'])

    // 成环：F01 → F02 → F01
    f1.upstream = 'f-0002'
    const chain = localFuseChain([f1, f2], f1)
    expect(chain[0]).toBe('F01')
    expect(chain[1]).toBe('F02')
    expect(chain[2]).toContain('成环')
  })

  it('新行没有 id、没有后端汇总，按 0 个孔 / 0 负载处理', () => {
    const row = fuse({ id: '', code: 'F02', ratingMa: 5000, upstream: 'BAT' })
    const local = localFuseUse([row], row, null)
    expect(local.members).toEqual([])
    expect(local.loadMa).toBe(0)
    expect(local.overload).toBe(false)
    expect(local.chain).toEqual(['F02', '常电 BAT'])
  })
})

describe('workbenchAlerts', () => {
  it('按本地行生成提示：超载 / 未挂孔 / 接地容量 / 空挂的孔', () => {
    const f1 = fuse()
    const g1 = ground()
    const g2 = ground({ id: 'gp-0002', code: 'G2' })
    const baseFuses: FuseUseRow[] = [
      {
        fuse: f1,
        members: [pin()],
        loadMa: 12000,
        chain: ['F01', '常电 BAT'],
        sourceText: '常电 BAT',
        overload: true
      }
    ]
    // 螺栓搭铁上限 6 根，这里压 7 根（跨 7 条线束）
    const many = Array.from({ length: 7 }, (_, index) =>
      pin({ harnessId: `h-${index}`, harnessCode: `HX-0${index}`, pin: String(index + 1) })
    )
    const baseGrounds: GroundUseRow[] = [
      { ground: g1, members: many },
      { ground: g2, members: [] }
    ]

    const alerts = workbenchAlerts([f1], [g1, g2], baseFuses, baseGrounds, 2, 1)
    const texts = alerts.map((item) => item.text)
    expect(texts.some((text) => text.includes('超过额定 10 A'))).toBe(true)
    expect(texts.some((text) => text.includes('G1 压了 7 根线'))).toBe(true)
    expect(texts.some((text) => text.includes('G2 还没接孔'))).toBe(true)
    expect(texts.some((text) => text.includes('2 个电源孔'))).toBe(true)
    expect(texts.some((text) => text.includes('1 个接地孔'))).toBe(true)
    // 点提示能跳到对应行
    const over = alerts.find((item) => item.text.includes('超过额定'))
    expect(over).toMatchObject({ tone: 'danger', kind: 'fuse', index: 0 })
  })

  it('改掉上游后本地提示里立刻出现「没写上游」', () => {
    const f1 = fuse({ upstream: '' })
    const alerts = workbenchAlerts([f1], [], [], [], 0, 0)
    expect(alerts.some((item) => item.text.includes('没写上游'))).toBe(true)
  })

  it('同盒槽位重复会立刻标红，换到不同盒子的同一槽位不冲突', () => {
    const box: BoxRow = { id: 'box-0001', code: 'FB-1', name: '前舱盒', supply: 'BAT', remark: '' }
    const other: BoxRow = { id: 'box-0002', code: 'FB-2', name: '后舱盒', supply: 'BAT', remark: '' }
    const f1 = fuse({ id: 'f1', code: 'F01', boxId: 'box-0001', slot: '2', upstream: 'BAT' })
    const f2 = fuse({ id: 'f2', code: 'F02', boxId: 'box-0001', slot: ' 2 ', upstream: 'BAT' })
    const alerts = workbenchAlerts([f1, f2], [], [], [], 0, 0, [box, other])
    const dup = alerts.find((item) => item.text.includes('槽位 2 重复'))
    expect(dup).toMatchObject({ tone: 'danger', kind: 'fuse' })
    // 一条挪去另一只盒子的同一个槽位号就合法
    const moved = { ...f2, boxId: 'box-0002' }
    expect(workbenchAlerts([f1, moved], [], [], [], 0, 0, [box, other]).some((item) => item.text.includes('槽位 2 重复'))).toBe(false)
  })
})

describe('搜索与配电盒本地键', () => {
  it('保险丝按编号 / 位置 / 配电盒 / 成员都能搜', () => {
    const f1 = fuse()
    const box: BoxRow = { id: 'box-0001', code: 'IP-1', name: '仪表板保险丝盒', supply: 'BAT', remark: '' }
    const use = localFuseUse([f1], f1, null)
    expect(fuseMatches(f1, use, box, 'F01')).toBe(true)
    expect(fuseMatches(f1, use, box, '仪表板')).toBe(true)
    expect(fuseMatches(f1, use, box, 'IP-1')).toBe(true)
    expect(fuseMatches(f1, use, box, '不存在')).toBe(false)
    // 无查询词时不过滤
    expect(fuseMatches(f1, use, box, '   ')).toBe(true)
  })

  it('接地点按位置 / 固定形式 / 成员搜', () => {
    const g1 = ground()
    expect(groundMatches(g1, [pin()], '轮罩')).toBe(true)
    expect(groundMatches(g1, [pin()], '螺栓')).toBe(true)
    expect(groundMatches(g1, [pin()], 'HX-0101.C01')).toBe(true)
    expect(groundMatches(g1, [pin()], 'G9')).toBe(false)
  })

  it('未保存的盒体用不会撞上真实 id 的本地键', () => {
    const saved: BoxRow = { id: 'box-0001', code: 'IP-1', name: '', supply: 'BAT', remark: '' }
    const draft: BoxRow = { id: '', code: 'IP-2', name: '', supply: 'BAT', remark: '' }
    expect(boxFilterKey(saved, 0)).toBe('box-0001')
    expect(boxFilterKey(draft, 3)).toBe(`${UNSAVED_BOX_PREFIX}3`)
    expect(NO_BOX).not.toBe('')
  })
})
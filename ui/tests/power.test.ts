import { describe, expect, it } from 'vitest'

import type { FuseRow, FuseUseRow, GroundRow, PinUseRow } from '../src/api/harness'
import {
  ampText,
  chainText,
  duplicateCodes,
  emptyFuse,
  emptyGround,
  findFuse,
  findGround,
  fuseTitle,
  groundCapacity,
  groundSummary,
  groundTitle,
  harnessCount,
  loadText,
  memberText,
  nextFuseCode,
  nextGroundCode,
  overloadTone,
  parseAmp,
  resolveFeedUpstream,
  sourceOptions,
  sourceText
} from '../src/ui/power'

function fuse(over: Partial<FuseRow> = {}): FuseRow {
  return {
    id: 'f-0001',
    code: 'F01',
    ratingMa: 15000,
    kind: '片式',
    upstream: 'BAT',
    place: '',
    remark: '',
    ...over
  }
}

function ground(over: Partial<GroundRow> = {}): GroundRow {
  const base: GroundRow = {
    id: 'gp-0001',
    code: 'G1',
    place: '左前轮罩螺柱',
    kind: '车身搭铁',
    mount: '螺栓搭铁',
    remark: ''
  }
  // `mount` 单独兜一道：`...over` 里的 optional 会把它摊成 `string | undefined`，
  // 而 `GroundRow.mount` 是必填的字符串
  return { ...base, ...over, mount: over.mount ?? base.mount }
}

function use(over: Partial<PinUseRow> = {}): PinUseRow {
  return {
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    connectorId: 'c-0001',
    connectorCode: 'HX-0101.C01',
    pin: '1',
    signal: 'KL30',
    desc: '',
    kind: '电源',
    currentMa: 6000,
    title: 'HX-0101.C01 的 1 号孔 KL30',
    ...over
  }
}

describe('编号', () => {
  it('按最大值数，不按条数', () => {
    // 删掉 F02 再新建，不该又生出 F02（盒子上已经印着这个号了）
    expect(nextFuseCode([fuse(), fuse({ id: 'f-0003', code: 'F05' })])).toBe('F06')
    expect(nextGroundCode([ground(), ground({ id: 'gp-0002', code: 'G7' })])).toBe('G8')
  })

  it('空表从 1 开始，保险丝补零', () => {
    expect(nextFuseCode([])).toBe('F01')
    expect(nextGroundCode([])).toBe('G1')
  })

  it('认不出的编号不参与取最大值', () => {
    expect(nextFuseCode([fuse({ code: 'MAIN' })])).toBe('F01')
  })

  it('新建的行带默认值', () => {
    const row = emptyFuse([])
    expect(row.id).toBe('')
    expect(row.code).toBe('F01')
    // 上游默认常电：现场九成是常电，少一次点击
    expect(row.upstream).toBe('BAT')
    expect(row.ratingMa).toBeNull()
    expect(emptyGround([]).code).toBe('G1')
  })
})

describe('查找与写法', () => {
  it('先认 id 再认编号，大小写不敏感', () => {
    const fuses = [fuse()]
    expect(findFuse(fuses, 'f-0001')?.code).toBe('F01')
    // 孔位表里人照着盒子手填过 F01，不能因为改成 id 引用就全变成「不存在」
    expect(findFuse(fuses, 'f01')?.code).toBe('F01')
    expect(findFuse(fuses, 'F99')).toBeNull()
    expect(findFuse(fuses, '')).toBeNull()
  })

  it('接地点同理', () => {
    expect(findGround([ground()], 'g1')?.code).toBe('G1')
    expect(findGround([ground()], 'G9')).toBeNull()
  })

  it('没编号就退回 id，不能显示成空白', () => {
    expect(fuseTitle(fuse({ code: '  ' }))).toBe('f-0001')
    expect(groundTitle(ground({ code: '' }))).toBe('gp-0001')
  })

  it('上游说人话', () => {
    const fuses = [fuse(), fuse({ id: 'f-0002', code: 'F02' })]
    expect(sourceText('BAT', fuses)).toBe('常电 BAT')
    expect(sourceText('ig', fuses)).toBe('点火 IG')
    expect(sourceText('acc', fuses)).toBe('附件 ACC')
    expect(sourceText('f-0001', fuses)).toBe('上游 F01')
    expect(sourceText('F02', fuses)).toBe('上游 F02')
    expect(sourceText('', fuses)).toBe('未填')
    // 指到不存在的保险丝：原样显示，把证据留着
    expect(sourceText('F99', fuses)).toBe('F99')
  })

  it('链路连成一串', () => {
    expect(chainText(['F02', 'F01', '常电 BAT'])).toBe('F02 → F01 → 常电 BAT')
    expect(chainText([])).toBe('—')
  })
})

describe('电流', () => {
  it('mA 存、A 显示', () => {
    expect(ampText(15000)).toBe('15 A')
    expect(ampText(500)).toBe('0.5 A')
    // 没填和 0 A 是两件事
    expect(ampText(null)).toBe('未填')
    expect(ampText(0)).toBe('0 A')
  })

  it('输入框的 A 转回 mA，空串给 null', () => {
    expect(parseAmp('15')).toBe(15000)
    expect(parseAmp('0.5')).toBe(500)
    expect(parseAmp('')).toBeNull()
    expect(parseAmp('abc')).toBeNull()
    expect(parseAmp('-1')).toBeNull()
  })

  it('负载写法：已用 / 额定', () => {
    const row = { fuse: fuse(), loadMa: 12000 } as FuseUseRow
    expect(loadText(row)).toBe('12 A / 15 A')
  })

  it('超额定才红，没填额定不算超', () => {
    expect(overloadTone({ fuse: fuse(), loadMa: 12000 } as FuseUseRow)).toBe('ok')
    expect(
      overloadTone({ fuse: fuse({ ratingMa: 10000 }), loadMa: 12000 } as FuseUseRow)
    ).toBe('warn')
    expect(
      overloadTone({ fuse: fuse({ ratingMa: null }), loadMa: 99000 } as FuseUseRow)
    ).toBe('ok')
  })
})

describe('成员', () => {
  it('只列前几个，剩下的说个数', () => {
    expect(memberText([])).toBe('还没挂孔')
    expect(memberText([use()])).toBe('HX-0101.C01 的 1 号孔 KL30')
    const many = [use(), use({ pin: '2' }), use({ pin: '3' }), use({ pin: '4' })]
    expect(memberText(many)).toContain('共 4 个')
  })

  it('跨了几条线束：同一束只算一次', () => {
    expect(harnessCount([use(), use({ pin: '2' })])).toBe(1)
    expect(
      harnessCount([use(), use({ harnessId: 'h-0002', harnessCode: 'HX-0102' })])
    ).toBe(2)
  })

  it('接地点汇总', () => {
    expect(groundSummary([])).toBe('还没接孔')
    expect(
      groundSummary([use(), use({ harnessId: 'h-0002' }), use({ pin: '2' })])
    ).toBe('3 根线（2 条线束）')
  })
})

describe('重复编号', () => {
  it('大小写不同也算重复，且每个都算', () => {
    // 只标后一个，人会以为前一个是对的
    expect(duplicateCodes(['F01', 'f01', 'F02'])).toEqual(['f01', 'f01'])
    expect(duplicateCodes(['F01', 'F02'])).toEqual([])
    // 空编号不算重复（它有自己的报错）
    expect(duplicateCodes(['', ''])).toEqual([])
  })
})

describe('上游下拉', () => {
  it('不给自己', () => {
    const fuses = [fuse(), fuse({ id: 'f-0002', code: 'F02' })]
    const options = sourceOptions(fuses, 'f-0001').map(fuseTitle)
    expect(options).toEqual(['F02'])
  })
})

describe('搭铁点的固定形式（§49）', () => {
  it('能叠几根按形式分档，不是一刀切 6 根', () => {
    expect(groundCapacity('螺栓搭铁')).toBe(6)
    expect(groundCapacity('螺纹孔搭铁')).toBe(3)
    expect(groundCapacity('穿孔螺栓搭铁')).toBe(2)
    expect(groundCapacity('快插搭铁')).toBe(2)
    expect(groundCapacity('接地夹')).toBe(1)
    expect(groundCapacity('编织带')).toBe(2)
  })

  it('没填 / 认不出来的形式按螺栓搭铁判', () => {
    // 宁可少报：因为一个字段空着就把所有螺栓报成拥挤，人会直接关掉这条规则
    expect(groundCapacity('')).toBe(6)
    expect(groundCapacity('   ')).toBe(6)
    expect(groundCapacity('焊在管子上的')).toBe(6)
  })

  it('新加一个接地点默认是螺栓搭铁', () => {
    expect(emptyGround([]).mount).toBe('螺栓搭铁')
  })
})

describe('馈电上游显示', () => {
  const boxes = [
    { id: 'b-1', code: 'FB-1' },
    { id: 'b-2', code: 'FB-2' }
  ]
  const fuses = [fuse({ id: 'f-1', code: 'F01', boxId: 'b-1' })]

  it('常量、保险丝、盒体和未知来源各自给出可读文案', () => {
    expect(resolveFeedUpstream('bat', boxes, fuses)).toMatchObject({
      kind: 'constant',
      label: '常电 BAT'
    })
    expect(resolveFeedUpstream('f-1', boxes, fuses)).toMatchObject({
      kind: 'fuse',
      label: '上游保险丝 F01（FB-1）',
      fuseId: 'f-1',
      fuseCode: 'F01',
      boxId: 'b-1',
      boxCode: 'FB-1'
    })
    expect(resolveFeedUpstream('fb-2', boxes, fuses)).toMatchObject({
      kind: 'box',
      label: '上游盒体 FB-2',
      boxId: 'b-2',
      boxCode: 'FB-2'
    })
    expect(resolveFeedUpstream('不在册', boxes, fuses)).toMatchObject({
      kind: 'unknown',
      label: '不在册'
    })
    expect(resolveFeedUpstream('', boxes, fuses)).toMatchObject({
      kind: 'unknown',
      label: '未填'
    })
  })
})

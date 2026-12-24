import { describe, expect, it } from 'vitest'

import type { Harness3DRead } from '../src/api/harness3d'
import {
  allOpen,
  defaultOpen,
  formatMm,
  harness3dLevelOf,
  harness3dNodes,
  harness3dPickValueFrom,
  harness3dValueFrom,
  harnessLevelName,
  harnessStats,
  levelLabel,
  pickSummary,
  statsText,
  visibleRows,
  withChecked,
  withHarness3dLevel,
  withHarness3dPick
} from '../src/ui/harness3d'
import { clampLevel, openToLevel } from '../src/ui/expandLevel'

const sample: Harness3DRead = {
  product: 'Harness.CATProduct',
  warnings: [],
  tree: [
    {
      level: 'geometricalBundle',
      partNumber: 'GB-01',
      name: 'Geometrical Bundle1',
      title: 'GB-01 Geometrical Bundle1',
      diameterMm: null,
      creationMode: null,
      bendRadiusMm: null,
      lengthMm: 150.5,
      flexibility: null,
      children: [
        {
          level: 'multiBranch',
          partNumber: 'MB-01',
          name: 'Multi-Branchable1',
          title: 'MB-01 Multi-Branchable1',
          diameterMm: null,
          creationMode: null,
          bendRadiusMm: null,
          lengthMm: 150.5,
          flexibility: null,
          children: [
            {
              level: 'branch',
              partNumber: '',
              name: 'Branchable1',
              title: 'Branchable1',
              diameterMm: null,
              creationMode: null,
              bendRadiusMm: null,
              lengthMm: 150.5,
              flexibility: null,
              children: [
                {
                  level: 'segment',
                  partNumber: '',
                  name: 'Bundle Segment1.1',
                  title: 'Bundle Segment1.1',
                  diameterMm: 8,
                  creationMode: 'Slack',
                  bendRadiusMm: 24,
                  lengthMm: 150.5,
                  flexibility: '3',
                  children: []
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}

describe('harness3d 块值', () => {
  it('读取结果转成中文块值并保留逐级汇总长度', () => {
    const value = harness3dValueFrom(sample, new Date('2026-12-23T10:00:00+08:00'))
    expect(value.产品).toBe('Harness.CATProduct')
    expect(value.已校对).toBe(false)
    expect(value.警告).toBeUndefined()
    const geo = value.结构?.[0]
    expect(geo?.层级).toBe('几何线束')
    expect(geo?.标题).toBe('GB-01 Geometrical Bundle1')
    expect(geo?.直径).toBe('')
    expect(geo?.长度).toBe('150.5 mm')
    const seg = geo?.子项?.[0]?.子项?.[0]?.子项?.[0]
    expect(seg?.层级).toBe('束段')
    expect(seg?.直径).toBe('8 mm')
    expect(seg?.创造模式).toBe('Slack')
    expect(seg?.弯曲半径).toBe('24 mm')
    expect(seg?.灵活度).toBe('3')
  })

  it('警告为空 / 有内容都正确落值', () => {
    const clean = harness3dValueFrom(sample)
    expect(clean.警告).toBeUndefined()
    const warned = harness3dValueFrom({ ...sample, warnings: ['缺长度', '缺直径'] })
    expect(warned.警告).toEqual(['缺长度', '缺直径'])
  })

  it('已校对只改标记，不动结构（展开旧值再覆盖）', () => {
    const value = harness3dValueFrom(sample)
    const next = withChecked(value, true)
    expect(next.已校对).toBe(true)
    expect(next.结构).toBe(value.结构)
    expect(value.已校对).toBe(false)
  })

  it('块值清洗：坏字段不炸，标题缺失时按零件号+名称补', () => {
    const nodes = harness3dNodes({
      结构: [
        {
          层级: '多分支',
          零件号: 'MB-01',
          名称: 'Multi-Branchable1',
          标题: '',
          直径: '',
          创造模式: '',
          弯曲半径: '',
          长度: '150.5 mm',
          灵活度: '',
          子项: [{ 层级: '束段', 零件号: '', 名称: 'Bundle Segment1.1' } as never]
        }
      ]
    })
    expect(nodes[0].标题).toBe('MB-01 Multi-Branchable1')
    expect(nodes[0].子项?.[0].标题).toBe('Bundle Segment1.1')
    expect(nodes[0].子项?.[0].子项).toEqual([])
  })

  it('数值格式化与层级名', () => {
    expect(formatMm(8)).toBe('8 mm')
    expect(formatMm(150.25)).toBe('150.3 mm')
    expect(formatMm(null)).toBe('')
    expect(formatMm(Number.NaN)).toBe('')
    expect(levelLabel('geometricalBundle')).toBe('几何线束')
    expect(levelLabel('multiBranch')).toBe('多分支')
    expect(levelLabel('branch')).toBe('分支')
    expect(levelLabel('segment')).toBe('束段')
  })

  it('默认展开到分支层，全部展开能到束段，只看顶层只剩根层', () => {
    const nodes = harness3dNodes(harness3dValueFrom(sample))
    const defaultRows = visibleRows(nodes, defaultOpen(nodes))
    expect(defaultRows.map((row) => row.node.层级)).toEqual(['几何线束', '多分支', '分支'])
    const allRows = visibleRows(nodes, allOpen(nodes))
    expect(allRows.map((row) => row.node.层级)).toEqual(['几何线束', '多分支', '分支', '束段'])
    expect(visibleRows(nodes, {}).map((row) => row.node.层级)).toEqual(['几何线束'])
  })

  it('统计各层级节点数', () => {
    const nodes = harness3dNodes(harness3dValueFrom(sample))
    const stats = harnessStats(nodes)
    expect(stats).toEqual({ geo: 1, multi: 1, branch: 1, segment: 1 })
    expect(statsText(stats)).toBe('1 个几何线束 · 1 个多分支 · 1 个分支 · 1 个束段')
  })

  it('展开级别：默认 3 层，按层级名对应，写回只动展开级别', () => {
    const value = harness3dValueFrom(sample)
    expect(harness3dLevelOf(value)).toBe(3)
    expect(harness3dLevelOf({ 展开级别: 1 })).toBe(1)
    expect(harness3dLevelOf({ 展开级别: -2 })).toBe(1)
    expect(harnessLevelName(1)).toBe('几何线束')
    expect(harnessLevelName(2)).toBe('多分支')
    expect(harnessLevelName(3)).toBe('分支')
    expect(harnessLevelName(4)).toBe('束段')

    const next = withHarness3dLevel({ ...value, 已校对: true }, 4)
    expect(next.展开级别).toBe(4)
    expect(next.已校对).toBe(true)
    expect(next.结构).toBe(value.结构)
    expect(value.展开级别).toBeUndefined()
  })

  it('点选读取：拆掉外层壳，保留分支与束段，汇总长度并单独保存', () => {
    const geo = sample.tree[0]
    const multi = geo.children[0]
    const branch = {
      ...multi.children[0],
      name: '分支.2',
      title: '分支.2',
      lengthMm: 250
    }
    const read: Harness3DRead = {
      product: 'Harness.CATProduct',
      warnings: ['已跳过连接器'],
      totalLengthMm: 250,
      tree: [
        {
          ...geo,
          name: '已选分支',
          title: '已选分支',
          children: [{ ...multi, name: '已选分支', title: '已选分支', children: [branch] }]
        }
      ]
    }
    const pick = harness3dPickValueFrom(read, new Date('2026-12-24T10:00:00+08:00'))
    expect(pick.产品).toBe('Harness.CATProduct')
    expect(pick.分支).toHaveLength(1)
    expect(pick.分支?.[0].层级).toBe('分支')
    expect(pick.分支?.[0].标题).toBe('分支.2')
    expect(pick.分支?.[0].子项?.[0].层级).toBe('束段')
    expect(pick.总长度).toBe('250 mm')
    expect(pick.警告).toEqual(['已跳过连接器'])
    expect(pickSummary(pick)).toBe('已选 1 个分支 · 1 个束段 · 合计长度 250 mm')

    const value = harness3dValueFrom(sample)
    const next = withHarness3dPick(value, pick)
    expect(next.结构).toBe(value.结构)
    expect(next.点选结果).toBe(pick)
    expect(value.点选结果).toBeUndefined()
  })

  it('可见行随展开级别变化：层级 1 只看几何线束，层级 4 到束段', () => {
    const nodes = harness3dNodes(harness3dValueFrom(sample))
    const rowsAt = (level: number) =>
      visibleRows(nodes, openToLevel(nodes, (node) => node.子项, clampLevel(level, 4)))
    expect(rowsAt(1).map((row) => row.node.层级)).toEqual(['几何线束'])
    expect(rowsAt(2).map((row) => row.node.层级)).toEqual(['几何线束', '多分支'])
    expect(rowsAt(3).map((row) => row.node.层级)).toEqual(['几何线束', '多分支', '分支'])
    expect(rowsAt(4).map((row) => row.node.层级)).toEqual(['几何线束', '多分支', '分支', '束段'])
    expect(rowsAt(99).map((row) => row.node.层级)).toEqual(rowsAt(4).map((row) => row.node.层级))
  })
})
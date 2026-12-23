import { describe, expect, it } from 'vitest'

import type { Harness3DRead } from '../src/api/harness3d'
import {
  allOpen,
  defaultOpen,
  formatMm,
  harness3dNodes,
  harness3dValueFrom,
  harnessStats,
  levelLabel,
  statsText,
  visibleRows,
  withChecked
} from '../src/ui/harness3d'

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
})
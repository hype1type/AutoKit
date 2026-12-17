/**
 * 编号查询的纯展示逻辑：编号分段、字段分组、告警/错误文案。
 *
 * 这些算错通常不报错，只表现为「色块切错位置」或「某个字段凭空消失」，所以单独钉住。
 */
import { describe, expect, it } from 'vitest'

import type { QuickResult } from '../src/api/parser'
import {
  buildQuickGroups,
  buildQuickSegments,
  quickKindText,
  quickNotice,
  quickPartName,
  quickViewOf,
  specStatusClass
} from '../src/ui/quickLook'

const NORMAL_ROWS: [string, string][] = [
  ['原始编号', 'HGQ32012T13F61'],
  ['企业代号', 'HG'],
  ['特征代号', 'Q - 汽车标准件'],
  ['品种代号', '320'],
  ['类别', '3 - 螺母'],
  ['分组号', '2'],
  ['组内序号', '0'],
  ['品种名称', '六角法兰面螺母'],
  ['采用标准', 'GB/T 6177.1—2000'],
  ['变更代号', '（省略）'],
  ['尺寸规格代号', '12'],
  ['机械性能/材料代号', 'T13 - 钢 10'],
  ['表面处理代号', 'F61 - 锌铝涂层 银灰色'],
  ['分型代号', '（省略，基本型）'],
  ['分型含义', ''],
  ['目录备注', '粗牙普通螺纹'],
  ['规格核对', '符合']
]

describe('编号分段', () => {
  it('按企业代号 → 特征代号 → 品种代号 → 规格 → 材料 → 表面处理依次切开', () => {
    const segs = buildQuickSegments('HGQ32012T13F61', NORMAL_ROWS)
    expect(segs.map((s) => [s.text, s.label])).toEqual([
      ['HG', '企业代号'],
      ['Q', '特征代号'],
      ['320', '品种代号'],
      ['12', '尺寸规格代号'],
      ['T13', '机械性能/材料代号'],
      ['F61', '表面处理代号']
    ])
  })

  it('没有企业代号时直接从特征代号开始', () => {
    const segs = buildQuickSegments('Q32012T13F61', NORMAL_ROWS)
    expect(segs.map((s) => s.text)).toEqual(['Q', '320', '12', 'T13', 'F61'])
    expect(segs.some((s) => s.label === '企业代号')).toBe(false)
  })

  it('变更代号独占一段，后面的尺寸规格仍从正确位置开始', () => {
    const rows: [string, string][] = [
      ['特征代号', 'Q - 汽车标准件'],
      ['品种代号', '655'],
      ['变更代号', 'C'],
      ['尺寸规格代号', '06655']
    ]
    const segs = buildQuickSegments('Q655C06655', rows)
    expect(segs.map((s) => [s.text, s.label])).toEqual([
      ['Q', '特征代号'],
      ['655', '品种代号'],
      ['C', '变更代号'],
      ['06655', '尺寸规格代号']
    ])
  })

  it('对不上的字段跳过，剩下的尾巴记作「其余部分」而不是丢掉', () => {
    const rows: [string, string][] = [
      ['企业代号', 'Y'],
      ['特征代号', 'Q - 汽车标准件'],
      ['品种代号', '1B'],
      ['尺寸规格代号', '12']
    ]
    const segs = buildQuickSegments('YQ1B212', rows)
    expect(segs.map((s) => [s.text, s.label])).toEqual([
      ['Y', '企业代号'],
      ['Q', '特征代号'],
      ['1B', '品种代号'],
      ['212', '其余部分']
    ])
  })

  it('空编号 / 错误结果没有字段可对，不硬画色块', () => {
    expect(buildQuickSegments('', NORMAL_ROWS)).toEqual([])
    expect(buildQuickSegments('X123', [['✗ 错误', '不支持的特征代号 X']])).toEqual([])
  })
})

describe('字段分组', () => {
  it('正常结果按三组展开，告警 / 错误行不混进字段表', () => {
    const groups = buildQuickGroups(NORMAL_ROWS, 'normal')
    expect(groups.map((g) => g.title)).toEqual(['基础信息', '名称与标准', '规格与处理'])
    expect(groups[0].items.map((i) => i.label)).toContain('原始编号')
    expect(groups[0].items.some((i) => i.label === '备注')).toBe(false)
    expect(groups[1].items.map((i) => i.label)).toContain('品种名称')
    expect(groups[2].items.map((i) => i.label)).toContain('规格核对')
  })

  it('未知字段兜到「其他信息」，不会静默消失', () => {
    const groups = buildQuickGroups(
      [
        ['原始编号', 'Q1001'],
        ['厂商标注', '某厂']
      ],
      'normal'
    )
    const extra = groups.find((g) => g.title === '其他信息')
    expect(extra?.items.map((i) => i.value)).toEqual(['某厂'])
  })

  it('告警行不重复出现在字段表里；错误结果单独归成「解析信息」', () => {
    const warnGroups = buildQuickGroups(
      [['⚠ 告警', '品种代号 1B 未收录'], ['原始编号', 'YQ1B212']],
      'warn'
    )
    expect(warnGroups.some((g) => g.items.some((i) => i.label === '⚠ 告警'))).toBe(false)

    const errorGroups = buildQuickGroups([['✗ 错误', '不支持的特征代号 X']], 'error')
    expect(errorGroups).toHaveLength(1)
    expect(errorGroups[0].title).toBe('解析信息')
    expect(errorGroups[0].items[0].label).toBe('✗ 错误')
    expect(errorGroups[0].items[0].wide).toBe(true)
  })
})

describe('告警、名称与规格状态', () => {
  it('告警 / 错误文案各取对应行', () => {
    const rows: [string, string][] = [
      ['⚠ 告警', '品种代号 1B 未收录'],
      ['✗ 错误', '不支持的特征代号 X']
    ]
    expect(quickNotice(rows, 'warn')).toBe('品种代号 1B 未收录')
    expect(quickNotice(rows, 'error')).toBe('不支持的特征代号 X')
    expect(quickNotice([], 'normal')).toBe('')
  })

  it('名称优先取品种名称，没有时按结果类型给说明', () => {
    expect(quickPartName(NORMAL_ROWS, 'normal')).toBe('六角法兰面螺母')
    expect(quickPartName([], 'warn')).toContain('品种未收录')
    expect(quickPartName([], 'error')).toBe('无法解析该编号')
  })

  it('规格核对状态映射到对应标签样式', () => {
    expect(specStatusClass('符合')).toBe('ok')
    expect(specStatusClass('可能超出')).toBe('warn')
    expect(specStatusClass('未找到规格行')).toBe('missing')
    expect(specStatusClass('其他')).toBe('plain')
  })

  it('quickViewOf 一次给出类型文案与派生数据', () => {
    const result: QuickResult = {
      code: 'HGQ32012T13F61',
      kind: 'normal',
      text: '原始文本',
      title: '【1】编号：HGQ32012T13F61',
      rows: NORMAL_ROWS
    }
    const view = quickViewOf(result)
    expect(view.kindText).toBe('正常')
    expect(view.partName).toBe('六角法兰面螺母')
    expect(view.segments).toHaveLength(6)
    expect(view.groups).toHaveLength(3)
    expect(quickKindText('warn')).toBe('告警')
    expect(quickKindText('error')).toBe('错误')
  })
})
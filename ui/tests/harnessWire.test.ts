/**
 * 导线表的纯判定。
 *
 * 重点钉三件事：
 * 1. **端点只能落在「已用」孔上** —— 空置/预留孔进不了候选，这是「不做校核页」
 *    的前提（约束前移到录入）。
 * 2. **空值不许变成 0** —— 长度空着就是「不知道」，写成 0 会被当成实测 0 mm。
 * 3. 重复线号 / 自连 / 有长度没来源都要当场报出来，不能等到导出才发现。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinSetRow, WireRow } from '../src/api/harness'
import {
  emptyWire,
  endpointGroups,
  endpointKey,
  endpointLabel,
  flattenOptions,
  lengthText,
  localIssues,
  localStats,
  metersText,
  parseLengthMm,
  splitEndpoint
} from '../src/ui/harnessWire'

function connector(id: string, code: string, model = 'DJ7021-6.3-21'): ConnectorRow {
  return {
    id,
    code,
    deviceId: '',
    role: '插座',
    model,
    cavities: 3,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function pinSet(connectorId: string, states: string[]): PinSetRow {
  return {
    connector: connectorId,
    configs: {
      标准: states.map((state, index) => ({
        no: String(index + 1),
        state,
        signal: state === '已用' ? (index === 0 ? 'KL30' : 'GND') : '',
        desc: '',
        kind: '',
        dir: '',
        currentMa: null,
        wire: null,
        terminal: '',
        fuse: '',
        ground: '',
        remark: ''
      }))
    }
  }
}

function wire(from: [string, string], to: [string, string], no = ''): WireRow {
  return {
    ...emptyWire(),
    no,
    fromConnector: from[0],
    fromPin: from[1],
    toConnector: to[0],
    toPin: to[1]
  }
}

const connectors = [connector('c-0001', 'HX-0101.C01'), connector('c-0002', 'HX-0101.C02')]
const sets = [pinSet('c-0001', ['已用', '空置', '预留']), pinSet('c-0002', ['已用', '已用', '预留'])]

describe('端点拼接', () => {
  it('空段给空串，不拼出 `c-0001|` 这种半个值', () => {
    expect(endpointKey('c-0001', '3')).toBe('c-0001|3')
    expect(endpointKey('', '3')).toBe('')
    expect(endpointKey('c-0001', '  ')).toBe('')
  })

  it('拆回来不歧义', () => {
    expect(splitEndpoint('c-0001|3')).toEqual({ connector: 'c-0001', pin: '3' })
    expect(splitEndpoint('')).toEqual({ connector: '', pin: '' })
    expect(splitEndpoint('乱七八糟')).toEqual({ connector: '', pin: '' })
  })
})

describe('端点候选', () => {
  it('只有「已用」孔能当端点', () => {
    const options = flattenOptions(endpointGroups(connectors, sets))
    const pins = options.map((option) => option.value)
    expect(pins).toEqual(['c-0001|1', 'c-0002|1', 'c-0002|2'])
    // 空置 / 预留孔一律不在候选里
    expect(pins).not.toContain('c-0001|2')
    expect(pins).not.toContain('c-0001|3')
  })

  it('标签带上信号名 —— 选孔时最该看见的就是它', () => {
    const groups = endpointGroups(connectors, sets)
    expect(groups[0].options[0].label).toBe('HX-0101.C01 · 1 KL30')
    expect(groups[0].label).toBe('HX-0101.C01 DJ7021-6.3-21')
  })

  it('还没建孔位表的接插件不出候选，也不报错', () => {
    const groups = endpointGroups(connectors, [])
    expect(groups).toHaveLength(2)
    expect(flattenOptions(groups)).toEqual([])
  })

  it('失效的端点值要标出来，不能假装没事', () => {
    const options = flattenOptions(endpointGroups(connectors, sets))
    expect(endpointLabel('c-0001|1', options)).toContain('KL30')
    expect(endpointLabel('c-0009|7', options)).toBe('7（已失效）')
    expect(endpointLabel('', options)).toBe('')
  })
})

describe('长度', () => {
  it('空串给 null，绝不是 0', () => {
    expect(parseLengthMm('')).toBeNull()
    expect(parseLengthMm('   ')).toBeNull()
    expect(parseLengthMm('0')).toBe(0)
    expect(parseLengthMm('1200')).toBe(1200)
    // 乱写的当没填，不要静默取整成某个数
    expect(parseLengthMm('一米二')).toBeNull()
    expect(parseLengthMm('-5')).toBeNull()
  })

  it('反方向也不会把 null 印成 0', () => {
    expect(lengthText(null)).toBe('')
    expect(lengthText(800)).toBe('800')
  })
})

describe('即时问题', () => {
  const options = flattenOptions(endpointGroups(connectors, sets))

  it('正常的一根没有问题', () => {
    expect(localIssues([wire(['c-0001', '1'], ['c-0002', '1'], 'W0001')], options)).toEqual([])
  })

  it('端点落在空置孔 / 没选 / 自连都报出来', () => {
    const issues = localIssues(
      [
        wire(['c-0001', '2'], ['c-0002', '1'], 'W0001'),
        wire(['c-0001', '1'], ['', ''], 'W0002'),
        wire(['c-0001', '1'], ['c-0001', '1'], 'W0003')
      ],
      options
    )
    expect(issues.some((text) => text.includes('起点 2 不在已用孔上'))).toBe(true)
    expect(issues.some((text) => text.includes('终点没选'))).toBe(true)
    expect(issues.some((text) => text.includes('起点和终点是同一个孔'))).toBe(true)
  })

  it('线号重复要按「几根」说清楚', () => {
    const issues = localIssues(
      [
        wire(['c-0001', '1'], ['c-0002', '1'], 'W0007'),
        wire(['c-0001', '1'], ['c-0002', '2'], 'W0007')
      ],
      options
    )
    expect(issues.some((text) => text.includes('W0007 有 2 根'))).toBe(true)
  })

  it('有长度没来源要拦住 —— 那是最像可信数据的假数据', () => {
    const bad = wire(['c-0001', '1'], ['c-0002', '1'], 'W0001')
    bad.lengthMm = 1200
    expect(localIssues([bad], options).some((text) => text.includes('没写来源'))).toBe(true)

    bad.lengthSrc = '实测'
    expect(localIssues([bad], options)).toEqual([])
  })
})

describe('即时统计', () => {
  it('缺长度与「有长度没来源」分开数', () => {
    const options = flattenOptions(endpointGroups(connectors, sets))
    const noLength = wire(['c-0001', '1'], ['c-0002', '1'], 'W0001')
    const sourced = wire(['c-0001', '1'], ['c-0002', '2'], 'W0002')
    sourced.lengthMm = 800
    sourced.lengthSrc = '估算'
    const wrong = wire(['c-0001', '1'], ['c-0002', '2'], 'W0003')
    wrong.lengthMm = 500

    const stats = localStats([noLength, sourced, wrong], options)
    expect(stats.total).toBe(3)
    expect(stats.noLength).toBe(1)
    expect(stats.noLengthSrc).toBe(1)
    expect(stats.dangling).toBe(0)
    expect(stats.duplicateNo).toBe(0)
  })

  it('端点失效与重复线号按多余行数算', () => {
    const options = flattenOptions(endpointGroups(connectors, sets))
    const stats = localStats(
      [
        wire(['c-0009', '1'], ['c-0002', '1'], 'W0001'),
        wire(['c-0001', '1'], ['c-0002', '1'], 'W0001'),
        wire(['c-0001', '1'], ['c-0002', '2'], 'W0001')
      ],
      options
    )
    expect(stats.dangling).toBe(1)
    expect(stats.duplicateNo).toBe(2)
  })

  it('长度显示：毫米进、米出，0 与负数给空串（不是 0.00）', () => {
    expect(metersText(1500)).toBe('1.50')
    expect(metersText(2000)).toBe('2.00')
    expect(metersText(250)).toBe('0.25')
    expect(metersText(0)).toBe('')
    expect(metersText(-5)).toBe('')
  })
})

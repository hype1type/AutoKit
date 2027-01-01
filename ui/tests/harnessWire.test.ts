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

import type { ConnectorRow, DeviceRow, FuseRow, GroundRow, PinSetRow, WireRow } from '../src/api/harness'
import {
  FUSE_PREFIX,
  GND_PREFIX,
  NODE_PREFIX,
  PORT_PREFIX,
  fuseEndpointKey,
  isExternalEndpoint,
  portEndpointKey,
  WIRE_COLORS,
  WIRE_COLOR_CODES,
  emptyWire,
  endpointFromPath,
  endpointGroups,
  endpointOf,
  endpointPath,
  endpointTree,
  externalEndpointLabel,
  groundEndpointKey,
  isGroundEndpoint,
  nextSpliceName,
  nodeEndpointKey,
  endpointKey,
  endpointLabel,
  flattenOptions,
  lengthText,
  localIssues,
  localStats,
  totalLengthText,
  parseLengthMm,
  splitEndpoint,
  wireColorLabel
} from '../src/ui/harnessWire'

function connector(id: string, code: string, model = 'DJ7021-6.3-21'): ConnectorRow {
  return {
    id,
    code,
    name: '',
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
        code: '',
        desc: '',
        descSrc: '',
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
    expect(splitEndpoint('c-0001|3')).toEqual({ connector: 'c-0001', pin: '3', node: '' })
    expect(splitEndpoint('')).toEqual({ connector: '', pin: '', node: '' })
    expect(splitEndpoint('乱七八糟')).toEqual({ connector: '', pin: '', node: '' })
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

describe('端点二级菜单（接插件 → 孔）', () => {
  it('第一列是接插件、带孔数；第二列只有这台自己的孔', () => {
    const tree = endpointTree(endpointGroups(connectors, sets))
    expect(tree).toHaveLength(2)
    expect(tree[0].label).toBe('HX-0101.C01 DJ7021-6.3-21 · 1 孔')
    expect(tree[0].children?.map((node) => node.label)).toEqual(['HX-0101.C01 · 1 KL30'])
    expect(tree[1].children?.map((node) => node.value)).toEqual(['1', '2'])
  })

  it('一个已用孔都没有的接插件灰着留着，不悄悄消失', () => {
    const tree = endpointTree(endpointGroups(connectors, []))
    expect(tree).toHaveLength(2)
    expect(tree[0].disabled).toBe(true)
    expect(tree[0].label).toContain('无已用孔')
  })

  it('并接点自成一列（最后），第二级是节点 id', () => {
    const tree = endpointTree(
      endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [
        { id: 'n-0003', name: 'J1' }
      ])
    )
    const last = tree[tree.length - 1]
    expect(last.value).toBe(NODE_PREFIX)
    expect(last.label).toBe('并接点（1 个）')
    expect(last.children?.[0]).toEqual({ value: 'n-0003', label: 'J1 · 并接点' })
  })

  it('值 ↔ 两级路径来回转，不变形', () => {
    expect(endpointPath('c-0001|3')).toEqual(['c-0001', '3'])
    expect(endpointFromPath(['c-0001', '3'])).toBe('c-0001|3')
    expect(endpointPath(nodeEndpointKey('n-0003'))).toEqual([NODE_PREFIX, 'n-0003'])
    expect(endpointFromPath([NODE_PREFIX, 'n-0003'])).toBe('node:n-0003')
  })

  it('清空与坏值都落成空串，不拼出「半个端点」', () => {
    expect(endpointPath('')).toEqual([])
    expect(endpointPath('乱七八糟')).toEqual([])
    expect(endpointFromPath([])).toBe('')
    expect(endpointFromPath(['c-0001'])).toBe('')
    // 清空时 Element Plus 给的是 null / []
    expect(endpointFromPath([null as unknown as string, null as unknown as string])).toBe('')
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

  it('线号留空不算问题：后端保存时按最大值发号', () => {
    // 这里以前报「第 1 行没有线号」，于是「留空自动编号」整张表永远存不下去
    expect(localIssues([wire(['c-0001', '1'], ['c-0002', '1'], '')], options)).toEqual([])
  })

  it('线号重复只算填了的那些，空号不参与查重', () => {
    const issues = localIssues(
      [
        wire(['c-0001', '1'], ['c-0002', '1'], ''),
        wire(['c-0001', '1'], ['c-0002', '2'], '')
      ],
      options
    )
    expect(issues).toEqual([])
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
    expect(issues.some((text) => text.includes('起点 2（已失效） 找不到落点'))).toBe(true)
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

  it('长度合计按毫米显示，0 与负数给空串（不是 0 mm）', () => {
    expect(totalLengthText(1500)).toBe('1500')
    expect(totalLengthText(2000)).toBe('2000')
    expect(totalLengthText(250)).toBe('250')
    expect(totalLengthText(1234.6)).toBe('1235')
    expect(totalLengthText(0)).toBe('')
    expect(totalLengthText(-5)).toBe('')
  })
})

describe('并接点端点（§23）', () => {
  const splice = (id: string, name: string) => ({ id, name })

  it('端点值能表示并接点，且和接插件孔不混', () => {
    expect(nodeEndpointKey('n-0001')).toBe('node:n-0001')
    expect(splitEndpoint('node:n-0001')).toEqual({
      connector: '',
      pin: '',
      node: 'n-0001'
    })
    // 接插件 id 里没有冒号，所以两种值不会撞
    expect(NODE_PREFIX).toBe('node:')
  })

  it('导线某一端的值：指了并接点就只给并接点', () => {
    const wire: WireRow = { ...emptyWire(), fromConnector: 'c-1', fromPin: '2' }
    expect(endpointOf(wire, 'from')).toBe('c-1|2')
    // 两个都填是脏数据，但取值要以并接点为准（后端会判冲突）
    const messy: WireRow = { ...wire, fromNode: 'n-0001' }
    expect(endpointOf(messy, 'from')).toBe('node:n-0001')
  })

  it('下拉里多一组「并接点」，排在接插件后面', () => {
    const groups = endpointGroups(
      [connector('c-1', 'CN1')],
      [pinSet('c-1', ['已用', '已用', '空置'])],
      [splice('n-0001', '466')]
    )
    expect(groups).toHaveLength(2)
    expect(groups[1].label).toBe('并接点')
    expect(groups[1].options[0].value).toBe('node:n-0001')
    expect(groups[1].options[0].label).toContain('466')
  })

  it('没有并接点时不额外造一组空组', () => {
    const groups = endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [])
    expect(groups).toHaveLength(1)
  })

  it('并接点作为端点是合法的，不算悬空', () => {
    const options = flattenOptions(
      endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用', '已用'])], [
        splice('n-0001', '466')
      ])
    )
    const wire: WireRow = { ...emptyWire(), no: 'W1', fromConnector: 'c-1', fromPin: '1', toNode: 'n-0001' }
    expect(localIssues([wire], options)).toEqual([])
    expect(localStats([wire], options).dangling).toBe(0)
  })

  it('并接点被删了要标出来，不假装还在', () => {
    const options = flattenOptions(endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], []))
    const wire: WireRow = { ...emptyWire(), no: 'W1', fromConnector: 'c-1', fromPin: '1', toNode: 'n-9999' }
    expect(localIssues([wire], options).some((item) => item.includes('找不到落点'))).toBe(true)
    expect(localStats([wire], options).dangling).toBe(1)
    expect(endpointLabel('node:n-9999', options)).toBe('（并接点已删除）')
  })

  it('默认名跳过已经占用的 J 号', () => {
    expect(nextSpliceName([])).toBe('J1')
    expect(nextSpliceName([splice('n-1', 'J1'), splice('n-2', 'J2')])).toBe('J3')
    // 大小写不算两个（图纸上 J1 与 j1 是同一个）
    expect(nextSpliceName([splice('n-1', 'j1')])).toBe('J2')
  })
})

/* ---------- 搭铁点当端点（§48） ---------- */

function ground(id: string, code: string, place = ''): GroundRow {
  return { id, code, place, kind: '车身搭铁', mount: '螺栓搭铁', remark: '' }
}

describe('搭铁点端点', () => {
  const grounds = [ground('gp-0001', 'G1', '左前轮罩内螺柱'), ground('gp-0002', 'G2')]

  it('值带上前缀，能认出来', () => {
    expect(groundEndpointKey('gp-0001')).toBe(`${GND_PREFIX}gp-0001`)
    expect(groundEndpointKey('  ')).toBe('')
    expect(isGroundEndpoint('gnd:gp-0001')).toBe(true)
    expect(isGroundEndpoint('node:n-0001')).toBe(false)
  })

  it('拆开时整串落回 `node`，不剥前缀', () => {
    // 剥了前缀再写回 `fromNode`，存进去就是裸 id，读回来会当成并接点去查
    expect(splitEndpoint('gnd:gp-0001')).toEqual({ connector: '', pin: '', node: 'gnd:gp-0001' })
  })

  it('导线端点来回一趟还是同一个值', () => {
    const wire: WireRow = { ...emptyWire(), no: 'W1', fromConnector: 'c-1', fromPin: '1', toNode: 'gnd:gp-0001' }
    expect(endpointOf(wire, 'to')).toBe('gnd:gp-0001')
    expect(splitEndpoint(endpointOf(wire, 'to')).node).toBe('gnd:gp-0001')
  })

  it('二级菜单是一条 `gnd:` → 搭铁点 id 的路径', () => {
    expect(endpointPath('gnd:gp-0001')).toEqual([GND_PREFIX, 'gp-0001'])
    expect(endpointFromPath([GND_PREFIX, 'gp-0001'])).toBe('gnd:gp-0001')
  })

  it('候选里自成一组，标签带编号与位置', () => {
    const groups = endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [], grounds)
    const group = groups[groups.length - 1]
    expect(group.label).toBe('搭铁点')
    expect(group.options.map((item) => item.value)).toEqual(['gnd:gp-0001', 'gnd:gp-0002'])
    expect(group.options[0].label).toBe('G1 · 左前轮罩内螺柱 · 搭铁')
  })

  it('没有搭铁点时不多出一个空组', () => {
    const groups = endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [], [])
    expect(groups.some((item) => item.label === '搭铁点')).toBe(false)
  })

  it('树的第一列给前缀、第二列给 id', () => {
    const tree = endpointTree(endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [], grounds))
    const node = tree[tree.length - 1]
    expect(node.value).toBe(GND_PREFIX)
    expect(node.label).toBe('搭铁点（2 个）')
    expect(node.children?.map((item) => item.value)).toEqual(['gp-0001', 'gp-0002'])
  })

  it('搭铁点当端点不算悬空，也不报问题', () => {
    const options = flattenOptions(
      endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [], grounds)
    )
    const wire: WireRow = { ...emptyWire(), no: 'W1', fromConnector: 'c-1', fromPin: '1', toNode: 'gnd:gp-0001' }
    expect(localIssues([wire], options)).toEqual([])
    expect(localStats([wire], options).dangling).toBe(0)
  })

  it('搭铁点被删了要标出来', () => {
    const options = flattenOptions(endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [], []))
    expect(endpointLabel('gnd:gp-9999', options)).toBe('gp-9999（搭铁点已删除）')
    const wire: WireRow = { ...emptyWire(), no: 'W1', fromConnector: 'c-1', fromPin: '1', toNode: 'gnd:gp-9999' }
    expect(localStats([wire], options).dangling).toBe(1)
  })
})

describe('器件端口 / 保险丝端子端点', () => {
  const devices: DeviceRow[] = [
    {
      id: 'd-bat',
      tag: 'BAT',
      name: '蓄电池',
      category: '电源',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'source',
        ports: [{ id: 'B+', name: '正极', role: 'supply' }],
        links: [],
        positions: []
      }
    }
  ]
  const fuses: FuseRow[] = [
    {
      id: 'f-0001',
      code: 'F01',
      ratingMa: 10000,
      kind: '片式',
      upstream: 'BAT',
      place: '',
      boxId: '',
      slot: '',
      remark: ''
    }
  ]

  it('值带前缀、整串写回 node，并能来回拼路径', () => {
    expect(portEndpointKey('d-bat', 'B+')).toBe('port:d-bat:B+')
    expect(fuseEndpointKey('f-0001', 'in')).toBe('fuse:f-0001:IN')
    expect(isExternalEndpoint('port:d-bat:B+')).toBe(true)
    expect(isExternalEndpoint('fuse:f-0001:OUT')).toBe(true)
    expect(isExternalEndpoint('gnd:gp-0001')).toBe(true)
    expect(isExternalEndpoint('n-0001')).toBe(false)

    for (const value of ['port:d-bat:B+', 'fuse:f-0001:OUT']) {
      const wire: WireRow = { ...emptyWire(), no: 'W1', fromConnector: 'c-1', fromPin: '1', toNode: value }
      expect(endpointOf(wire, 'to')).toBe(value)
      expect(splitEndpoint(value)).toEqual({ connector: '', pin: '', node: value })
    }
    expect(endpointPath('port:d-bat:B+')).toEqual([PORT_PREFIX, 'd-bat:B+'])
    expect(endpointFromPath([PORT_PREFIX, 'd-bat:B+'])).toBe('port:d-bat:B+')
    expect(endpointPath('fuse:f-0001:IN')).toEqual([FUSE_PREFIX, 'f-0001:IN'])
    expect(endpointFromPath([FUSE_PREFIX, 'f-0001:IN'])).toBe('fuse:f-0001:IN')
    expect(externalEndpointLabel('fuse:f-0001')).toContain('格式不对')
    expect(externalEndpointLabel('fuse:f-0001:SIDE')).toContain('格式不对')
    expect(externalEndpointLabel('fuse:f-0001:OUT')).toBe('保险丝 f-0001 OUT')
  })

  it('候选各自成组，二级菜单给去掉前缀的值', () => {
    const groups = endpointGroups(
      [connector('c-1', 'CN1')],
      [pinSet('c-1', ['已用'])],
      [],
      [],
      devices,
      fuses
    )
    const portGroup = groups.find((item) => item.connector === PORT_PREFIX)
    expect(portGroup?.label).toBe('器件端口')
    expect(portGroup?.options.map((item) => item.value)).toEqual(['port:d-bat:B+'])
    expect(portGroup?.options[0].label).toContain('BAT 蓄电池')

    const fuseGroup = groups.find((item) => item.connector === FUSE_PREFIX)
    expect(fuseGroup?.label).toBe('保险丝端子')
    expect(fuseGroup?.options.map((item) => item.value)).toEqual(['fuse:f-0001:IN', 'fuse:f-0001:OUT'])

    const tree = endpointTree(groups)
    const portNode = tree.find((item) => item.value === PORT_PREFIX)
    expect(portNode?.children?.map((item) => item.value)).toEqual(['d-bat:B+'])
    const fuseNode = tree.find((item) => item.value === FUSE_PREFIX)
    expect(fuseNode?.children?.map((item) => item.value)).toEqual(['f-0001:IN', 'f-0001:OUT'])
  })

  it('落在已存在端口 / 保险丝上不算悬空；删掉后显示失效', () => {
    const options = flattenOptions(
      endpointGroups([connector('c-1', 'CN1')], [pinSet('c-1', ['已用'])], [], [], devices, fuses)
    )
    const wire: WireRow = {
      ...emptyWire(),
      no: 'W1',
      fromConnector: 'c-1',
      fromPin: '1',
      toNode: 'fuse:f-0001:OUT'
    }
    expect(localIssues([wire], options)).toEqual([])
    expect(localStats([wire], options).dangling).toBe(0)
    expect(endpointLabel('port:d-missing:1', options)).toContain('器件端口已失效')
    expect(endpointLabel('fuse:f-missing:IN', options)).toContain('保险丝端子已失效')
  })
})

describe('导线颜色：下拉显示英文代号 + 中文色名', () => {
  it('Y黄色、R红色 这类显示名（字母在前）', () => {
    expect(wireColorLabel('黄')).toBe('Y 黄色')
    expect(wireColorLabel('红')).toBe('R 红色')
    expect(wireColorLabel('黑')).toBe('BK 黑色')
    expect(wireColorLabel('蓝')).toBe('B 蓝色')
    expect(wireColorLabel('棕')).toBe('BR 棕色')
    expect(wireColorLabel('灰')).toBe('GR 灰色')
  })

  it('国标 11 色都有代号，且代号不重复', () => {
    expect(WIRE_COLORS).toHaveLength(11)
    for (const color of WIRE_COLORS) {
      expect(WIRE_COLOR_CODES[color]).toBeTruthy()
    }
    expect(new Set(WIRE_COLORS.map((color) => WIRE_COLOR_CODES[color])).size).toBe(11)
  })

  it('自定义颜色（allow-create）原样显示，不硬套代号', () => {
    expect(wireColorLabel('自定义')).toBe('自定义')
  })
})

/**
 * 2.2 器件功能定义的纯逻辑：默认模板、校验、摘要。
 * 与后端 `carre_core::harness::functional` 保持同一口径。
 */
import type {
  DeviceFunctional,
  FunctionalPort,
  RelayLink,
  SwitchPosition
} from '../api/harness'

export const FUNCTIONAL_KINDS = [
  { value: '', label: '未定义（黑盒）' },
  { value: 'relay', label: '继电器' },
  { value: 'switch', label: '开关' },
  { value: 'fuseBox', label: '配电盒' },
  { value: 'fuse', label: '保险丝 / 熔断器' },
  { value: 'ground', label: '搭铁点' },
  { value: 'load', label: '负载' },
  { value: 'motor', label: '电机' },
  { value: 'lamp', label: '灯 / 灯泡' },
  { value: 'horn', label: '喇叭 / 蜂鸣器' },
  { value: 'heater', label: '加热器' },
  { value: 'valve', label: '电磁阀' },
  { value: 'source', label: '电源（蓄电池 / 发电机）' },
  { value: 'module', label: '控制器 / ECU' },
  { value: 'sensor', label: '传感器' },
  { value: 'diode', label: '二极管 / LED' }
] as const

export const PORT_ROLES = [
  { value: 'coil+', label: '线圈 +' },
  { value: 'coil-', label: '线圈 −' },
  { value: 'common', label: '公共端' },
  { value: 'no', label: '常开' },
  { value: 'nc', label: '常闭' },
  { value: 'in', label: '输入' },
  { value: 'out', label: '输出' },
  { value: 'supply', label: '供电' },
  { value: 'load', label: '负载' },
  { value: 'ground', label: '地 / 搭铁' },
  { value: 'signal', label: '信号' },
  { value: 'comm', label: '通信（CAN/LIN）' },
  { value: 'anode', label: '阳极 A' },
  { value: 'cathode', label: '阴极 K' },
  { value: 'bidirectional', label: '双向' }
] as const

const SIMPLE_TEMPLATES: Record<string, () => FunctionalPort[]> = {
  fuse: () => [port('IN', '输入', 'in'), port('OUT', '输出', 'out')],
  ground: () => [port('GND', '搭铁', 'ground')],
  load: () => [port('PWR', '供电输入', 'supply'), port('GND', '回路 / 搭铁', 'ground')],
  motor: () => [port('+', '正极', 'supply'), port('-', '负极', 'ground')],
  lamp: () => [port('+', '正极', 'supply'), port('-', '负极', 'ground')],
  horn: () => [port('+', '正极', 'supply'), port('-', '负极', 'ground')],
  heater: () => [port('+', '正极', 'supply'), port('-', '负极', 'ground')],
  valve: () => [port('+', '正极', 'supply'), port('-', '负极', 'ground')],
  source: () => [port('B+', '正极', 'supply'), port('B-', '负极', 'ground')],
  module: () => [
    port('PWR', '供电', 'supply'),
    port('GND', '搭铁', 'ground'),
    port('IN1', '输入', 'in'),
    port('OUT1', '输出', 'out')
  ],
  sensor: () => [
    port('PWR', '供电', 'supply'),
    port('GND', '搭铁', 'ground'),
    port('SIG', '信号', 'signal')
  ],
  diode: () => [port('A', '阳极 A', 'anode'), port('K', '阴极 K', 'cathode')]
}

/** 搭铁器件真正落到物理接地点上的端口：优先第一个 ground 角色端口，否则首个端口。 */
export function groundPortId(input: DeviceFunctional | undefined | null): string {
  const ports = input?.ports ?? []
  const hit = ports.find((item) => (item.role ?? '').trim() === 'ground') ?? ports[0]
  return (hit?.id ?? '').trim()
}

export function functionalKindLabel(kind: string): string {
  return FUNCTIONAL_KINDS.find((item) => item.value === kind)?.label ?? kind
}

export function emptyFunctional(): DeviceFunctional {
  return { kind: '', boxId: '', fuseId: '', groundId: '', ports: [], links: [], positions: [] }
}

function port(id: string, name: string, role: string): FunctionalPort {
  return { id, name, role, slot: '' }
}

/**
 * 切换类型时的默认骨架：换了类型就按新类型重算模板（旧类型的端口/联动/档位
 * 不属于新类型）；同类型再取一次则保留用户已改的内容。
 */
export function functionalTemplate(kind: string, current?: DeviceFunctional): DeviceFunctional {
  const base = current && current.kind === kind ? cloneFunctional(current) : emptyFunctional()
  base.kind = kind
  // 绑定只对配电盒 / 保险丝有意义：切到别的类型就清掉，避免把旧绑定带过去。
  if (kind !== 'fuseBox') base.boxId = ''
  if (kind !== 'fuse') base.fuseId = ''
  if (kind !== 'ground') base.groundId = ''
  if (kind === 'relay') {
    if (base.ports.length === 0) {
      base.ports = [
        port('86', '线圈 +', 'coil+'),
        port('85', '线圈 −', 'coil-'),
        port('30', '公共端', 'common'),
        port('87', '常开', 'no')
      ]
    }
    if (base.links.length === 0) {
      base.links = [{ id: 'K1', coilA: '86', coilB: '85', common: '30', no: '87', nc: '' }]
    }
    base.positions = []
  } else if (kind === 'switch') {
    if (base.ports.length === 0) {
      base.ports = [port('1', '公共端', 'in'), port('2', '一档', 'out'), port('3', '二档', 'out')]
    }
    if (base.positions.length === 0) {
      base.positions = [
        { id: 'off', name: '断开', closed: [] },
        { id: 'on1', name: '一档', closed: [['1', '2']] },
        { id: 'on2', name: '二档', closed: [['1', '3']] }
      ]
    }
    base.links = []
  } else if (kind === 'fuseBox') {
    if (base.ports.length === 0) {
      base.ports = [port('IN', '上游进线', 'supply')]
    }
    base.links = []
    base.positions = []
  } else if (SIMPLE_TEMPLATES[kind]) {
    if (base.ports.length === 0) base.ports = SIMPLE_TEMPLATES[kind]()
    base.links = []
    base.positions = []
  } else if (!kind) {
    base.ports = []
    base.links = []
    base.positions = []
  }
  return base
}

export function cloneFunctional(input: DeviceFunctional): DeviceFunctional {
  return {
    kind: input.kind ?? '',
    boxId: input.boxId ?? '',
    fuseId: input.fuseId ?? '',
    groundId: (input.kind ?? '').trim() === 'ground' ? (input.groundId ?? '') : '',
    ports: (input.ports ?? []).map((item) => ({
      ...item,
      // 槽位只对配电盒有意义：换类型时由模板 / 后端兜底清掉，前端克隆时顺手清理。
      slot: (input.kind ?? '').trim() === 'fuseBox' ? (item.slot ?? '') : ''
    })),
    links: (input.links ?? []).map((item) => ({ ...item })),
    positions: (input.positions ?? []).map((item) => ({
      ...item,
      closed: (item.closed ?? []).map((pair) => [pair[0], pair[1]] as [string, string])
    }))
  }
}

/** 前端即时校验（与后端 `DeviceFunctional::problems` 对齐，保存时后端仍会兜底）。 */
export function functionalProblems(input: DeviceFunctional | undefined | null): string[] {
  const value = input ?? emptyFunctional()
  const out: string[] = []
  const kind = (value.kind ?? '').trim()
  const ports = value.ports ?? []
  const ids = new Set<string>()
  for (const item of ports) {
    const id = (item.id ?? '').trim()
    if (!id) continue
    if (ids.has(id)) out.push(`功能端口代号 ${id} 重复了`)
    ids.add(id)
  }
  if (!kind) {
    if (ports.length || value.links?.length || value.positions?.length) {
      out.push('填了功能端口 / 联动，但没选功能类型')
    }
    return out
  }
  if (!FUNCTIONAL_KINDS.some((item) => item.value === kind)) {
    out.push(`未知的功能类型：${kind}`)
    return out
  }
  if ((value.boxId ?? '').trim() && kind !== 'fuseBox') {
    out.push('只有功能类型为「配电盒」的器件才能绑定配电盒')
  }
  if ((value.fuseId ?? '').trim() && kind !== 'fuse') {
    out.push('只有功能类型为「保险丝 / 熔断器」的器件才能绑定电源页保险丝')
  }
  if ((value.groundId ?? '').trim() && kind !== 'ground') {
    out.push('只有功能类型为「搭铁点」的器件才能绑定电源页接地点')
  }
  if (kind !== 'fuseBox' && ports.some((item) => (item.slot ?? '').trim())) {
    out.push('只有功能类型为「配电盒」的器件才能给端口绑定槽位')
  }
  if (kind === 'relay') {
    const links = value.links ?? []
    if (!links.length) out.push('继电器没有定义线圈 → 触点联动')
    links.forEach((link: RelayLink, index) => {
      const label = link.id.trim() || `第 ${index + 1} 组联动`
      const fields: [string, string, boolean][] = [
        ['线圈 A 端', link.coilA, true],
        ['线圈 B 端', link.coilB, true],
        ['公共端', link.common, true],
        ['常开端', link.no, false],
        ['常闭端', link.nc, false]
      ]
      for (const [name, raw, required] of fields) {
        const val = (raw ?? '').trim()
        if (!val) {
          if (required) out.push(`${label} 缺少${name}`)
        } else if (!ids.has(val)) {
          out.push(`${label} 的${name} ${val} 不在功能端口里`)
        }
      }
      if (!link.no.trim() && !link.nc.trim()) out.push(`${label} 至少要有一个常开或常闭触点`)
    })
  } else if (kind === 'switch') {
    const positions = value.positions ?? []
    if (!positions.length) out.push('开关没有定义任何档位')
    const names = new Set<string>()
    positions.forEach((pos: SwitchPosition, index) => {
      const label = pos.name.trim() || `第 ${index + 1} 档`
      if (names.has(label)) out.push(`开关档位 ${label} 重名了`)
      names.add(label)
      // 「断开」档本来就没有导通对，允许为空
      const closed = pos.closed ?? []
      for (const pair of closed) {
        for (const portId of pair) {
          if (!ids.has(portId.trim())) out.push(`开关档位 ${label} 引用了不存在的端口 ${portId}`)
        }
        if (pair[0].trim() === pair[1].trim()) out.push(`开关档位 ${label} 有一对端口自己连自己：${pair[0]}`)
      }
    })
  } else if (kind === 'fuseBox') {
    if (!ports.length) out.push('配电盒功能至少需要一个输入 / 输出端口')
    const boxId = (value.boxId ?? '').trim()
    const slots = new Set<number>()
    for (const item of ports) {
      const slot = (item.slot ?? '').trim()
      if (!slot) continue
      if (!boxId) {
        out.push(`端口 ${(item.id ?? '').trim()} 绑定了槽位 ${slot}，但还没绑定配电盒`)
        continue
      }
      if (!/^[1-9]\d*$/.test(slot)) {
        out.push(`端口 ${(item.id ?? '').trim()} 的槽位 ${slot} 不是正整数槽位号`)
        continue
      }
      const number = Number(slot)
      if (slots.has(number)) out.push(`槽位 ${number} 被多个端口重复绑定`)
      slots.add(number)
    }
  } else if (kind === 'fuse') {
    if (ports.length < 2) out.push('保险丝功能至少需要输入、输出两个端口')
  } else if (kind === 'ground') {
    if (!ports.length) out.push('搭铁功能至少需要一个接地端口')
    else if (!ports.some((item) => (item.role ?? '').trim() === 'ground')) {
      out.push('搭铁功能至少需要一个角色为「地 / 搭铁」的端口')
    }
  } else if (kind === 'diode') {
    if (ports.length < 2) out.push('二极管功能至少需要阳极、阴极两个端口')
  } else if (kind === 'source') {
    if (!ports.length) out.push('电源功能至少需要一个对外端口')
  } else if (kind === 'module') {
    if (!ports.length) out.push('控制器 / 模块功能至少需要一个端口')
  } else if (kind === 'sensor') {
    if (!ports.length) out.push('传感器功能至少需要一个端口（供电 / 地 / 信号）')
  } else if (['load', 'motor', 'lamp', 'horn', 'heater', 'valve'].includes(kind)) {
    if (!ports.length) out.push('负载功能至少需要一个对外端口')
  }
  return out
}

/** 功能回路块在原理图节点里占的高度（0 表示没有功能定义，不占位）。 */
export function functionalBlockHeight(fn: DeviceFunctional | undefined): number {
  if (!fn?.kind) return 0
  if (fn.kind === 'relay') return 30 + Math.max(1, fn.links?.length ?? 0) * 36 + 6
  if (fn.kind === 'switch') return 26 + Math.max(1, fn.positions?.length ?? 0) * 20 + 8
  return 26 + Math.max(1, Math.ceil((fn.ports?.length ?? 0) / 2)) * 18 + 4
}

export function functionalSummary(input: DeviceFunctional | undefined | null): string {
  if (!input || !input.kind) return ''
  const count = input.ports?.length ?? 0
  if (input.kind === 'relay') return `继电器 · ${count} 端口 · ${input.links?.length ?? 0} 组联动`
  if (input.kind === 'switch') return `开关 · ${count} 端口 · ${input.positions?.length ?? 0} 个档位`
  const label = FUNCTIONAL_KINDS.find((item) => item.value === input.kind)?.label
  if (!label) return input.kind
  return `${label} · ${count} 端口`
}

/** 器件功能类型 → 自动位号前缀（与后端 `device_tag_prefix` 同口径）。 */
export const DEVICE_TAG_PREFIX: Record<string, string> = {
  source: 'BT',
  fuse: 'FU',
  fuseBox: 'FB',
  ground: 'G',
  relay: 'K',
  switch: 'S',
  motor: 'M',
  lamp: 'EL',
  horn: 'HA',
  heater: 'EH',
  valve: 'YV',
  sensor: 'B',
  module: 'ECU',
  diode: 'VD',
  load: 'R'
}

/** 项目级「功能类型前缀 + 数字流水号」：只看同前缀纯数字位号，取最大号 + 1。 */
export function nextDeviceTag(kind: string, existingTags: Iterable<string>): string {
  const prefix = DEVICE_TAG_PREFIX[(kind ?? '').trim()] ?? 'E'
  let max = 0
  for (const raw of existingTags) {
    const tag = (raw ?? '').trim()
    if (!tag.startsWith(prefix)) continue
    const rest = tag.slice(prefix.length)
    if (!/^\d+$/.test(rest)) continue
    const number = Number(rest)
    if (Number.isFinite(number)) max = Math.max(max, number)
  }
  return `${prefix}${max + 1}`
}

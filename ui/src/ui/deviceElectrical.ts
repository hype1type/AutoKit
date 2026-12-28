import type { DeviceElectricalInfo } from '../api/harness'

/** 器件概览里一格「自动推导信息」。 */
export interface ElectricalCell {
  key: 'location' | 'supply' | 'current' | 'ground' | 'protocol'
  label: string
  value: string
  /** 多路供电 / 多个接地点时的逐条明细。 */
  lines: string[]
  hint: string
  tone: 'ok' | 'muted' | 'warn'
}

export function formatAmp(ma: number | null | undefined): string {
  if (ma == null || !Number.isFinite(ma)) return '—'
  if (ma % 1000 === 0) return `${ma / 1000} A`
  return `${(ma / 1000).toFixed(1)} A`
}

export function formatGauge(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return ''
  return `${value / 100} mm²`
}

function supplyLine(
  supply: NonNullable<DeviceElectricalInfo['supplies']>[number]
): string {
  const path =
    supply.connectorCode || supply.pin
      ? `${supply.port} → ${supply.connectorCode}.${supply.pin}`
      : supply.port
  const parts = [path]
  if (supply.source) parts.push(`来自 ${supply.source}`)
  const box = [supply.boxCode, supply.slot ? `槽 ${supply.slot}` : '']
    .filter(Boolean)
    .join(' ')
  if (box) parts.push(box)
  else if (supply.place) parts.push(supply.place)
  return parts.join(' · ')
}

/**
 * 把后端推导的电气信息整理成器件概览的 5 格展示。
 *
 * 只做显示格式化，不重复后端的推导规则（保险丝/上游/电流/协议都由 core 现算）。
 */
export function buildElectricalCells(
  info: DeviceElectricalInfo | null | undefined,
  location: string,
  saved: boolean
): ElectricalCell[] {
  const place = location.trim()
  const cells: ElectricalCell[] = [
    {
      key: 'location',
      label: '安装位置',
      value: place || '未填',
      lines: [],
      hint: '来自基本信息',
      tone: place ? 'ok' : 'muted'
    }
  ]

  if (!saved || !info) {
    for (const [key, label] of [
      ['supply', '供电方式'],
      ['current', '功率 / 电流'],
      ['ground', '接地位置'],
      ['protocol', '通信协议']
    ] as const) {
      cells.push({
        key,
        label,
        value: '保存后推导',
        lines: [],
        hint: '先保存器件并绑定接插件孔位',
        tone: 'muted'
      })
    }
    return cells
  }

  // 供电方式
  if (info.isSource) {
    cells.push({
      key: 'supply',
      label: '供电方式',
      value: '电源端',
      lines: info.sourceOutputs.map((item) => `输出至 ${item}`),
      hint: info.sourceOutputs.length
        ? '自身为电源，不参与被供电推导'
        : '自身为电源，尚未配置输出保险丝',
      tone: 'ok'
    })
  } else if (info.supplies.length) {
    const modes = Array.from(new Set(info.supplies.map((item) => item.mode).filter(Boolean)))
    const top = info.supplies[0]
    cells.push({
      key: 'supply',
      label: '供电方式',
      value: info.supplies.length === 1 ? top.mode || '已配置保险丝' : `${modes[0] || '多路供电'} 等 ${info.supplies.length} 路`,
      lines: info.supplies.map((item) => {
        const fuse = item.fuseRatingMa != null ? `${item.fuseCode} ${formatAmp(item.fuseRatingMa)}` : item.fuseCode
        return [item.mode || '上游未指定', fuse, supplyLine(item)].filter(Boolean).join(' · ')
      }),
      hint: '由供电端口绑定 / 逻辑连接 → 孔位保险丝 → 配电盒馈电推导',
      tone: 'ok'
    })
  } else if (info.drivenByPeer) {
    cells.push({
      key: 'supply',
      label: '供电方式',
      value: '由前级驱动',
      lines: [],
      hint: '负载端口由对端器件驱动，没有独立供电孔',
      tone: 'ok'
    })
  } else {
    cells.push({
      key: 'supply',
      label: '供电方式',
      value: '未配置',
      lines: [],
      hint: info.notes.find((item) => item.includes('供电')) ?? '绑定供电孔并指定保险丝后显示',
      tone: 'muted'
    })
  }

  // 功率 / 电流
  if (info.currentMa != null) {
    const refs = info.currentRefs.join('、')
    const gauge = formatGauge(info.wireGauge)
    const basis = info.currentBasis === 'supply' ? '取供电孔额定电流最大值' : '取绑定孔额定电流最大值'
    cells.push({
      key: 'current',
      label: '功率 / 电流',
      value: formatAmp(info.currentMa),
      lines: [refs ? `${refs}${gauge ? ` · 配线 ${gauge}` : ''}` : ''],
      hint: basis,
      tone: 'ok'
    })
  } else {
    cells.push({
      key: 'current',
      label: '功率 / 电流',
      value: '未填',
      lines: [],
      hint: '给绑定孔位填写额定电流后显示',
      tone: 'muted'
    })
  }

  // 接地位置
  if (info.grounds.length) {
    const first = info.grounds[0]
    const value =
      info.grounds.length === 1
        ? [first.groundCode, first.place].filter(Boolean).join(' · ')
        : `${first.groundCode} 等 ${info.grounds.length} 处`
    cells.push({
      key: 'ground',
      label: '接地位置',
      value,
      lines: info.grounds.map((item) => {
        const label = [item.groundCode, item.place].filter(Boolean).join(' · ')
        if (item.connectorCode || item.pin) {
          return `${label} · ${item.port} → ${item.connectorCode}.${item.pin}`
        }
        return item.kind === '逻辑连接'
          ? `${item.port} 逻辑连接 ${item.groundCode}`
          : `${label} · 由器件功能绑定接地点`
      }),
      hint: info.grounds.some((item) => !item.connectorCode && !item.pin)
        ? '由器件功能绑定接地点 / 接地孔推导'
        : '由接地端口绑定 → 孔位接地点推导',
      tone: 'ok'
    })
  } else {
    cells.push({
      key: 'ground',
      label: '接地位置',
      value: '未配置',
      lines: [],
      hint:
        info.notes.find((item) => item.includes('接地') || item.includes('搭铁')) ??
        '绑定接地孔并指定接地点后显示',
      tone: 'muted'
    })
  }

  // 通信协议
  if (info.protocols.length) {
    cells.push({
      key: 'protocol',
      label: '通信协议',
      value: info.protocols.join(' / '),
      lines: [],
      hint: '由绑定孔位的信号名自动识别',
      tone: 'ok'
    })
  } else if (info.hasSignalPins) {
    cells.push({
      key: 'protocol',
      label: '通信协议',
      value: '硬线信号',
      lines: [],
      hint: '有信号孔，但信号名里未识别到 CAN / LIN 等总线',
      tone: 'ok'
    })
  } else {
    cells.push({
      key: 'protocol',
      label: '通信协议',
      value: '—',
      lines: [],
      hint: '没有信号类孔位',
      tone: 'muted'
    })
  }

  return cells
}
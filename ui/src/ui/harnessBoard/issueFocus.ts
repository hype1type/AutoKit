/**
 * 把一条校验结论翻译成图上要挑出来的东西。
 *
 * 校验结果里的 `pins` 是 `接插件编号-孔号` 这种**字面量**（`CN3-4`、`HX-0101.CN1-4`），
 * 拿它反解是会切错位的 —— 编号本身常带 `-`。所以方向反过来：拿图上每台已知的
 * `code` 和孔号拼出来去比对，永远不需要拆字符串。
 *
 * 「经过的线」取导线自己的 `经过分支`（`segments`）：一条导线两头只要有一头是
 * 挑出来的孔，它走过的分支段就算这条回路的一部分。
 */

/** 图上要挑出来的东西：哪几台的哪几个孔、哪几段束。 */
export interface PinFocus {
  /** 接插件 id → 要挑出来的孔号。 */
  pins: Map<string, Set<string>>
  /** 这些孔的导线经过的分支段 id。 */
  segments: Set<string>
}

/** 只看这三样字段，不绑 `BoardHouse` / `CheckIssue` 的具体类型。 */
export interface FocusIssue {
  connectors: string[]
  pins: string[]
  /** 结论本身已经指名道姓的段（分支点的空支 / 单支）：直接算进来。 */
  segments?: string[]
}

export interface FocusHouse {
  id: string
  code: string
  pins: { no: string; state: string }[]
}

export interface FocusWire {
  fromConnector: string
  fromPin: string
  toConnector: string
  toPin: string
  segments: string[]
}

export function pinFocusOf(
  issue: FocusIssue,
  houses: FocusHouse[],
  wires: FocusWire[]
): PinFocus {
  const pins = new Map<string, Set<string>>()
  for (const house of houses) {
    const set = new Set<string>()
    for (const pin of house.pins) {
      if (pin.no !== '' && issue.pins.includes(`${house.code}-${pin.no}`)) set.add(pin.no)
    }
    if (set.size > 0) {
      pins.set(house.id, set)
      continue
    }
    /*
     * 没有孔信息的提醒（缺配对件、线组为空这类）：把这台**已用**孔全挑出来。
     * 空置孔不挑 —— 它们本来就没线，框住反而像「这里是问题孔」。
     */
    if (issue.pins.length === 0 && issue.connectors.includes(house.id)) {
      for (const pin of house.pins) if (pin.state === '已用' && pin.no !== '') set.add(pin.no)
      if (set.size > 0) pins.set(house.id, set)
    }
  }

  const segments = new Set<string>(issue.segments ?? [])
  for (const wire of wires) {
    const from = pins.get(wire.fromConnector)
    const to = pins.get(wire.toConnector)
    if ((from?.has(wire.fromPin) ?? false) || (to?.has(wire.toPin) ?? false)) {
      for (const id of wire.segments) segments.add(id)
    }
  }
  return { pins, segments }
}
/**
 * 电气原理图标准符号库（2.1，参照 GB/T 4728 / IEC 60617）。
 *
 * 规则是数据、分类是纯函数：界面只按 `SymbolKind` 画图，不在组件里猜设备类型。
 * 2.1 先冻结最小可用集合：保险丝、搭铁、继电器、开关、负载、灯、电机、控制器、蓄电池；
 * 接插件继续用孔位框，不硬塞成「黑盒设备」。
 */

export type SymbolKind =
  | 'connector'
  | 'fuse'
  | 'ground'
  | 'relay'
  | 'switch'
  | 'load'
  | 'lamp'
  | 'motor'
  | 'controller'
  | 'battery'

export interface SymbolSpec {
  kind: SymbolKind
  label: string
  /** 依据的标准条款（说明用，不参与绘制）。 */
  standard: string
  /** 图例里的一句话说明。 */
  note: string
}

export const SYMBOL_SPECS: Record<SymbolKind, SymbolSpec> = {
  connector: { kind: 'connector', label: '接插件', standard: 'GB/T 4728 连接器件', note: '多孔位框，孔号逐行对应孔位表' },
  fuse: { kind: 'fuse', label: '保险丝', standard: 'GB/T 4728.7', note: '矩形加贯穿线，两端为接线端' },
  ground: { kind: 'ground', label: '搭铁点', standard: 'GB/T 4728.2', note: '一竖三横递减（LG-04）' },
  relay: { kind: 'relay', label: '继电器', standard: 'GB/T 4728.7', note: '线圈矩形 + 触点开关' },
  switch: { kind: 'switch', label: '开关', standard: 'GB/T 4728.7', note: '动触点斜臂，断开状态' },
  load: { kind: 'load', label: '负载', standard: 'GB/T 4728.2', note: '通用负载矩形（未细分时）' },
  lamp: { kind: 'lamp', label: '灯 / 照明', standard: 'GB/T 4728.8', note: '圆圈内叉号' },
  motor: { kind: 'motor', label: '电机 / 泵', standard: 'GB/T 4728.6', note: '圆圈内 M' },
  controller: { kind: 'controller', label: '控制器 / ECU', standard: 'GB/T 4728.2', note: '矩形框 + 引脚' },
  battery: { kind: 'battery', label: '蓄电池 / 电源', standard: 'GB/T 4728.2', note: '长短平行线' }
}

/** 原理图图例 / 符号表的固定顺序（2.1）。 */
export const SYMBOL_LEGEND: SymbolKind[] = [
  'fuse',
  'ground',
  'relay',
  'switch',
  'load',
  'lamp',
  'motor',
  'controller',
  'battery',
  'connector'
]

export interface DeviceLike {
  tag?: string
  name?: string
  category?: string
  systemTag?: string
  functional?: { kind?: string }
}

const FUNCTIONAL_SYMBOLS: Record<string, SymbolKind> = {
  relay: 'relay',
  switch: 'switch',
  fuseBox: 'fuse',
  fuse: 'fuse',
  ground: 'ground',
  load: 'load',
  motor: 'motor',
  lamp: 'lamp',
  horn: 'load',
  heater: 'load',
  valve: 'load',
  source: 'battery',
  module: 'controller',
  sensor: 'controller',
  diode: 'load'
}

const RULES: { kind: SymbolKind; words: string[] }[] = [
  { kind: 'relay', words: ['继电器', 'relay'] },
  { kind: 'switch', words: ['开关', '按钮', 'switch', 'button'] },
  { kind: 'lamp', words: ['灯', '照明', 'lamp', 'light', 'headlight'] },
  { kind: 'motor', words: ['电机', '马达', '电机', 'motor', '泵', 'pump', '风扇', 'fan'] },
  { kind: 'controller', words: ['控制器', '控制单元', 'ecu', 'module', '模块', '电脑', '网关'] },
  { kind: 'battery', words: ['蓄电池', '电池', 'battery', '电源'] },
  { kind: 'fuse', words: ['保险丝', '保险', 'fuse'] },
  { kind: 'ground', words: ['搭铁', '接地', 'ground'] },
  { kind: 'load', words: ['负载', 'load', '执行器'] }
]

/**
 * 设备 → 标准符号类别（2.1 纯函数）。
 *
 * 只认 `category` / `name` / `tag` 里的明确关键词；认不出时归通用负载矩形，
 * 绝不按颜色或位置猜测功能。没有挂设备时返回空串（节点仍按接插件框画）。
 */
export function classifyDevice(device: DeviceLike | null | undefined): SymbolKind | '' {
  if (!device) return ''
  const functionalSymbol = FUNCTIONAL_SYMBOLS[(device.functional?.kind ?? '').trim()]
  if (functionalSymbol) return functionalSymbol
  const text = `${device.category ?? ''} ${device.name ?? ''} ${device.tag ?? ''}`.toLowerCase()
  if (text.trim() === '') return 'load'
  for (const rule of RULES) {
    if (rule.words.some((word) => text.includes(word.toLowerCase()))) return rule.kind
  }
  return 'load'
}

/** 节点类型 + 挂载设备 → 图上的符号类别。 */
export function symbolOfNode(node: {
  kind: string
  device?: DeviceLike
}): SymbolKind {
  if (node.kind === 'fuse') return 'fuse'
  if (node.kind === 'ground') return 'ground'
  if (node.kind === 'splice') return 'connector'
  const kind = classifyDevice(node.device)
  return kind === '' ? 'connector' : kind
}

export function symbolLabel(kind: SymbolKind): string {
  return SYMBOL_SPECS[kind].label
}
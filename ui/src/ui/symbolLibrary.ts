/**
 * 原理图符号库数据与纯函数（方案 B 检视工作台 + 符号绘制器共用）。
 *
 * 内置 17 个 GB/T 4728 摘编符号写在这里（只读）；用户绘制的符号走
 * `symbols_list` 从 `data/symbol_library.json` 读出来，以 `elements` 矢量图元
 * 存盘，渲染时由 `symbolInner()` 拼成 SVG。
 */

export type SymbolStatus = '启用' | '待审核' | '草稿' | '已停用'

export interface SymbolElement {
  kind: 'line' | 'polyline' | 'rect' | 'circle' | 'arc' | 'text'
  x?: number
  y?: number
  x2?: number
  y2?: number
  w?: number
  h?: number
  r?: number
  points?: [number, number][]
  text?: string
  size?: number
  sweep?: number
}

export interface SymbolPin {
  code: string
  name: string
  defaultTarget: string
}

export interface SymbolDef {
  id: string
  name: string
  en: string
  category: string
  standard: string
  clause: string
  status: SymbolStatus
  source: string
  usage: number
  version: string
  description: string
  keywords: string[]
  pins: SymbolPin[]
  /** 2.2 参数化画法模板：'' / relay / switch / fuseBox / twoTerminal / multiPin。 */
  template?: string
  /** 内置符号的内联 SVG 内容；自定义符号由 elements 生成。 */
  svg?: string
  elements?: SymbolElement[]
  createdAt?: string
  updatedAt?: string
}

export const STATUS_OPTIONS: SymbolStatus[] = ['启用', '待审核', '草稿', '已停用']

export const STATUS_CLASS: Record<SymbolStatus, string> = {
  启用: 'ok',
  待审核: 'warn',
  草稿: 'draft',
  已停用: ''
}

export const STATUS_DOT: Record<SymbolStatus, string> = {
  启用: 'st-enable',
  待审核: 'st-review',
  草稿: 'st-draft',
  已停用: 'st-off'
}

export const SYMBOL_CATEGORIES = [
  '保护器件',
  '接地与电源',
  '控制与开关',
  '负载执行',
  '控制单元',
  '连接器件',
  '自定义'
]

const B = (
  id: string,
  name: string,
  en: string,
  category: string,
  standard: string,
  clause: string,
  status: SymbolStatus,
  usage: number,
  version: string,
  keywords: string[],
  description: string,
  pins: [string, string, string][],
  svg: string,
  template?: string
): SymbolDef => ({
  id,
  name,
  en,
  category,
  standard,
  clause,
  status,
  source: '内置',
  usage,
  version,
  description,
  keywords,
  pins: pins.map(([code, n, defaultTarget]) => ({ code, name: n, defaultTarget })),
  template: template ?? '',
  svg
})

export const BUILTIN_SYMBOLS: SymbolDef[] = [
  B('connector', '接插件', 'Connector', '连接器件', 'GB/T 4728.2', '02-17-01', '启用', 214, 'v2.0',
    ['接插件', '插头', '插座', 'connector', '插接器'],
    '矩形外框内四孔位示意，两端引线；原理图里孔位展开仍用孔位表框。',
    [['1', '孔位 1', '—'], ['2', '孔位 2', '—']],
    '<line x1="2" y1="9" x2="5" y2="9"/><rect x="5" y="5" width="14" height="14" rx="1.5"/><circle cx="9" cy="9" r="1.2" fill="currentColor"/><circle cx="15" cy="9" r="1.2" fill="currentColor"/><circle cx="9" cy="15" r="1.2" fill="currentColor"/><circle cx="15" cy="15" r="1.2" fill="currentColor"/><line x1="19" y1="15" x2="22" y2="15"/>'),
  B('fuse', '保险丝', 'Fuse', '保护器件', 'GB/T 4728.7', '07-13-01', '启用', 126, 'v1.4',
    ['保险丝', '熔断器', 'fuse', '过流保护'],
    '矩形框加贯穿线，两端为接线端；用于保护支路过流。',
    [['A', '进线端', '—'], ['B', '出线端', '负载侧']],
    '<line x1="2" y1="12" x2="6" y2="12"/><rect x="6" y="7" width="12" height="10" rx="1"/><line x1="6" y1="12" x2="18" y2="12"/><line x1="18" y1="12" x2="22" y2="12"/>'),
  B('ground', '搭铁点', 'Ground', '接地与电源', 'GB/T 4728.2', '02-15-01', '启用', 94, 'v1.3',
    ['搭铁', '接地', '负极', 'ground', 'gnd'],
    '一竖三横递减，横线长度自上而下缩短；对应车身搭铁点。',
    [['—', '搭铁连接', '车身地']],
    '<line x1="12" y1="3" x2="12" y2="12"/><line x1="5" y1="12" x2="19" y2="12"/><line x1="8" y1="16" x2="16" y2="16"/><line x1="10.5" y1="20" x2="13.5" y2="20"/>'),
  B('junction', '并接点', 'Junction', '连接器件', 'GB/T 4728.2', '02-18-01', '启用', 88, 'v1.0',
    ['并接点', '节点', 'junction', '分支'],
    '紫色双圆 ◎，与 LG-03 约定一致；多条导线在此电气连通。',
    [['—', '并接中心', '—']],
    '<circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1.8" fill="currentColor"/>'),
  B('relay', '继电器', 'Relay', '控制与开关', 'GB/T 4728.7', '07-15-01', '启用', 72, 'v1.5',
    ['继电器', 'relay', '线圈', '触点'],
    '左侧为线圈矩形，右侧为常开触点与公共端，用于小电流控制大电流。',
    [['86', '线圈 +', '控制端'], ['85', '线圈 −', '搭铁'], ['30', '公共端', '电源'], ['87', '常开端', '负载']],
    '<line x1="6.5" y1="3" x2="6.5" y2="8"/><rect x="3" y="8" width="7" height="9" rx="1"/><line x1="6.5" y1="17" x2="6.5" y2="21"/><line x1="14" y1="5" x2="14" y2="11"/><line x1="14" y1="11" x2="19.5" y2="6.5"/><circle cx="14" cy="11" r="1.1" fill="currentColor"/><circle cx="20" cy="6" r="1.1" fill="currentColor"/><line x1="14" y1="15" x2="14" y2="21"/>',
    'relay'),
  B('load', '通用负载', 'Load', '负载执行', 'GB/T 4728.2', '02-03-01', '启用', 67, 'v1.0',
    ['负载', '执行器', 'load', '未分类'],
    '未细分设备的默认矩形框，占位用；明确类型后应换为专用符号。',
    [['1', '进线端', '—'], ['2', '出线端', '—']],
    '<line x1="2" y1="12" x2="5" y2="12"/><rect x="5" y="5" width="14" height="14" rx="1"/><line x1="19" y1="12" x2="22" y2="12"/>'),
  B('switch', '开关', 'Switch', '控制与开关', 'GB/T 4728.7', '07-10-01', '启用', 58, 'v1.2',
    ['开关', 'switch', '触点'],
    '动触点斜臂处于断开状态，两个实心圆为固定触点。',
    [['1', '进线端', '—'], ['2', '出线端', '—']],
    '<line x1="2" y1="13" x2="5" y2="13"/><circle cx="6" cy="13" r="1.4" fill="currentColor"/><line x1="7" y1="12" x2="17" y2="6"/><circle cx="18" cy="13" r="1.4" fill="currentColor"/><line x1="19" y1="13" x2="22" y2="13"/>',
    'switch'),
  B('push', '按钮开关', 'Push Button', '控制与开关', 'GB/T 4728.7', '07-10-03', '启用', 44, 'v1.1',
    ['按钮', '按键', 'push', 'button'],
    '在开关符号上增加顶部操作杆与按钮帽，常开型。',
    [['1', '进线端', '—'], ['2', '出线端', '—']],
    '<line x1="2" y1="13" x2="5" y2="13"/><circle cx="6" cy="13" r="1.4" fill="currentColor"/><line x1="7" y1="12" x2="17" y2="6"/><circle cx="18" cy="13" r="1.4" fill="currentColor"/><line x1="19" y1="13" x2="22" y2="13"/><line x1="12" y1="2" x2="12" y2="7"/><line x1="9" y1="2" x2="15" y2="2"/>'),
  B('lamp', '灯 / 照明', 'Lamp', '负载执行', 'GB/T 4728.8', '08-03-01', '启用', 39, 'v1.2',
    ['灯', '照明', '大灯', 'lamp', 'light'],
    '圆圈内叉号，表示照明灯、指示灯等发光负载。',
    [['1', '进线端', '—'], ['2', '出线端', '搭铁']],
    '<line x1="2" y1="12" x2="5" y2="12"/><circle cx="12" cy="12" r="7"/><line x1="7.5" y1="7.5" x2="16.5" y2="16.5"/><line x1="16.5" y1="7.5" x2="7.5" y2="16.5"/><line x1="19" y1="12" x2="22" y2="12"/>'),
  B('battery', '蓄电池', 'Battery', '接地与电源', 'GB/T 4728.2', '02-01-01', '启用', 31, 'v1.1',
    ['蓄电池', '电瓶', 'battery', '电源'],
    '长短平行线交替表示直流电源，长线为正极、短线为负极。',
    [['+', '正极', 'KL30'], ['−', '负极', '搭铁']],
    '<line x1="2" y1="12" x2="6" y2="12"/><line x1="22" y1="12" x2="18" y2="12"/><line x1="6" y1="7" x2="6" y2="17" stroke-width="2.4"/><line x1="10" y1="9.5" x2="10" y2="14.5" stroke-width="1.6"/><line x1="14" y1="7" x2="14" y2="17" stroke-width="2.4"/><line x1="18" y1="9.5" x2="18" y2="14.5" stroke-width="1.6"/>'),
  B('sensor', '传感器', 'Sensor', '控制单元', 'GB/T 4728.2', '02-24-01', '启用', 27, 'v1.1',
    ['传感器', 'sensor', '信号', '探头'],
    '矩形敏感元件，左侧单线引入，右侧箭头表示信号输出。',
    [['1', '电源', 'KL30'], ['2', '搭铁', 'GND'], ['3', '信号', '信号线']],
    '<line x1="2" y1="12" x2="4" y2="12"/><rect x="4" y="8" width="12" height="8" rx="1.5"/><line x1="16" y1="12" x2="20" y2="12"/><path d="M20 12l2-1.8M20 12l2 1.8"/><line x1="8" y1="8" x2="8" y2="5"/><line x1="12" y1="8" x2="12" y2="5"/>'),
  B('motor', '电机 / 泵', 'Motor', '负载执行', 'GB/T 4728.6', '06-02-01', '启用', 22, 'v1.0',
    ['电机', '马达', '泵', '风扇', 'motor', 'pump'],
    '圆圈内字母 M，表示电动机、油泵、风扇电机等旋转负载。',
    [['1', '进线端', '—'], ['2', '出线端', '搭铁']],
    '<line x1="2" y1="12" x2="5" y2="12"/><circle cx="12" cy="12" r="7"/><path d="M8.5 16V8l3.5 5 3.5-5v8"/><line x1="19" y1="12" x2="22" y2="12"/>'),
  B('breaker', '断路器', 'Circuit Breaker', '保护器件', 'GB/T 4728.7', '07-13-02', '启用', 18, 'v1.2',
    ['断路器', '空开', 'breaker'],
    '手动复位的过流保护器件，图形为矩形框内加斜向动触臂。',
    [['1', '进线端', '—'], ['2', '出线端', '负载侧']],
    '<line x1="2" y1="12" x2="6" y2="12"/><rect x="6" y="7" width="12" height="10" rx="1"/><line x1="9" y1="14" x2="15" y2="10"/><line x1="18" y1="12" x2="22" y2="12"/>'),
  B('controller', '控制器 / ECU', 'Controller', '控制单元', 'GB/T 4728.2', '02-23-01', '启用', 12, 'v1.1',
    ['控制器', 'ecu', '控制单元', '模块', '电脑'],
    '矩形框加引脚，表示整车控制器、车身控制器或独立控制模块。',
    [['A1', '电源', 'KL30'], ['A2', '搭铁', 'GND'], ['B1', 'CAN_H', '总线'], ['B2', 'CAN_L', '总线']],
    '<line x1="2" y1="8" x2="5" y2="8"/><line x1="2" y1="12" x2="5" y2="12"/><line x1="2" y1="16" x2="5" y2="16"/><rect x="5" y="4" width="14" height="16" rx="1.5"/><line x1="19" y1="8" x2="22" y2="8"/><line x1="19" y1="16" x2="22" y2="16"/><text x="12" y="13.2" text-anchor="middle" font-size="4.4" fill="currentColor" stroke="none" font-weight="700">ECU</text>'),
  B('horn', '喇叭 / 蜂鸣器', 'Horn', '负载执行', 'GB/T 4728.8', '08-06-02', '待审核', 5, 'v0.6',
    ['喇叭', '蜂鸣器', 'horn', 'buzzer'],
    '号筒形发声器件，右侧声波弧线表示音频输出。',
    [['1', '正极', '控制端'], ['2', '负极', '搭铁']],
    '<line x1="2" y1="12" x2="4" y2="12"/><path d="M4 9.5v5h4l7 4V5.5l-7 4H4z"/><path d="M18 9c1.5 1 1.5 5 0 6M20.5 7c3 2 3 8 0 10"/>'),
  B('solenoid', '电磁阀', 'Solenoid Valve', '控制与开关', 'GB/T 4728.7', '07-16-04', '草稿', 3, 'v0.2',
    ['电磁阀', 'solenoid', '阀'],
    '矩形线圈加阀芯箭头，用于气路 / 液路执行元件的电气驱动端。',
    [['1', '线圈 +', '控制端'], ['2', '线圈 −', '搭铁']],
    '<rect x="5" y="8" width="14" height="8" rx="1"/><line x1="2" y1="12" x2="5" y2="12"/><line x1="19" y1="12" x2="22" y2="12"/><path d="M8 12h8M8 12l-2-1.8v3.6M16 12l2-1.8v3.6"/>'),
  B('thermistor', '热敏电阻', 'Thermistor', '保护器件', 'GB/T 4728.4', '04-02-03', '已停用', 0, 'v0.9',
    ['热敏', '电阻', 'thermistor', '温度'],
    '电阻矩形加斜线与温度脚标；已由温度传感器符号取代，停止在新图中使用。',
    [['1', '进线端', '—'], ['2', '出线端', '—']],
    '<line x1="2" y1="12" x2="5" y2="12"/><rect x="5" y="6" width="14" height="12" rx="1"/><line x1="19" y1="12" x2="22" y2="12"/><path d="M8 16l8-8"/><line x1="16" y1="13.5" x2="16" y2="16" stroke-width="1.4"/>'),
  B('diode', '二极管', 'Diode', '保护器件', 'GB/T 4728.5', '05-03-01', '启用', 14, 'v1.0',
    ['二极管', 'diode', '单向', '续流'],
    '三角箭头指向竖线（阴极），两端引线；用于续流、防反接与单向隔离。',
    [['A', '阳极', '控制端'], ['K', '阴极', '负载侧']],
    '<line x1="2" y1="12" x2="7" y2="12"/><path d="M7 7l8 5-8 5z"/><line x1="15" y1="7" x2="15" y2="17"/><line x1="15" y1="12" x2="22" y2="12"/>'),
  B('led', '发光二极管', 'LED', '负载执行', 'GB/T 4728.8', '08-05-01', '启用', 9, 'v1.0',
    ['LED', '指示灯', '发光二极管', 'led'],
    '二极管符号加两条向外箭头表示发光；用于仪表 / 开关指示灯。',
    [['A', '阳极', '控制端'], ['K', '阴极', '搭铁']],
    '<line x1="2" y1="12" x2="7" y2="12"/><path d="M7 7l8 5-8 5z"/><line x1="15" y1="7" x2="15" y2="17"/><line x1="15" y1="12" x2="22" y2="12"/><path d="M10 5l-2-2M14 5l-2-2"/>'),
  B('fuse-box', '配电盒 / 保险丝盒', 'Fuse Box', '保护器件', 'GB/T 4728.7', '07-13-10', '启用', 6, 'v1.0',
    ['配电盒', '保险丝盒', 'fuse box', 'PDM'],
    '虚线框内排列保险丝与继电器槽位，左侧进线；盒体内部结构在电源接地页维护。',
    [['IN', '上游进线', 'BAT'], ['OUT', '输出', '负载']],
    '<line x1="1" y1="12" x2="4" y2="12"/><rect x="4" y="4" width="17" height="16" rx="1.5" stroke-dasharray="2 1.5"/><rect x="7" y="7" width="4" height="3" rx="0.6"/><rect x="7" y="13" width="4" height="3" rx="0.6"/><line x1="13" y1="8.5" x2="18" y2="8.5"/><line x1="15.5" y1="6" x2="15.5" y2="11"/><line x1="13" y1="14.5" x2="18" y2="14.5"/><line x1="21" y1="12" x2="23" y2="12"/>',
    'fuseBox')
]

/** 参数化模板选项（自定义符号可选）。 */
export const SYMBOL_TEMPLATES = [
  { value: '', label: '无（自由绘制）' },
  { value: 'relay', label: '继电器（线圈 + 触点）' },
  { value: 'switch', label: '开关（多档位）' },
  { value: 'fuseBox', label: '配电盒（盒体 + 槽位）' },
  { value: 'twoTerminal', label: '两端子器件' },
  { value: 'multiPin', label: '多端子模块' }
]

/** 用户保存的自定义符号来自磁盘，字段可能不全；补默认值后使用。 */
export function normalizeCustomSymbol(raw: SymbolDef): SymbolDef {
  return {
    ...raw,
    name: raw.name ?? '',
    en: raw.en ?? '',
    category: raw.category || '自定义',
    standard: raw.standard ?? '',
    clause: raw.clause ?? '',
    status: raw.status || '草稿',
    source: raw.source || '项目自定义',
    usage: raw.usage ?? 0,
    version: raw.version || 'v0.1',
    description: raw.description ?? '',
    keywords: Array.isArray(raw.keywords) ? raw.keywords : [],
    pins: Array.isArray(raw.pins) ? raw.pins : [],
    template: raw.template ?? '',
    elements: Array.isArray(raw.elements) ? raw.elements : []
  }
}

/** 内置 + 自定义合并；自定义同 id 覆盖内置。 */
export function mergeSymbols(builtin: SymbolDef[], custom: SymbolDef[]): SymbolDef[] {
  const map = new Map<string, SymbolDef>()
  for (const s of builtin) map.set(s.id, s)
  for (const raw of custom) {
    const s = normalizeCustomSymbol(raw)
    if (s.id) map.set(s.id, s)
  }
  return [...map.values()]
}

/** 去掉多余小数位，减小落盘 / SVG 文本体积。 */
export function num(v: number): string {
  return String(Math.round(v * 100) / 100)
}

function escapeXml(text: string): string {
  return text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] ?? c)
}

/** 单个图元 → SVG 片段（24×24 坐标系）。 */
export function elementMarkup(el: SymbolElement): string {
  const x = el.x ?? 0
  const y = el.y ?? 0
  switch (el.kind) {
    case 'line':
      return `<line x1="${num(x)}" y1="${num(y)}" x2="${num(el.x2 ?? 0)}" y2="${num(el.y2 ?? 0)}"/>`
    case 'rect': {
      const w = Math.max(0, el.w ?? 0)
      const h = Math.max(0, el.h ?? 0)
      return `<rect x="${num(x)}" y="${num(y)}" width="${num(w)}" height="${num(h)}" rx="0.6"/>`
    }
    case 'circle':
      return `<circle cx="${num(x)}" cy="${num(y)}" r="${num(Math.max(0, el.r ?? 0))}"/>`
    case 'polyline': {
      const pts = (el.points ?? []).map((p) => `${num(p[0])},${num(p[1])}`).join(' ')
      return pts ? `<polyline points="${pts}" fill="none"/>` : ''
    }
    case 'arc': {
      const x2 = el.x2 ?? 0
      const y2 = el.y2 ?? 0
      const r = Math.max(0.01, Math.hypot(x2 - x, y2 - y) / 2)
      const sweep = (el.sweep ?? 1) < 0 ? 0 : 1
      return `<path d="M ${num(x)} ${num(y)} A ${num(r)} ${num(r)} 0 0 ${sweep} ${num(x2)} ${num(y2)}" fill="none"/>`
    }
    case 'text': {
      const size = el.size ?? 5
      return `<text x="${num(x)}" y="${num(y)}" text-anchor="middle" font-size="${num(size)}" fill="currentColor" stroke="none" font-weight="700">${escapeXml(el.text ?? '')}</text>`
    }
    default:
      return ''
  }
}

/** 符号的 SVG 内联内容：内置用 svg，自定义由 elements 生成。 */
export function symbolInner(sym: SymbolDef): string {
  if (sym.svg) return sym.svg
  return (sym.elements ?? []).map(elementMarkup).join('')
}

/** 完整 `<svg>` 标签字符串（用于导出 / 画布预览缩略图）。 */
export function symbolSvgTag(sym: SymbolDef, cls = '', extraStyle = ''): string {
  return `<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"${extraStyle ? ` style="${extraStyle}"` : ''}>${symbolInner(sym)}</svg>`
}

/** 新建自定义符号的空草稿。 */
export function emptySymbolDraft(id?: string): SymbolDef {
  return {
    id: id ?? newCustomId(),
    name: '',
    en: '',
    category: '自定义',
    standard: '项目约定',
    clause: '',
    status: '草稿',
    source: '项目自定义',
    usage: 0,
    version: 'v0.1',
    description: '',
    keywords: [],
    template: '',
    pins: [],
    elements: []
  }
}

export function newCustomId(): string {
  const rand = Math.random().toString(36).slice(2, 6)
  return `custom-${Date.now().toString(36)}-${rand}`
}

/** 关键词文本 ↔ 数组（中英文逗号 / 顿号 / 空格分隔）。 */
export function splitKeywords(text: string): string[] {
  return [...new Set(text.split(/[,，、\s]+/).map((s) => s.trim()).filter(Boolean))]
}

export function joinKeywords(words: string[]): string {
  return words.join('、')
}

/** 自定义符号的元素清洗（坐标限制在 0–24，便于后端校验通过）。 */
export function clampCoord(v: number): number {
  return Math.max(0, Math.min(24, v))
}

export function roundHalf(v: number): number {
  return Math.round(v * 2) / 2
}

export type SymbolSort = 'usage' | 'name' | 'standard'

export interface SymbolFilterOptions {
  query?: string
  category?: string
  status?: string
  sort?: SymbolSort
}

/** 符号库检索 / 筛选 / 排序（纯函数）。 */
export function filterSymbols(list: SymbolDef[], opts: SymbolFilterOptions = {}): SymbolDef[] {
  const tokens = (opts.query ?? '')
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
  const category = opts.category && opts.category !== '全部' ? opts.category : ''
  const status = opts.status && opts.status !== '全部' ? opts.status : ''
  const rows = list.filter((sym) => {
    if (category && sym.category !== category) return false
    if (status && sym.status !== status) return false
    if (tokens.length === 0) return true
    const hay = [
      sym.name,
      sym.en,
      sym.id,
      sym.category,
      sym.standard,
      sym.clause,
      sym.description,
      ...(sym.keywords ?? [])
    ]
      .join(' ')
      .toLowerCase()
    return tokens.every((t) => hay.includes(t))
  })
  const sort = opts.sort ?? 'usage'
  return rows.slice().sort((a, b) => {
    if (sort === 'name') return a.name.localeCompare(b.name, 'zh-Hans-CN')
    if (sort === 'standard') {
      return (a.standard || '').localeCompare(b.standard || '') || a.clause.localeCompare(b.clause)
    }
    return b.usage - a.usage || a.name.localeCompare(b.name, 'zh-Hans-CN')
  })
}
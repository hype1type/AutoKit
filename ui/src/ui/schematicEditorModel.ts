/**
 * 原理图绘制模式纯几何与文档模型：固定符号卡片、引脚锚点、正交走线、命中测试。
 *
 * 与后端 `carre_core::schematic_editor::geometry` 保持同一口径；
 * 画布只按这份模型绘制，回写网络时后端用同一公式推导连接点并网。
 */
import type {
  NodeRotation,
  SchematicNode,
  SchematicPage,
  SchematicPoint,
  SchematicPaper,
  SchematicWire
} from '../api/schematicEditor'
import type { SymbolDef } from './symbolLibrary'

export const NODE_WIDTH = 46
export const NODE_HEIGHT = 30
export const PIN_STEP = 5
export const GRID_STEP = 5

export const PAPER_SIZES: Record<SchematicPaper, { width: number; height: number; label: string }> = {
  'A3-landscape': { width: 420, height: 297, label: 'A3 横向' },
  'A3-portrait': { width: 297, height: 420, label: 'A3 竖向' }
}

export function paperSize(paper: SchematicPaper): { width: number; height: number } {
  const info = PAPER_SIZES[paper] ?? PAPER_SIZES['A3-landscape']
  return { width: info.width, height: info.height }
}

export function snap(value: number): number {
  const snapped = Math.round(value / GRID_STEP) * GRID_STEP
  return snapped === 0 ? 0 : snapped
}

export function normalizeRotation(value: number): NodeRotation {
  const next = ((Math.round(value / 90) * 90) % 360 + 360) % 360
  return next as NodeRotation
}

export function splitPinSides(total: number): [number, number] {
  if (total <= 0) return [0, 0]
  const left = Math.ceil(total / 2)
  return [left, total - left]
}

export function pinAnchorLocal(node: SchematicNode, pinId: string): SchematicPoint | null {
  const index = node.pins.indexOf(pinId)
  if (index < 0) return null
  const [left, right] = splitPinSides(node.pins.length)
  const isLeft = index < left
  const sideIndex = isLeft ? index : index - left
  const sideCount = isLeft ? left : right
  const offset = sideCount <= 1 ? 0 : (sideIndex - (sideCount - 1) / 2) * PIN_STEP
  return { x: isLeft ? -NODE_WIDTH / 2 : NODE_WIDTH / 2, y: offset }
}

export function localToWorld(node: SchematicNode, local: SchematicPoint): SchematicPoint {
  const x = node.mirror ? -local.x : local.x
  const y = local.y
  const rotation = normalizeRotation(node.rotation)
  const rotated =
    rotation === 90
      ? { x: -y, y: x }
      : rotation === 180
        ? { x: -x, y: -y }
        : rotation === 270
          ? { x: y, y: -x }
          : { x, y }
  return { x: node.x + rotated.x, y: node.y + rotated.y }
}

export function worldToLocal(node: SchematicNode, world: SchematicPoint): SchematicPoint {
  const dx = world.x - node.x
  const dy = world.y - node.y
  const rotation = normalizeRotation(node.rotation)
  const unrotated =
    rotation === 90
      ? { x: dy, y: -dx }
      : rotation === 180
        ? { x: -dx, y: -dy }
        : rotation === 270
          ? { x: -dy, y: dx }
          : { x: dx, y: dy }
  return { x: node.mirror ? -unrotated.x : unrotated.x, y: unrotated.y }
}

export function pinAnchor(node: SchematicNode, pinId: string): SchematicPoint | null {
  const local = pinAnchorLocal(node, pinId)
  return local ? localToWorld(node, local) : null
}

export function findNode(page: SchematicPage, id: string): SchematicNode | undefined {
  return page.nodes.find((node) => node.id === id)
}

/** 导线完整折线：起点锚点 + 拐点 + 终点锚点，始终走正交线。 */
export function wirePolyline(page: SchematicPage, wire: SchematicWire): SchematicPoint[] {
  const from = findNode(page, wire.from.nodeId)
  const to = findNode(page, wire.to.nodeId)
  if (!from || !to) return []
  const start = pinAnchor(from, wire.from.pinId)
  const end = pinAnchor(to, wire.to.pinId)
  if (!start || !end) return []
  return orthogonalPath(start, wire.points ?? [], end)
}

export function orthogonalPath(
  start: SchematicPoint,
  waypoints: SchematicPoint[],
  end: SchematicPoint
): SchematicPoint[] {
  const out: SchematicPoint[] = [start]
  if (!waypoints.length) {
    const midX = (start.x + end.x) / 2
    out.push({ x: midX, y: start.y }, { x: midX, y: end.y }, end)
    return dedupePoints(out)
  }
  let prev = start
  for (const wp of waypoints) {
    out.push({ x: wp.x, y: prev.y }, { x: wp.x, y: wp.y })
    prev = wp
  }
  out.push({ x: end.x, y: prev.y }, end)
  return dedupePoints(out)
}

function dedupePoints(points: SchematicPoint[]): SchematicPoint[] {
  return points.filter((point, index) => {
    if (index === 0) return true
    const prev = points[index - 1]
    return Math.abs(prev.x - point.x) > 1e-6 || Math.abs(prev.y - point.y) > 1e-6
  })
}

export function polylineMidpoint(points: SchematicPoint[]): SchematicPoint {
  if (!points.length) return { x: 0, y: 0 }
  return points[Math.floor(points.length / 2)]
}

export function hitNode(page: SchematicPage, point: SchematicPoint): SchematicNode | null {
  for (let i = page.nodes.length - 1; i >= 0; i -= 1) {
    const node = page.nodes[i]
    const local = worldToLocal(node, point)
    if (Math.abs(local.x) <= NODE_WIDTH / 2 && Math.abs(local.y) <= NODE_HEIGHT / 2) {
      return node
    }
  }
  return null
}

export function distanceToSegment(
  point: SchematicPoint,
  a: SchematicPoint,
  b: SchematicPoint
): number {
  const dx = b.x - a.x
  const dy = b.y - a.y
  const len2 = dx * dx + dy * dy
  if (len2 < 1e-9) return Math.hypot(point.x - a.x, point.y - a.y)
  const t = Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / len2))
  return Math.hypot(point.x - (a.x + t * dx), point.y - (a.y + t * dy))
}

export function hitWire(page: SchematicPage, point: SchematicPoint, tolerance = 2.2): SchematicWire | null {
  for (let i = page.wires.length - 1; i >= 0; i -= 1) {
    const wire = page.wires[i]
    const points = wirePolyline(page, wire)
    for (let j = 0; j < points.length - 1; j += 1) {
      if (distanceToSegment(point, points[j], points[j + 1]) <= tolerance) return wire
    }
  }
  return null
}

export function hitJunction(
  page: SchematicPage,
  point: SchematicPoint,
  tolerance = 3
): SchematicPage['junctions'][number] | null {
  for (let i = page.junctions.length - 1; i >= 0; i -= 1) {
    const j = page.junctions[i]
    if (Math.hypot(point.x - j.x, point.y - j.y) <= tolerance) return j
  }
  return null
}

const KIND_BY_SYMBOL: Record<string, string> = {
  battery: 'battery',
  fuse: 'fuse',
  'fuse-main': 'fuse',
  'fuse-slow': 'fuse',
  'fuse-box': 'fuse',
  'fusible-link': 'fuse',
  breaker: 'breaker',
  'ptc-fuse': 'fuse',
  'thermal-fuse': 'fuse',
  switch: 'switch',
  'switch-spdt': 'switch',
  'switch-nc': 'switch',
  push: 'switch',
  'push-nc': 'switch',
  'ignition-switch': 'switch',
  'combination-switch': 'switch',
  'brake-switch': 'switch',
  lamp: 'lamp',
  led: 'lamp',
  motor: 'motor',
  horn: 'horn',
  relay: 'relay',
  sensor: 'sensor',
  thermistor: 'sensor',
  controller: 'controller',
  diode: 'diode',
  tvs: 'diode',
  solenoid: 'solenoid',
  ground: 'ground',
  kl30: 'kl30',
  kl15: 'kl15',
  kl31: 'ground',
  dcdc: 'dcdc',
  alternator: 'alternator'
}

export function symbolKind(symbol: SymbolDef): string {
  if (KIND_BY_SYMBOL[symbol.id]) return KIND_BY_SYMBOL[symbol.id]
  if (symbol.template === 'relay') return 'relay'
  if (symbol.template === 'switch') return 'switch'
  if (symbol.template === 'fuseBox') return 'fuse'
  if (symbol.category === '保护器件') return 'fuse'
  if (symbol.category === '控制与开关') return 'switch'
  if (symbol.category === '负载执行') return 'load'
  if (symbol.category === '控制单元') return 'controller'
  if (symbol.category === '传感器') return 'sensor'
  return 'load'
}

const PORTS_BY_KIND: Record<string, string[]> = {
  battery: ['B+', 'B-'],
  source: ['B+', 'B-'],
  kl30: ['B+'],
  kl15: ['B+'],
  alternator: ['B+', 'D+', 'B-'],
  dcdc: ['IN', 'OUT', 'GND'],
  fuse: ['IN', 'OUT'],
  breaker: ['IN', 'OUT'],
  switch: ['1', '2'],
  relay: ['86', '85', '30', '87'],
  lamp: ['+', '-'],
  motor: ['+', '-'],
  horn: ['+', '-'],
  solenoid: ['+', '-'],
  load: ['PWR', 'GND'],
  module: ['PWR', 'GND', 'IN1', 'OUT1'],
  controller: ['PWR', 'GND', 'IN1', 'OUT1'],
  sensor: ['PWR', 'GND', 'SIG'],
  diode: ['A', 'K'],
  ground: []
}

export function symbolPins(symbol: SymbolDef): string[] {
  const raw = (symbol.pins ?? []).map((pin, index) => {
    const code = (pin.code ?? '').trim()
    return code || `P${index + 1}`
  })
  return raw.length ? raw : ['1', '2']
}

/** 新节点默认的功能端口映射；用户仍可在属性面板里逐引脚修改。 */
export function defaultPinBindings(symbol: SymbolDef, kind = symbolKind(symbol)): Record<string, string> {
  const pins = symbolPins(symbol)
  const ports = PORTS_BY_KIND[kind] ?? []
  const out: Record<string, string> = {}
  pins.forEach((pin, index) => {
    if (kind === 'ground') return
    const direct = ports.includes(pin) ? pin : undefined
    out[pin] = direct ?? ports[index] ?? `P${index + 1}`
  })
  return out
}

const REF_PREFIX: Record<string, string> = {
  battery: 'BT',
  alternator: 'G',
  dcdc: 'U',
  source: 'BT',
  fuse: 'FU',
  breaker: 'QF',
  switch: 'S',
  relay: 'K',
  lamp: 'EL',
  motor: 'M',
  horn: 'HA',
  solenoid: 'YV',
  sensor: 'B',
  controller: 'ECU',
  diode: 'VD',
  load: 'R',
  ground: 'GND'
}

export function nextRef(page: SchematicPage, kind: string, existingTags: string[] = []): string {
  const prefix = REF_PREFIX[kind] ?? 'E'
  const candidates = [...page.nodes.map((node) => node.ref.trim()), ...existingTags.map((tag) => (tag ?? '').trim())]
  const numbers = candidates
    .map((ref) => {
      if (!ref.startsWith(prefix)) return 0
      const rest = ref.slice(prefix.length)
      return /^\d+$/.test(rest) ? Number(rest) : 0
    })
    .filter((value) => value > 0)
  return `${prefix}${Math.max(0, ...numbers) + 1}`
}

export function nextId(prefix: string, used: string[]): string {
  const max = used.reduce((acc, id) => {
    if (!id.startsWith(prefix)) return acc
    const n = Number(id.slice(prefix.length))
    return Number.isFinite(n) ? Math.max(acc, n) : acc
  }, 0)
  return `${prefix}${String(max + 1).padStart(4, '0')}`
}

export function createNodeFromSymbol(
  page: SchematicPage,
  symbol: SymbolDef,
  x: number,
  y: number,
  existingTags: string[] = []
): SchematicNode {
  const kind = symbolKind(symbol)
  const id = nextId('node-', page.nodes.map((node) => node.id))
  return {
    id,
    symbolId: symbol.id,
    kind,
    ref: kind === 'ground' ? 'GND' : nextRef(page, kind, existingTags),
    name: symbol.name,
    model: '',
    remark: '',
    x: snap(x),
    y: snap(y),
    rotation: 0,
    mirror: false,
    pins: symbolPins(symbol),
    pinBindings: defaultPinBindings(symbol, kind)
  }
}

export function createWire(page: SchematicPage, fromNodeId: string, fromPinId: string, toNodeId: string, toPinId: string): SchematicWire {
  return {
    id: nextId('wire-', page.wires.map((wire) => wire.id)),
    from: { nodeId: fromNodeId, pinId: fromPinId },
    to: { nodeId: toNodeId, pinId: toPinId },
    points: [],
    net: '',
    style: ''
  }
}

export function emptyPage(projectId: string, harnessId: string, name: string, paper: SchematicPaper = 'A3-landscape'): SchematicPage {
  return {
    id: '',
    projectId,
    harnessId,
    name,
    paper,
    titleBlock: {
      title: name,
      number: '',
      version: 'v1.0',
      designer: '',
      checker: '',
      approver: '',
      date: ''
    },
    nodes: [],
    wires: [],
    junctions: [],
    netLabels: [],
    annotations: [],
    bindings: { nodes: {}, pins: {}, wires: {} },
    updatedAt: ''
  }
}

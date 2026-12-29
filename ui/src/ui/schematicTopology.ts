/**
 * 共享电气拓扑口径：器件功能端口 key、显式逻辑导线端点。
 *
 * A3 图纸 / 泳道、器件电路图、电气连通模型都从同一套 key 读端口，
 * 避免某个视图自己拼 `device:port` 字符串导致互相认不出来。
 */
import type { DeviceFunctional, LogicalWireRow } from '../api/harness'

/** 器件功能端口在网络里的节点 key：端口成为正式电气节点，不只是一段挂接说明。 */
export function devicePortKey(deviceId: string, portId: string): string {
  return `port:${deviceId}:${portId}`
}

/** 解析 `port:<deviceId>:<portId>`；兼容端口 id 里带冒号的旧数据。 */
export function parseDevicePortKey(key: string): { deviceId: string; portId: string } | null {
  if (!key.startsWith('port:')) return null
  const rest = key.slice(5)
  const cut = rest.indexOf(':')
  if (cut <= 0 || cut === rest.length - 1) return null
  return { deviceId: rest.slice(0, cut), portId: rest.slice(cut + 1) }
}

/** 一条显式逻辑导线两端的端口 key。 */
export function logicalWirePortKeys(wire: LogicalWireRow): { from: string; to: string } {
  return {
    from: devicePortKey(wire.fromDevice, wire.fromPort),
    to: devicePortKey(wire.toDevice, wire.toPort)
  }
}

/** 显式逻辑导线涉及到的全部器件 id（去重、过滤空值）。 */
export function logicalWireDeviceIds(wires: LogicalWireRow[]): string[] {
  const ids: string[] = []
  const add = (id: string): void => {
    const text = (id || '').trim()
    if (text && !ids.includes(text)) ids.push(text)
  }
  for (const wire of wires) {
    add(wire.fromDevice)
    add(wire.toDevice)
  }
  return ids
}

/** 器件功能端口按 id 查找；没有功能定义返回空数组。 */
export function functionalPorts(functional?: DeviceFunctional | null) {
  return functional?.ports ?? []
}

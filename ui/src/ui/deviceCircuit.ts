/**
 * 器件级原理图模型：从电气连通模型再往前一步，把「器件功能端口」当成正式节点，
 * 把端口之间的物理网络、电源 → 保险丝 → 下游网络、搭铁，以及器件内部导通规则
 * （开关档位、继电器线圈/触点、保险丝 IN→OUT、二极管 A→K）整理成可渲染的图数据。
 *
 * 这一层不改后端存储，也不把内部导通强行并进物理网络：物理网络仍由
 * `buildElectricalModel` 的并查集决定，内部导通只表达「满足条件时这两个端口会通」。
 * 数据类型在 `deviceCircuitTypes.ts`，网络摘要 / 内部导通 / 连接关系在 `deviceCircuitParts.ts`。
 */

import type { FunctionalPort } from '../api/harness'
import type { ElectricalModel } from './electricalModel'
import { parseDevicePortKey } from './schematicTopology'
import { devicePortKey } from './electricalModel'
import { functionalKindLabel, functionalProblems } from './deviceFunctional'
import { resolveFeedUpstream } from './power'
import { isSourceRole, parsePortRef, portRoleLabel } from './powerPorts'
import type {
  CircuitBox,
  CircuitBoxFeed,
  CircuitDevice,
  CircuitFuse,
  CircuitFuseDownstream,
  CircuitGround,
  CircuitGroundUse,
  CircuitIssue,
  CircuitNet,
  CircuitPort,
  CircuitPortPeer,
  CircuitRail,
  DeviceCircuitModel
} from './deviceCircuitTypes'
import {
  buildCircuitBoxes,
  buildCircuitLinks,
  formatRating,
  makeCircuitBoxFeed,
  roleLabelOf,
  summarizeNet,
  type DeviceLite,
  type NetSummary
} from './deviceCircuitParts'

export * from './deviceCircuitTypes'

interface ResolvedCircuitPort {
  key: string
  label: string
  deviceId: string
  deviceTag: string
  deviceName: string
  portId: string
  role: string
  roleOk: boolean
}

/** 在已建好的器件端口里解析 `器件id:端口id`；找不到返回 null。 */
function resolveSourcePortInDevices(
  raw: string | null | undefined,
  devices: ReadonlyArray<CircuitDevice>
): ResolvedCircuitPort | null {
  const ref = parsePortRef(raw)
  if (!ref) return null
  const device = devices.find((item) => item.id === ref.deviceId)
  const port = device?.ports.find((item) => item.id === ref.portId)
  if (!device || !port) return null
  return {
    key: port.key,
    label: port.label,
    deviceId: device.id,
    deviceTag: device.tag,
    deviceName: device.name,
    portId: port.id,
    role: port.role,
    roleOk: isSourceRole(port.role)
  }
}

export interface DeviceCircuitOptions {
  /**
   * 只按当前线束范围展示：器件取 `model.harnessDeviceIds`（接插件 / 孔位绑定），
   * 保险丝、配电盒、搭铁和显式逻辑导线只保留与这些器件或本线束网络相关的部分。
   * 器件原理图页面开启；纯函数单测默认保持项目级口径。
   */
  harnessScoped?: boolean
}

export function buildDeviceCircuit(model: ElectricalModel, options: DeviceCircuitOptions = {}): DeviceCircuitModel {
  const scopeActive = !!options.harnessScoped && Array.isArray(model.harnessDeviceIds)
  const scopeDeviceIds = scopeActive ? new Set(model.harnessDeviceIds ?? []) : null
  const scopedDevices = scopeDeviceIds ? model.devices.filter((item) => scopeDeviceIds.has(item.id)) : model.devices
  const deviceById = new Map<string, DeviceLite>()
  for (const item of scopedDevices) {
    deviceById.set(item.id, {
      id: item.id,
      tag: item.tag,
      name: item.name,
      category: item.category,
      functional: item.functional
    })
  }

  const portNameByKey = new Map<string, string>()
  for (const device of scopedDevices) {
    for (const port of device.functional?.ports ?? []) {
      portNameByKey.set(devicePortKey(device.id, port.id), port.name || port.id)
    }
  }

  // 按线束口径时，绑定只保留本线束孔位（pin-*）和本线束器件的功能绑定；
  // 项目里其他线束器件的绑定不进入当前视图，避免带入其它器件 / 保险丝 / 搭铁的错误。
  const scopedBindings = (model.bindings ?? []).filter((binding) => {
    if (!scopeDeviceIds) return true
    if (binding.kind.startsWith('pin-')) return true
    const ref = parseDevicePortKey(binding.fromKey)
    return !!ref && scopeDeviceIds.has(ref.deviceId)
  })

  // 当前线束关联的保险丝 / 配电盒 / 接地点：
  // - 本线束孔位或本线束器件绑定的对象（含悬空，便于报缺失）
  // - 本线束网络里实际出现的对象（fuse.netIds/inNetIds、ground.netIds 非空）
  // - 本线束 fuseBox 器件绑定的盒子及盒内全部槽位保险丝
  const scopeFuseIds = new Set<string>()
  const scopeGroundIds = new Set<string>()
  const scopeBoxIds = new Set<string>()
  if (scopeDeviceIds) {
    const addFuseKey = (key: string) => {
      if (!key.startsWith('fuse:')) return
      const rest = key.slice('fuse:'.length)
      const cut = rest.lastIndexOf(':')
      const id = (cut > 0 ? rest.slice(0, cut) : rest).trim()
      if (id) scopeFuseIds.add(id)
    }
    const addGroundKey = (key: string) => {
      if (!key.startsWith('ground:')) return
      const id = key.slice('ground:'.length).trim()
      if (id) scopeGroundIds.add(id)
    }
    for (const binding of scopedBindings) {
      if (binding.kind === 'pin-fuse' || binding.kind === 'fuse-device-port') addFuseKey(binding.toKey)
      if (binding.kind === 'pin-ground' || binding.kind === 'ground-device-port') addGroundKey(binding.toKey)
    }
    for (const fuse of model.fuses) {
      if (fuse.netIds.length > 0 || fuse.inNetIds.length > 0) scopeFuseIds.add(fuse.id)
    }
    for (const ground of model.grounds) {
      if (ground.netIds.length > 0) scopeGroundIds.add(ground.id)
    }
    for (const device of scopedDevices) {
      const fn = device.functional
      if (!fn) continue
      const fuseId = (fn.fuseId ?? '').trim()
      const groundId = (fn.groundId ?? '').trim()
      const boxId = (fn.boxId ?? '').trim()
      if (fn.kind === 'fuse' && fuseId) scopeFuseIds.add(fuseId)
      if (fn.kind === 'ground' && groundId) scopeGroundIds.add(groundId)
      if (fn.kind === 'fuseBox' && boxId) {
        scopeBoxIds.add(boxId)
        for (const fuse of model.fuses) {
          if ((fuse.boxId ?? '').trim() === boxId) scopeFuseIds.add(fuse.id)
        }
      }
    }
    for (const fuse of model.fuses) {
      if (scopeFuseIds.has(fuse.id) && (fuse.boxId ?? '').trim()) scopeBoxIds.add((fuse.boxId ?? '').trim())
    }
  }
  const scopedFusesRaw = scopeDeviceIds ? model.fuses.filter((fuse) => scopeFuseIds.has(fuse.id)) : model.fuses
  const scopedGroundsRaw = scopeDeviceIds ? model.grounds.filter((ground) => scopeGroundIds.has(ground.id)) : model.grounds

  const scopedNets = scopeDeviceIds
    ? model.nets
        .map((net) => {
          const endpoints = net.endpoints.filter((endpoint) => {
            if (endpoint.kind === 'devicePort') {
              const deviceId = endpoint.deviceId || parseDevicePortKey(endpoint.key)?.deviceId || ''
              return scopeDeviceIds.has(deviceId)
            }
            if (endpoint.kind === 'fuse') {
              const key = endpoint.key || ''
              let id = ''
              if (key.startsWith('fuse:')) {
                const rest = key.slice('fuse:'.length)
                const cut = rest.lastIndexOf(':')
                id = (cut > 0 ? rest.slice(0, cut) : rest).trim()
              }
              return scopeFuseIds.has(id)
            }
            if (endpoint.kind === 'ground') {
              const id = endpoint.key.startsWith('ground:') ? endpoint.key.slice('ground:'.length).trim() : ''
              return scopeGroundIds.has(id)
            }
            return true
          })
          return { ...net, endpoints, deviceIds: net.deviceIds.filter((id) => scopeDeviceIds.has(id)) }
        })
        .filter((net) => net.endpoints.length > 0 || net.wires.length > 0)
    : model.nets

  const netSummaries: NetSummary[] = scopedNets.map((net) => summarizeNet(net, deviceById, portNameByKey))
  const netSummaryById = new Map<string, NetSummary>()
  for (const summary of netSummaries) netSummaryById.set(summary.net.id, summary)

  // 端口 → 所在网络（同一个端口出现在多张网里时，合并字段并保留所有孔/线）
  const portNetByKey = new Map<string, { summary: NetSummary }>()
  for (const summary of netSummaries) {
    for (const port of summary.ports) {
      if (!portNetByKey.has(port.key)) portNetByKey.set(port.key, { summary })
    }
  }

  const nets: CircuitNet[] = netSummaries.map((item) => ({
    id: item.net.id,
    label: item.net.label,
    kind: item.net.kind,
    pins: item.pins,
    wires: item.wires,
    ports: item.ports.map((port) => ({
      key: port.key,
      label: `${port.deviceTag}.${port.portId}`,
      deviceId: port.deviceId,
      deviceTag: port.deviceTag,
      portId: port.portId,
      portName: port.portName
    })),
    fuseCodes: item.fuseCodes,
    groundCodes: item.groundCodes
  }))

  // 器件集合：有功能定义、或至少有一个端口被孔位绑定的器件才进入器件原理图
  const boundPortIds = new Set<string>(portNetByKey.keys())
  const devices: CircuitDevice[] = []
  const issues: CircuitIssue[] = []
  let issueSeq = 0
  const addIssue = (severity: 'warn' | 'error', title: string, detail: string, deviceId?: string) => {
    issueSeq += 1
    issues.push({ id: `issue-${issueSeq}`, severity, title, detail, deviceId })
  }

  for (const device of scopedDevices) {
    const fn = device.functional
    const kind = fn?.kind || ''
    const definedPorts = fn?.ports ?? []
    const extraPortIds: string[] = []
    for (const key of boundPortIds) {
      if (!key.startsWith(`port:${device.id}:`)) continue
      const portId = key.slice(`port:${device.id}:`.length)
      if (!definedPorts.some((port) => port.id === portId) && !extraPortIds.includes(portId)) extraPortIds.push(portId)
    }
    const participates = !!kind || extraPortIds.length > 0
    if (!participates) continue

    const ports: CircuitPort[] = []
    const basePorts: FunctionalPort[] = [...definedPorts]
    for (const portId of extraPortIds) {
      basePorts.push({ id: portId, name: '未定义端口', role: '' })
    }
    for (const port of basePorts) {
      const key = devicePortKey(device.id, port.id)
      portNameByKey.set(key, port.name || port.id)
      const summary = portNetByKey.get(key)?.summary
      const net = summary?.net
      const peers: CircuitPortPeer[] = []
      if (summary) {
        for (const peer of summary.ports) {
          if (peer.key === key) continue
          peers.push({
            key: peer.key,
            label: `${peer.deviceTag}.${peer.portId}`,
            deviceId: peer.deviceId,
            deviceTag: peer.deviceTag,
            portId: peer.portId,
            portName: peer.portName
          })
        }
      }
      const pins = summary?.pins ?? []
      const wires = summary?.wires ?? []
      const fuseCodes = summary?.fuseCodes ?? []
      const groundCodes = summary?.groundCodes ?? []
      ports.push({
        id: port.id,
        key,
        label: `${device.tag || device.id}.${port.id}`,
        name: port.name || port.id,
        role: port.role || '',
        roleLabel: roleLabelOf(port.role || ''),
        slot: kind === 'fuseBox' ? (port.slot ?? '').trim() : '',
        netId: net?.id || '',
        netLabel: net?.label || '',
        netKind: net?.kind || '',
        pins,
        wires,
        fuseCodes,
        groundCodes,
        peers,
        bound: !!net,
        connected: peers.length > 0 || wires.length > 0 || fuseCodes.length > 0 || groundCodes.length > 0
      })
    }

    const internalEdges = (model.internalLinks ?? []).filter((edge) => edge.deviceId === device.id)
    devices.push({
      id: device.id,
      tag: device.tag || device.id,
      name: device.name,
      category: device.category,
      functionalKind: kind,
      functionalLabel: kind ? functionalKindLabel(kind) : '未定义功能',
      boxId: (fn?.boxId ?? '').trim() || undefined,
      fuseId: kind === 'fuse' ? (fn?.fuseId ?? '').trim() || undefined : undefined,
      groundId: kind === 'ground' ? (fn?.groundId ?? '').trim() || undefined : undefined,
      ports,
      internalEdges,
      boundCount: ports.filter((port) => port.bound).length,
      connectedCount: ports.filter((port) => port.connected).length
    })

    if (fn) {
      for (const problem of functionalProblems(fn)) {
        addIssue('warn', '器件功能定义有问题', `${device.tag || device.id} ${device.name}：${problem}`, device.id)
      }
    }
    if (!kind) {
      addIssue('warn', '器件未定义功能', `${device.tag || device.id} ${device.name} 被孔位绑定，但没有功能类型；端口连接只能按孔位显示。`, device.id)
    } else if (kind !== 'fuseBox' && kind !== 'module' && definedPorts.length === 0) {
      addIssue('warn', '器件没有功能端口', `${device.tag || device.id} ${device.name} 已定义为${functionalKindLabel(kind)}，但没有配置对外端口。`, device.id)
    }
    // 搭铁器件的「已绑定」来自功能绑定接地点（稍后解析），这里先不按孔位未绑定告警。
    if (kind !== 'ground') {
      const unboundPorts = ports.filter((port) => !port.bound && !port.slot)
      if (unboundPorts.length > 0) {
        const preview = unboundPorts.slice(0, 6).map((port) => port.label).join('、')
        const more = unboundPorts.length > 6 ? ` 等 ${unboundPorts.length} 个端口` : ''
        addIssue(
          'warn',
          '端口未绑定孔位',
          `${device.tag || device.id} ${device.name}：${preview}${more}还没有在孔位表里绑定，原理图上无法接线。`,
          device.id
        )
      }
    }
    for (const port of ports) {
      if (port.bound && !port.connected) {
        addIssue(
          'warn',
          '端口悬空',
          `${port.label} 已绑定孔位（${port.pins.join('、') || '无孔号'}），但没有导线、保险丝或搭铁连接。`,
          device.id
        )
      }
    }
  }

  // 孔位绑定了不存在的器件 / 端口 / 保险丝 / 接地点：统一读端点绑定结果，
  // 器件 / 保险丝 / 接地点本身缺失仍由下面各自的聚合检查负责，避免重复告警。
  for (const binding of scopedBindings) {
    if (binding.status !== 'dangling') continue
    if (binding.kind === 'pin-device-port' && binding.reason === 'missing-port') {
      addIssue('error', '孔位绑定指向不存在的器件端口', `${binding.detail}；请在孔位表里重新绑定器件端口。`)
    } else if (binding.kind === 'pin-fuse') {
      addIssue('error', '孔位绑定指向不存在的保险丝', `${binding.detail}；请在电源页补建或重新选择保险丝。`)
    } else if (binding.kind === 'pin-ground') {
      addIssue('error', '孔位绑定指向不存在的接地点', `${binding.detail}；请在电源页补建或重新选择接地点。`)
    }
  }

  // 孔位绑定了不存在的器件
  for (const summary of netSummaries) {
    for (const port of summary.ports) {
      if (!deviceById.has(port.deviceId)) {
        addIssue('error', '孔位指向不存在的器件', `孔位绑定了器件 id「${port.deviceId}」的端口 ${port.portId}，但器件清单里找不到它。`)
      }
    }
  }

  // ---- 配电盒 / 多路盒内馈电（虚拟母线） ----
  // 馈电解析仍用完整盒 / 保险丝表（跨盒上游标签不丢），再筛出当前线束涉及的盒。
  const allBoxes: CircuitBox[] = buildCircuitBoxes(model.boxes, model.fuses)
  const boxes: CircuitBox[] = scopeDeviceIds ? allBoxes.filter((box) => scopeBoxIds.has(box.id)) : allBoxes
  const boxById = new Map(boxes.map((box) => [box.id, box]))

  // 盒内馈电的显式上游端口：能解析就直接用端口标签（优先于文字上游）。
  for (const box of boxes) {
    for (const feed of box.feeds) {
      const raw = (feed.upstreamPort ?? '').trim()
      if (!raw) {
        feed.sourceKind = 'label'
        continue
      }
      const hit = resolveSourcePortInDevices(raw, devices)
      if (!hit) {
        feed.sourceKind = 'label'
        continue
      }
      feed.sourceKind = 'port'
      feed.sourcePortKey = hit.key
      feed.sourcePortLabel = hit.label
      feed.sourcePortDeviceId = hit.deviceId
      feed.sourcePortDeviceTag = hit.deviceTag
      feed.sourcePortId = hit.portId
      feed.upstreamLabel = hit.label
      feed.upstreamKind = undefined
    }
  }

  // 配电盒器件 ↔ 盒体绑定：解析到盒体后双向挂上，供原理图卡片互相定位。
  for (const device of devices) {
    if (!device.boxId) continue
    const box = boxById.get(device.boxId)
    if (!box) {
      addIssue(
        'error',
        '器件绑定的配电盒不存在',
        `${device.tag} 绑定的配电盒「${device.boxId}」在电源页里找不到；请重新选择盒体或清空绑定。`,
        device.id
      )
      continue
    }
    if (box.deviceId && box.deviceId !== device.id) {
      addIssue(
        'error',
        '配电盒被多个器件绑定',
        `${box.code} 已经绑定器件 ${box.deviceTag}，又被 ${device.tag} 绑定；一只盒体只能绑定一台器件。`,
        device.id
      )
      continue
    }
    box.deviceId = device.id
    box.deviceTag = device.tag
    device.boundBoxId = box.id
  }

  // fuseBox 器件的槽位级绑定：端口槽位 → 盒内该槽位的保险丝。
  for (const device of devices) {
    if (!device.boundBoxId) continue
    const box = boxById.get(device.boundBoxId)
    if (!box) continue
    for (const port of device.ports) {
      const slot = (port.slot ?? '').trim()
      if (!slot) continue
      if (!/^[1-9]\d*$/.test(slot)) continue // 格式问题由功能定义校验提示
      const slotNumber = Number(slot)
      const slotCount = model.boxes.find((item) => item.id === box.id)?.slotCount ?? 0
      if (slotCount > 0 && slotNumber > slotCount) {
        addIssue(
          'error',
          '槽位超出配电盒范围',
          `${port.label} 绑定了槽位 ${slot}，但 ${box.code} 只有 1~${slotCount} 槽。`,
          device.id
        )
        continue
      }
      const fuse = scopedFusesRaw.find(
        (item) => (item.boxId ?? '').trim() === box.id && (item.slot ?? '').trim() === slot
      )
      if (!fuse) {
        addIssue(
          'warn',
          '槽位里没有保险丝',
          `${port.label} 绑定了 ${box.code} 的槽位 ${slot}，但该槽位目前没有保险丝；在电源页给它放一条保险丝。`,
          device.id
        )
        continue
      }
      port.slotFuseId = fuse.id
      port.slotFuseCode = fuse.code || fuse.id
      port.connected = true
    }
    device.boundCount = device.ports.filter((port) => port.bound).length
    device.connectedCount = device.ports.filter((port) => port.connected).length
  }

  // ---- 保险丝与电源链路 ----
  /** 保险丝 IN 所在网络里的供电 / 输出源端口（同网兜底）。 */
  const findNetSupplyPort = (inNetIds: string[]): ResolvedCircuitPort | null => {
    let fallback: ResolvedCircuitPort | null = null
    for (const netId of inNetIds) {
      const summary = netSummaryById.get(netId)
      if (!summary) continue
      for (const peer of summary.ports) {
        const hit = resolveSourcePortInDevices(`${peer.deviceId}:${peer.portId}`, devices)
        if (!hit || !hit.roleOk) continue
        if (hit.role === 'supply') return hit
        if (!fallback) fallback = hit
      }
    }
    return fallback
  }

  const fuses: CircuitFuse[] = []
  const railsMap = new Map<
    string,
    { fuseIds: string[]; label: string; sourceDevices: CircuitRail['sourceDevices'] }
  >()
  for (const fuse of scopedFusesRaw) {
    const box = fuse.boxId ? boxById.get(fuse.boxId) : undefined
    const feedCode = (fuse.feedCode || '').trim()
    const feedUpstream = (fuse.feedUpstream || '').trim()
    const downstream: CircuitFuseDownstream[] = []
    for (const netId of fuse.netIds) {
      const summary = netSummaryById.get(netId)
      if (!summary) continue
      downstream.push({
        netId,
        netLabel: summary.net.label,
        netKind: summary.net.kind,
        pins: summary.pins,
        ports: summary.ports.map((port) => ({
          key: port.key,
          label: `${port.deviceTag}.${port.portId}`,
          deviceId: port.deviceId,
          deviceTag: port.deviceTag,
          portId: port.portId,
          portName: port.portName
        }))
      })
    }
    const upstream = fuse.upstream || '未标注上游'
    const upstreamInfo = resolveFeedUpstream(fuse.upstream || '', model.boxes, model.fuses)
    const feedUpstreamInfo = feedUpstream
      ? resolveFeedUpstream(feedUpstream, model.boxes, model.fuses)
      : null
    const inPins = new Set<string>()
    const inWires = new Set<string>()
    for (const netId of fuse.inNetIds) {
      const summary = netSummaryById.get(netId)
      if (!summary) continue
      for (const pin of summary.pins) inPins.add(pin)
      for (const wire of summary.wires) inWires.add(wire)
    }

    // 上游来源解析：显式端口 > fuseBox 槽位端口 > 盒内馈电显式端口 > 同网 supply 端口 > 文字标签
    const boxFeed =
      box && feedCode
        ? box.feeds.find((item) => String(item.code ?? '').toLowerCase() === feedCode.toLowerCase())
        : undefined
    const explicitRaw = (fuse.upstreamPort ?? '').trim()
    const explicitHit = explicitRaw ? resolveSourcePortInDevices(explicitRaw, devices) : null
    const slotText = (fuse.slot ?? '').trim()
    const boxDevice = box?.deviceId ? devices.find((item) => item.id === box.deviceId) : undefined
    const slotPort = boxDevice && slotText
      ? boxDevice.ports.find((item) => (item.slot ?? '').trim() === slotText)
      : undefined
    const slotHit: ResolvedCircuitPort | null = boxDevice && slotPort
      ? {
          key: slotPort.key,
          label: slotPort.label,
          deviceId: boxDevice.id,
          deviceTag: boxDevice.tag,
          deviceName: boxDevice.name,
          portId: slotPort.id,
          role: slotPort.role,
          roleOk: isSourceRole(slotPort.role)
        }
      : null
    const feedPortHit: ResolvedCircuitPort | null =
      boxFeed?.sourceKind === 'port' && boxFeed.sourcePortKey
        ? {
            key: boxFeed.sourcePortKey,
            label: boxFeed.sourcePortLabel || boxFeed.upstreamLabel,
            deviceId: boxFeed.sourcePortDeviceId || '',
            deviceTag: boxFeed.sourcePortDeviceTag || '',
            deviceName: '',
            portId: boxFeed.sourcePortId || '',
            role: '',
            roleOk: true
          }
        : null
    const notes: string[] = []
    if (explicitRaw && !explicitHit) {
      notes.push(`上游端口「${explicitRaw}」解析不到器件端口，已退回上游标签`)
    }
    if (explicitHit && !explicitHit.roleOk) {
      notes.push(
        `上游端口 ${explicitHit.label} 的角色是「${portRoleLabel(explicitHit.role) || '未设'}」，不是供电 / 输出端`
      )
    }
    if (slotHit) {
      const feedDesc = boxFeed?.sourceKind === 'port'
        ? boxFeed.sourcePortLabel || boxFeed.upstreamLabel
        : feedUpstream || boxFeed?.upstream || ''
      const slotRef = `${slotHit.deviceId}:${slotHit.portId}`
      const same =
        !feedDesc ||
        feedDesc === slotHit.label ||
        feedDesc === slotRef ||
        feedDesc === slotHit.deviceTag
      if (!same) {
        notes.push(`槽位端口 ${slotHit.label} 与盒内馈电上游 ${feedDesc} 来源不同；原理图按槽位端口画`)
      }
    }
    let sourceKind: CircuitFuse['upstreamSourceKind'] = 'label'
    let sourcePort: ResolvedCircuitPort | null = null
    if (explicitHit) {
      sourceKind = 'port'
      sourcePort = explicitHit
    } else if (slotHit) {
      sourceKind = 'slot'
      sourcePort = slotHit
    } else if (feedPortHit) {
      sourceKind = 'feed-port'
      sourcePort = feedPortHit
    } else {
      const netHit = findNetSupplyPort(fuse.inNetIds)
      if (netHit) {
        sourceKind = 'net'
        sourcePort = netHit
      }
    }
    const upstreamLabel = sourcePort
      ? sourcePort.label
      : feedUpstream
        ? feedUpstreamInfo?.label || feedUpstream
        : fuse.upstream
          ? upstreamInfo.label
          : '未标注上游'
    const upstreamNote = notes.join('；') || undefined
    if (upstreamNote) {
      addIssue('warn', '保险丝上游来源提示', `${fuse.code || fuse.id}：${upstreamNote}`)
    }

    fuses.push({
      id: fuse.id,
      code: fuse.code,
      upstream: fuse.upstream,
      upstreamLabel,
      upstreamPort: explicitRaw || undefined,
      upstreamSourceKind: sourceKind,
      upstreamSourceKey: sourcePort?.key,
      upstreamSourceLabel: sourcePort?.label,
      upstreamSourceDeviceId: sourcePort?.deviceId,
      upstreamSourceDeviceTag: sourcePort?.deviceTag,
      upstreamSourcePortId: sourcePort?.portId,
      upstreamNote,
      rating: formatRating(fuse.ratingMa),
      boxId: fuse.boxId,
      boxCode: fuse.boxCode,
      slot: fuse.slot,
      feedCode: feedCode || undefined,
      feedUpstream: feedUpstream || undefined,
      feedUpstreamLabel: feedUpstreamInfo?.label,
      inPins: [...inPins],
      inWires: [...inWires],
      downstream
    })

    if (box) {
      if (feedCode) {
        let feed: CircuitBoxFeed | undefined = box.feeds.find(
          (item) => String(item.code ?? '').toLowerCase() === feedCode.toLowerCase()
        )
        if (!feed) {
          feed = makeCircuitBoxFeed(feedCode, feedUpstream, model.boxes, model.fuses)
          box.feeds.push(feed)
        }
        feed.fuseIds.push(fuse.id)
      } else {
        box.unmatchedFuseIds.push(fuse.id)
        addIssue(
          'warn',
          '保险丝对不上盒内馈电',
          `${fuse.code || fuse.id} 在配电盒 ${box.code} 里，上游「${upstream}」对不上任何馈电；请补一路馈电或指定所属馈电，不要静默并到别的母线。`,
        )
      }
    }

    // 有结构化来源端口时按端口成轨，不再把同名标签的保险丝混在一起。
    const railKey = sourcePort
      ? `port:${sourcePort.key}`
      : feedUpstream || upstream
    const railLabel = sourcePort
      ? sourcePort.label
      : feedUpstream
        ? feedUpstreamInfo?.label || feedUpstream
        : upstreamInfo.label
    const rail = railsMap.get(railKey) ?? {
      fuseIds: [],
      label: railLabel,
      sourceDevices: []
    }
    if (sourcePort && rail.sourceDevices.length === 0) {
      rail.sourceDevices.push({
        deviceId: sourcePort.deviceId,
        deviceTag: sourcePort.deviceTag,
        deviceName: sourcePort.deviceName,
        portLabel: sourcePort.label
      })
    }
    rail.fuseIds.push(fuse.id)
    railsMap.set(railKey, rail)
  }

  // 搭铁点器件 ↔ 电源页真实接地点绑定：与保险丝同口径，允许未绑定仅作原理图示意。
  const groundById = new Map(scopedGroundsRaw.map((ground) => [ground.id, ground]))
  const groundOwners = new Map<string, CircuitDevice>()
  for (const device of devices) {
    if (device.functionalKind !== 'ground') continue
    const groundId = (device.groundId ?? '').trim()
    if (!groundId) {
      addIssue(
        'warn',
        '搭铁点器件未绑定电源页接地点',
        `${device.tag} 未绑定：仅作原理图示意，不参与物理搭铁汇总；去器件页选择对应接地点后，位置 / 固定形式以电源页为准。`,
        device.id
      )
      continue
    }
    const ground = groundById.get(groundId)
    if (!ground) {
      addIssue(
        'error',
        '器件绑定的接地点不存在',
        `${device.tag} 绑定的接地点「${groundId}」在电源页里找不到；请重新选择接地点或清空绑定。`,
        device.id
      )
      continue
    }
    const owner = groundOwners.get(groundId)
    if (owner && owner.id !== device.id) {
      addIssue(
        'error',
        '接地点被多个器件绑定',
        `${ground.code || ground.id} 已经绑定器件 ${owner.tag}，又被 ${device.tag} 绑定；一个接地点只能绑定一台搭铁器件。`,
        device.id
      )
      continue
    }
    groundOwners.set(groundId, device)
    device.boundGroundId = ground.id
    device.boundGroundCode = ground.code || ground.id
    device.boundGroundPlace = ground.place
    device.boundGroundKind = ground.kind
    const targetPort =
      device.ports.find((port) => (port.role || '').trim() === 'ground') ?? device.ports[0]
    if (targetPort) {
      targetPort.bound = true
      targetPort.connected = true
      if (!targetPort.groundCodes.includes(device.boundGroundCode)) {
        targetPort.groundCodes.push(device.boundGroundCode)
      }
    }
  }
  for (const device of devices) {
    if (device.functionalKind !== 'ground') continue
    device.boundCount = device.ports.filter((port) => port.bound).length
    device.connectedCount = device.ports.filter((port) => port.connected).length
    const unboundPorts = device.ports.filter((port) => !port.bound && !port.slot)
    if (unboundPorts.length > 0) {
      const preview = unboundPorts.slice(0, 6).map((port) => port.label).join('、')
      const more = unboundPorts.length > 6 ? ` 等 ${unboundPorts.length} 个端口` : ''
      addIssue(
        'warn',
        '端口未绑定孔位',
        `${device.tag || device.name}：${preview}${more}还没有在孔位表里绑定，原理图上无法接线。`,
        device.id
      )
    }
  }

  // 保险丝器件 ↔ 电源页真实保险丝绑定：解析后双向挂上，供器件原理图卡片展示。
  const fuseById = new Map(fuses.map((fuse) => [fuse.id, fuse]))
  const fuseOwners = new Map<string, CircuitDevice>()
  for (const device of devices) {
    if (device.functionalKind !== 'fuse') continue
    const fuseId = (device.fuseId ?? '').trim()
    if (!fuseId) {
      addIssue(
        'warn',
        '保险丝器件未绑定电源页保险丝',
        `${device.tag} 未绑定：仅作原理图示意，不参与电源分配；去器件页选择对应保险丝后，额定 / 上游 / 配电盒槽位以电源页为准，并能在 A3 图纸 / 泳道里落到保险丝节点。`,
        device.id
      )
      continue
    }
    const fuse = fuseById.get(fuseId)
    if (!fuse) {
      addIssue(
        'error',
        '器件绑定的保险丝不存在',
        `${device.tag} 绑定的保险丝「${fuseId}」在电源页里找不到；请重新选择保险丝或清空绑定。`,
        device.id
      )
      continue
    }
    const owner = fuseOwners.get(fuseId)
    if (owner && owner.id !== device.id) {
      addIssue(
        'error',
        '保险丝被多个器件绑定',
        `${fuse.code || fuse.id} 已经绑定器件 ${owner.tag}，又被 ${device.tag} 绑定；一条保险丝只能绑定一台保险丝器件。`,
        device.id
      )
      continue
    }
    fuseOwners.set(fuseId, device)
    device.boundFuseId = fuse.id
    device.boundFuseCode = fuse.code || fuse.id
    device.boundFuseRating = fuse.rating
    device.boundFuseBoxCode = fuse.boxCode
    device.boundFuseSlot = fuse.slot
  }

  const rails: CircuitRail[] = []
  for (const [upstream, info] of railsMap) {
    const sourceDevices: CircuitRail['sourceDevices'] = [...info.sourceDevices]
    if (sourceDevices.length === 0) {
      for (const device of devices) {
        if (device.functionalKind !== 'source') continue
        for (const port of device.ports) {
          if (port.role !== 'supply') continue
          if (upstream && (port.netLabel === upstream || port.netLabel.includes(upstream))) {
            sourceDevices.push({
              deviceId: device.id,
              deviceTag: device.tag,
              deviceName: device.name,
              portLabel: port.label
            })
          }
        }
      }
    }
    rails.push({ id: `rail:${upstream}`, label: info.label, sourceDevices, fuseIds: info.fuseIds })
  }
  rails.sort((a, b) => a.label.localeCompare(b.label, 'zh-Hans-CN'))

  // ---- 接地点 ----
  const grounds: CircuitGround[] = scopedGroundsRaw.map((ground) => {
    const uses: CircuitGroundUse[] = []
    for (const netId of ground.netIds) {
      const summary = netSummaryById.get(netId)
      if (!summary) continue
      uses.push({
        netId,
        netLabel: summary.net.label,
        netKind: summary.net.kind,
        pins: summary.pins,
        ports: summary.ports.map((port) => ({
          key: port.key,
          label: `${port.deviceTag}.${port.portId}`,
          deviceId: port.deviceId,
          deviceTag: port.deviceTag,
          portId: port.portId,
          portName: port.portName
        }))
      })
    }
    return { id: ground.id, code: ground.code, place: ground.place, kind: ground.kind, uses }
  })

  // ---- 连接关系（外部连线 / 电源链路 / 搭铁 / 内部导通） ----
  const logicalWires = scopeDeviceIds
    ? (model.logicalWires ?? []).filter(
        (wire) => scopeDeviceIds.has(wire.fromDevice) && scopeDeviceIds.has(wire.toDevice)
      )
    : (model.logicalWires ?? [])
  const links = buildCircuitLinks({
    netSummaries,
    devices,
    fuses,
    grounds,
    logicalWires
  })

  const portTotal = devices.reduce((sum, device) => sum + device.ports.length, 0)
  const boundTotal = devices.reduce((sum, device) => sum + device.boundCount, 0)
  const connectedTotal = devices.reduce((sum, device) => sum + device.connectedCount, 0)
  const externalLinks = links.filter((link) => link.kind !== 'internal').length
  const internalEdges = links.filter((link) => link.kind === 'internal').length

  return {
    harnessLabel: [model.harnessCode, model.harnessName].filter(Boolean).join(' · ') || model.harnessId,
    devices,
    fuses,
    boxes,
    grounds,
    rails,
    nets,
    links,
    issues,
    stats: {
      devices: devices.length,
      ports: portTotal,
      boundPorts: boundTotal,
      connectedPorts: connectedTotal,
      externalLinks,
      internalEdges,
      fuses: fuses.length,
      grounds: grounds.length,
      issues: issues.length
    }
  }
}
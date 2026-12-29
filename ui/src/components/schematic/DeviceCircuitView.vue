<script setup lang="ts">
/**
 * 器件原理图（只读）：把器件功能端口当正式电气节点，显示
 * 电源轨 / 保险丝 → 器件端口 → 物理网络 → 搭铁，以及器件内部导通规则。
 *
 * 数据全部来自 `buildDeviceCircuit`（纯函数），本组件只负责展示 / 高亮 / 筛选 / 滚动定位。
 */
import { computed, ref } from 'vue'

import type { ElectricalModel } from '../../ui/electricalModel'
import {
  buildDeviceCircuit,
  type CircuitBoxFeed,
  type CircuitDevice,
  type CircuitLinkKind,
  type CircuitRail,
  type CircuitTerminalKind
} from '../../ui/deviceCircuit'

const props = defineProps<{
  model: ElectricalModel
}>()

const emit = defineEmits<{
  (e: 'open-box', boxId: string): void
  (e: 'manage-wires'): void
}>()

type LinkFilter = CircuitLinkKind | 'all'

const circuit = computed(() => buildDeviceCircuit(props.model, { harnessScoped: true }))
const activeNet = ref('')
const linkFilter = ref<LinkFilter>('all')

const linkFilters = computed<{ id: LinkFilter; label: string; count: number }[]>(() => {
  const links = circuit.value.links
  return [
    { id: 'all', label: '全部', count: links.length },
    { id: 'wire', label: '物理连线', count: links.filter((l) => l.kind === 'wire').length },
    { id: 'logical', label: '显式导线', count: links.filter((l) => l.kind === 'logical').length },
    { id: 'supply', label: '电源链路', count: links.filter((l) => l.kind === 'supply').length },
    { id: 'ground', label: '搭铁', count: links.filter((l) => l.kind === 'ground').length },
    { id: 'internal', label: '内部导通', count: links.filter((l) => l.kind === 'internal').length }
  ]
})

const filteredLinks = computed(() => {
  const filter = linkFilter.value
  const links = circuit.value.links
  return filter === 'all' ? links : links.filter((link) => link.kind === filter)
})

const fuseById = computed(() => new Map(circuit.value.fuses.map((fuse) => [fuse.id, fuse])))
const boxById = computed(() => new Map(circuit.value.boxes.map((box) => [box.id, box])))

function boxOfDevice(device: CircuitDevice) {
  return device.boundBoxId ? boxById.value.get(device.boundBoxId) : undefined
}

/** 盒体绑定器件的端口槽位绑定摘要：`槽3→P1(F1)`。 */
function boxSlotBindings(boxId: string): string[] {
  const box = boxById.value.get(boxId)
  if (!box?.deviceId) return []
  const device = circuit.value.devices.find((item) => item.id === box.deviceId)
  if (!device) return []
  return device.ports
    .filter((port) => port.slot)
    .map((port) => `槽${port.slot}→${port.id}${port.slotFuseCode ? `(${port.slotFuseCode})` : '（空槽）'}`)
}

function openBox(boxId: string): void {
  emit('open-box', boxId)
}

// 大器件（如 BCM 的 30+ 端口）默认只展开前 6 个未绑定端口，避免一张卡撑满整屏
const UNBOUND_PREVIEW = 6
const expandedDevices = ref<Set<string>>(new Set())

function visiblePorts(device: CircuitDevice) {
  if (expandedDevices.value.has(device.id)) return device.ports
  let shownUnbound = 0
  return device.ports.filter((port) => {
    if (port.bound) return true
    if (shownUnbound < UNBOUND_PREVIEW) {
      shownUnbound += 1
      return true
    }
    return false
  })
}

function hiddenUnboundCount(device: CircuitDevice): number {
  if (expandedDevices.value.has(device.id)) return 0
  return Math.max(0, device.ports.filter((port) => !port.bound).length - UNBOUND_PREVIEW)
}

function toggleDevicePorts(device: CircuitDevice): void {
  const next = new Set(expandedDevices.value)
  if (next.has(device.id)) next.delete(device.id)
  else next.add(device.id)
  expandedDevices.value = next
}

function railFuses(rail: CircuitRail) {
  return rail.fuseIds.map((id) => fuseById.value.get(id)).filter((fuse): fuse is NonNullable<typeof fuse> => !!fuse)
}

function circuitFuses(ids: string[]) {
  return ids.map((id) => fuseById.value.get(id)).filter((fuse): fuse is NonNullable<typeof fuse> => !!fuse)
}

function focusFuse(fuseId: string): void {
  const host = document.querySelector(`[data-fuse="${fuseId}"]`) as HTMLElement | null
  host?.scrollIntoView?.({ behavior: 'smooth', block: 'center' })
}

function focusBox(boxId: string): void {
  const host = document.querySelector(`[data-box="${boxId}"]`) as HTMLElement | null
  host?.scrollIntoView?.({ behavior: 'smooth', block: 'center' })
}

function feedUpstreamTarget(feed: CircuitBoxFeed): string {
  if (feed.upstreamKind === 'fuse' && feed.upstreamFuseId) return feed.upstreamFuseId
  if (feed.upstreamKind === 'box' && feed.upstreamBoxId) return feed.upstreamBoxId
  return ''
}

function focusFeedUpstream(feed: CircuitBoxFeed): void {
  if (feed.upstreamKind === 'fuse' && feed.upstreamFuseId) focusFuse(feed.upstreamFuseId)
  else if (feed.upstreamKind === 'box' && feed.upstreamBoxId) focusBox(feed.upstreamBoxId)
}

const SOURCE_KIND_LABEL: Record<string, string> = {
  port: '显式上游端口',
  slot: '槽位端口直供',
  'feed-port': '盒内馈电端口',
  net: '同网供电端口',
  label: '文字标签'
}

function sourceKindLabel(kind?: string): string {
  return kind ? SOURCE_KIND_LABEL[kind] || '' : ''
}

const LINK_KIND_LABEL: Record<CircuitLinkKind, string> = {
  wire: '物理连线',
  logical: '显式导线',
  supply: '电源链路',
  ground: '搭铁',
  internal: '内部导通'
}

const TERMINAL_TAG: Record<CircuitTerminalKind, string> = {
  port: '端口',
  fuse: '保险丝',
  rail: '电源',
  ground: '搭铁',
  net: '网络'
}

function toggleNet(netId: string): void {
  if (!netId) return
  activeNet.value = activeNet.value === netId ? '' : netId
}

function setLinkFilter(id: LinkFilter): void {
  linkFilter.value = id
}

function isNetActive(netId: string): boolean {
  return !!activeNet.value && activeNet.value === netId
}

function scrollToDevice(deviceId: string): void {
  const host = document.querySelector(`[data-device="${deviceId}"]`) as HTMLElement | null
  host?.scrollIntoView?.({ behavior: 'smooth', block: 'center' })
}
</script>

<template>
  <div class="dc-view">
    <div class="dc-scroll">
      <header class="dc-head">
        <div>
          <h2>器件原理图</h2>
          <p class="dc-sub">
            {{ circuit.harnessLabel }} · 电源 / 保险丝 / 开关 / 继电器 / 负载按功能端口连通；点网络标号可在连接关系里联动高亮
          </p>
        </div>
        <div class="dc-stats">
          <div class="stat">
            <span class="stat-num">{{ circuit.stats.devices }}</span>
            <span class="stat-label">器件</span>
          </div>
          <div class="stat">
            <span class="stat-num">{{ circuit.stats.boundPorts }}<small>/{{ circuit.stats.ports }}</small></span>
            <span class="stat-label">端口已绑定</span>
          </div>
          <div class="stat">
            <span class="stat-num">{{ circuit.stats.externalLinks }}</span>
            <span class="stat-label">外部连接</span>
          </div>
          <div class="stat">
            <span class="stat-num">{{ circuit.stats.internalEdges }}</span>
            <span class="stat-label">内部导通</span>
          </div>
          <div class="stat" :class="{ warn: circuit.stats.issues > 0 }">
            <span class="stat-num">{{ circuit.stats.issues }}</span>
            <span class="stat-label">检查提示</span>
          </div>
        </div>
        <button type="button" class="dc-wire-manage" @click="emit('manage-wires')">
          显式逻辑导线
        </button>
      </header>

      <p v-if="circuit.stats.devices === 0" class="dc-empty">
        这条线束还没有带功能定义的器件，或者没有孔位绑定到器件端口。
        先到「器件」页给器件选功能类型、配置端口（如电源 B+/B-、开关 1/2/3），再到孔位表里把孔位绑定到器件端口，这里会自动画出连接。
      </p>

      <div v-else class="dc-layout">
        <main class="dc-main">
          <section v-if="circuit.rails.length" class="dc-section">
            <div class="section-head">
              <h3>电源链路</h3>
              <span class="section-note">保险丝上游 → 保险丝 → 下游网络 / 器件端口</span>
            </div>
            <div class="rail-list">
              <div v-for="rail in circuit.rails" :key="rail.id" class="rail-row">
                <div class="rail-tag">
                  <span class="rail-dot" />
                  <strong>{{ rail.label }}</strong>
                  <span v-if="rail.sourceDevices.length" class="rail-source">
                    {{ rail.sourceDevices.map((item) => item.deviceTag).join('、') }}
                  </span>
                </div>
                <div class="rail-body">
                  <div v-for="fuse in railFuses(rail)" :key="fuse.id" class="fuse-card" :data-fuse="fuse.id">
                    <div class="fuse-head">
                      <strong class="fuse-code">{{ fuse.code }}</strong>
                      <span v-if="fuse.rating" class="fuse-rating">{{ fuse.rating }}</span>
                      <span v-if="fuse.boxCode" class="fuse-box">
                        {{ fuse.boxCode }}<template v-if="fuse.feedCode"> / 馈电 {{ fuse.feedCode }}</template><template v-if="fuse.slot"> / {{ fuse.slot }}</template>
                      </span>
                      <span v-if="fuse.boxId && !fuse.feedCode" class="fuse-unmatched">未归属馈电</span>
                    </div>
                    <div class="fuse-terms">
                      <span class="term-chip in">IN 虚拟端子</span>
                      <span v-if="fuse.inPins.length" class="fuse-pins">{{ fuse.inPins.join('、') }}</span>
                      <span v-if="fuse.inWires.length" class="fuse-pins">线 {{ fuse.inWires.join('、') }}</span>
                      <span class="term-arrow">→</span>
                      <span class="term-chip out">OUT 虚拟端子</span>
                    </div>
                    <div class="fuse-upstream">
                      上游来源：<b>{{ fuse.upstreamLabel }}</b>
                      <span v-if="sourceKindLabel(fuse.upstreamSourceKind)"> · {{ sourceKindLabel(fuse.upstreamSourceKind) }}</span>
                    </div>
                    <div v-if="fuse.upstreamNote" class="fuse-upstream-note">{{ fuse.upstreamNote }}</div>
                    <div v-if="fuse.downstream.length === 0" class="fuse-empty">尚未连接下游孔位</div>
                    <div v-for="down in fuse.downstream" :key="down.netId" class="fuse-down">
                      <button
                        type="button"
                        class="net-chip"
                        :class="[`kind-${down.netKind}`, { active: isNetActive(down.netId) }]"
                        :title="`点击高亮网络 ${down.netLabel}`"
                        @click="toggleNet(down.netId)"
                      >{{ down.netLabel }}</button>
                      <span v-if="down.pins.length" class="fuse-pins">{{ down.pins.join('、') }}</span>
                      <span v-if="down.ports.length === 0" class="fuse-noports">未绑定器件端口</span>
                      <span v-for="port in down.ports" :key="port.key" class="port-chip">{{ port.label }}</span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </section>

          <section v-if="circuit.boxes.length" class="dc-section">
            <div class="section-head">
              <h3>配电盒 / 盒内母线</h3>
              <span class="section-note">电源轨 → 盒内馈电 → 保险丝 IN → OUT → 下游；多路进线分开显示，不并成一根</span>
            </div>
            <div class="box-list">
              <div v-for="box in circuit.boxes" :key="box.id" class="box-card" :data-box="box.id">
                <div class="box-head">
                  <strong>{{ box.code }}</strong>
                  <span>{{ box.name || '未命名盒体' }}</span>
                  <em>{{ box.feeds.length }} 路馈电</em>
                  <button
                    v-if="box.deviceId"
                    type="button"
                    class="box-bind link"
                    :title="`定位到绑定器件 ${box.deviceTag}`"
                    @click="scrollToDevice(box.deviceId)"
                  >绑定器件 {{ box.deviceTag }}</button>
                  <span v-else class="box-unbound">未绑定器件</span>
                  <span
                    v-if="boxSlotBindings(box.id).length"
                    class="box-slots"
                    :title="`绑定器件 ${box.deviceTag} 的端口槽位绑定`"
                  >槽位绑定：{{ boxSlotBindings(box.id).join('、') }}</span>
                </div>
                <div class="box-feeds">
                  <div v-for="feed in box.feeds" :key="`${box.id}-${feed.code}`" class="box-feed">
                    <div class="box-feed-head">
                      <span class="rail-dot" />
                      <strong>{{ feed.code || '未命名馈电' }}</strong>
                      <button
                        v-if="feedUpstreamTarget(feed)"
                        type="button"
                        class="box-feed-up link"
                        :title="`定位到 ${feed.upstreamLabel}`"
                        @click="focusFeedUpstream(feed)"
                      >← {{ feed.upstreamLabel }}</button>
                      <span v-else class="box-feed-up">← {{ feed.upstreamLabel }}</span>
                      <em>{{ feed.fuseIds.length }} 条</em>
                    </div>
                    <div class="box-feed-fuses">
                      <button
                        v-for="fuse in circuitFuses(feed.fuseIds)"
                        :key="fuse.id"
                        type="button"
                        class="box-fuse-pill"
                        @click="focusFuse(fuse.id)"
                      >
                        <b>{{ fuse.code }}</b>
                        <small v-if="fuse.slot">槽 {{ fuse.slot }}</small>
                      </button>
                      <span v-if="!feed.fuseIds.length" class="box-feed-empty">暂无保险丝</span>
                    </div>
                  </div>
                  <div v-if="!box.feeds.length" class="box-feed-empty">还没有馈电 / 虚拟母线</div>
                </div>
                <div v-if="box.unmatchedFuseIds.length" class="box-unmatched">
                  <span>未归属馈电：</span>
                  <button
                    v-for="fuse in circuitFuses(box.unmatchedFuseIds)"
                    :key="fuse.id"
                    type="button"
                    class="box-fuse-pill warn"
                    @click="focusFuse(fuse.id)"
                  >
                    <b>{{ fuse.code }}</b>
                    <small>{{ fuse.upstreamLabel || fuse.upstream || '上游未填' }}</small>
                  </button>
                  <span class="box-unmatched-note">在配电页补馈电或指定所属馈电，别静默并网</span>
                </div>
              </div>
            </div>
          </section>

          <section class="dc-section">
            <div class="section-head">
              <h3>器件与内部导通</h3>
              <span class="section-note">端口所在网络 / 绑定孔位 / 对端端口，以及器件内部按条件导通的路径</span>
            </div>
            <div class="device-grid">
              <article
                v-for="device in circuit.devices"
                :key="device.id"
                class="device-card"
                :class="{ dim: activeNet && !device.ports.some((port) => port.netId === activeNet) }"
                :data-device="device.id"
              >
                <header class="device-head">
                  <span class="device-tag">{{ device.tag }}</span>
                  <div class="device-title">
                    <strong>{{ device.name || '未命名器件' }}</strong>
                    <span class="device-meta">{{ device.category || '未分类' }}</span>
                  </div>
                  <span class="kind-pill" :class="{ unknown: !device.functionalKind }">{{ device.functionalLabel }}</span>
                </header>

                <div v-if="boxOfDevice(device)" class="device-box">
                  <div class="device-box-head">
                    <span class="device-box-label">绑定配电盒</span>
                    <strong>{{ boxOfDevice(device)!.code }}</strong>
                    <span v-if="boxOfDevice(device)!.name" class="device-box-name">{{ boxOfDevice(device)!.name }}</span>
                    <span class="fill" />
                    <button
                      type="button"
                      class="link-btn"
                      @click="focusBox(boxOfDevice(device)!.id)"
                    >定位盒体</button>
                    <button
                      type="button"
                      class="link-btn"
                      @click="openBox(boxOfDevice(device)!.id)"
                    >在电源页打开</button>
                  </div>
                  <div class="device-box-body">
                    <div
                      v-for="feed in boxOfDevice(device)!.feeds"
                      :key="`${device.id}-${feed.code}`"
                      class="device-box-feed"
                    >
                      <strong>{{ feed.code || '未命名馈电' }}</strong>
                      <span class="device-box-up">← {{ feed.upstreamLabel }}</span>
                      <button
                        v-for="fuse in circuitFuses(feed.fuseIds)"
                        :key="fuse.id"
                        type="button"
                        class="box-fuse-pill"
                        @click="focusFuse(fuse.id)"
                      >
                        <b>{{ fuse.code }}</b>
                        <small v-if="fuse.slot">槽 {{ fuse.slot }}</small>
                      </button>
                      <span v-if="!feed.fuseIds.length" class="box-feed-empty">暂无保险丝</span>
                    </div>
                    <div v-if="!boxOfDevice(device)!.feeds.length" class="box-feed-empty">
                      盒内还没有馈电 / 虚拟母线
                    </div>
                    <div v-if="boxOfDevice(device)!.unmatchedFuseIds.length" class="device-box-warn">
                      未归属馈电：
                      <button
                        v-for="fuse in circuitFuses(boxOfDevice(device)!.unmatchedFuseIds)"
                        :key="fuse.id"
                        type="button"
                        class="box-fuse-pill warn"
                        @click="focusFuse(fuse.id)"
                      >{{ fuse.code }}</button>
                    </div>
                  </div>
                </div>
                <div v-else-if="device.boxId" class="device-box missing">
                  绑定的配电盒在电源页里找不到（{{ device.boxId }}）
                </div>

                <div v-if="device.boundFuseId" class="device-box device-fuse">
                  <div class="device-box-head">
                    <span class="device-box-label">绑定保险丝</span>
                    <strong>{{ device.boundFuseCode }}</strong>
                    <span class="device-box-name">
                      {{ device.boundFuseRating || '额定未填' }}
                      <template v-if="device.boundFuseBoxCode"> · {{ device.boundFuseBoxCode }}<template v-if="device.boundFuseSlot"> · 槽 {{ device.boundFuseSlot }}</template></template>
                    </span>
                    <span class="fill" />
                    <button type="button" class="link-btn" @click="focusFuse(device.boundFuseId!)">定位保险丝</button>
                  </div>
                </div>
                <div v-else-if="device.fuseId" class="device-box missing">
                  绑定的保险丝在电源页里找不到（{{ device.fuseId }}）
                </div>
                <div v-else-if="device.functionalKind === 'fuse'" class="device-box muted">
                  未绑定电源页保险丝：仅原理图示意，不参与电源分配
                </div>
                <div v-if="device.boundGroundId" class="device-box device-fuse">
                  <div class="device-box-head">
                    <span class="device-box-label">绑定接地点</span>
                    <strong>{{ device.boundGroundCode }}</strong>
                    <span class="device-box-name">
                      {{ [device.boundGroundKind, device.boundGroundPlace].filter(Boolean).join(' · ') || '电源页未填位置' }}
                    </span>
                    <span class="fill" />
                  </div>
                </div>
                <div v-else-if="device.groundId" class="device-box missing">
                  绑定的接地点在电源页里找不到（{{ device.groundId }}）
                </div>
                <div v-else-if="device.functionalKind === 'ground'" class="device-box muted">
                  未绑定电源页接地点：仅原理图示意，不参与物理搭铁汇总
                </div>

                <div class="port-list">
                  <div
                    v-for="port in visiblePorts(device)"
                    :key="port.key"
                    class="port-row"
                    :class="{
                      unbound: !port.bound,
                      dangling: port.bound && !port.connected,
                      active: isNetActive(port.netId)
                    }"
                  >
                    <div class="port-id">
                      <strong>{{ port.id }}</strong>
                      <span class="port-name">{{ port.name }}</span>
                      <span v-if="port.roleLabel" class="port-role">{{ port.roleLabel }}</span>
                    </div>
                    <div class="port-net">
                      <span
                        v-if="port.slot"
                        class="badge slot"
                        :class="{ warn: !port.slotFuseCode }"
                        :title="port.slotFuseCode ? `槽位 ${port.slot} → 保险丝 ${port.slotFuseCode}` : `槽位 ${port.slot} 里还没有保险丝`"
                      >槽 {{ port.slot }}<template v-if="port.slotFuseCode"> · {{ port.slotFuseCode }}</template><template v-else> · 空槽</template></span>
                      <template v-if="!port.bound">
                        <span v-if="!port.slot" class="badge warn">未绑定孔位</span>
                      </template>
                      <template v-else>
                        <button
                          type="button"
                          class="net-chip"
                          :class="[`kind-${port.netKind}`, { active: isNetActive(port.netId) }]"
                          :title="`点击高亮网络 ${port.netLabel}`"
                          @click="toggleNet(port.netId)"
                        >{{ port.netLabel }}</button>
                        <span v-if="port.pins.length" class="port-pins">孔位 {{ port.pins.join('、') }}</span>
                        <span v-if="port.peers.length" class="port-peers">
                          <span v-for="peer in port.peers" :key="peer.key" class="port-chip">{{ peer.label }}</span>
                        </span>
                        <span v-else-if="port.fuseCodes.length" class="port-pins">保险丝 {{ port.fuseCodes.join('、') }}</span>
                        <span v-else-if="port.groundCodes.length" class="port-pins">搭铁 {{ port.groundCodes.join('、') }}</span>
                        <span v-if="!port.connected" class="badge warn">悬空</span>
                      </template>
                    </div>
                  </div>
                  <button
                    v-if="hiddenUnboundCount(device) > 0 || expandedDevices.has(device.id)"
                    type="button"
                    class="ports-toggle"
                    @click="toggleDevicePorts(device)"
                  >
                    {{ expandedDevices.has(device.id) ? '收起未绑定端口' : `还有 ${hiddenUnboundCount(device)} 个未绑定端口，展开` }}
                  </button>
                </div>

                <div v-if="device.internalEdges.length" class="internal-list">
                  <div class="internal-title">内部导通（条件生效）</div>
                  <div
                    v-for="edge in device.internalEdges"
                    :key="edge.id"
                    class="internal-row"
                  >
                    <span class="internal-kind" :class="`edge-${edge.kind}`">{{ edge.condition }}</span>
                    <span class="internal-path">{{ edge.label }}</span>
                  </div>
                </div>
              </article>
            </div>
          </section>

          <section class="dc-section">
            <div class="section-head">
              <h3>连接关系</h3>
              <div class="link-filters">
                <button
                  v-for="item in linkFilters"
                  :key="item.id"
                  type="button"
                  class="filter-chip"
                  :class="{ active: linkFilter === item.id }"
                  @click="setLinkFilter(item.id)"
                >{{ item.label }} <span>{{ item.count }}</span></button>
              </div>
            </div>
            <p v-if="filteredLinks.length === 0" class="dc-empty small">当前筛选下没有连接关系。</p>
            <div v-else class="link-list">
              <div
                v-for="link in filteredLinks"
                :key="link.id"
                class="link-row"
                :class="[`link-${link.kind}`, { active: isNetActive(link.netId) }]"
              >
                <div class="link-main">
                  <span v-if="link.kind === 'logical'" class="link-code">{{ link.label.split('：')[0] }}</span>
                  <span class="terminal" :class="`t-${link.from.kind}`">
                    <small>{{ TERMINAL_TAG[link.from.kind] }}</small>{{ link.from.label }}
                  </span>
                  <span class="link-line" :class="`l-${link.kind}`">
                    <small>{{ LINK_KIND_LABEL[link.kind] }}</small>
                  </span>
                  <span class="terminal" :class="`t-${link.to.kind}`">
                    <small>{{ TERMINAL_TAG[link.to.kind] }}</small>{{ link.to.label }}
                  </span>
                </div>
                <div class="link-meta">
                  <button
                    v-if="link.netId"
                    type="button"
                    class="net-chip small"
                    :class="{ active: isNetActive(link.netId) }"
                    @click="toggleNet(link.netId)"
                  >{{ link.netLabel }}</button>
                  <span v-if="link.wires.length">线号 {{ link.wires.join('、') }}</span>
                  <span v-if="link.pins.length">孔位 {{ link.pins.join('、') }}</span>
                  <span v-if="link.detail" class="link-detail">{{ link.detail }}</span>
                </div>
              </div>
            </div>
          </section>

          <section v-if="circuit.grounds.length" class="dc-section">
            <div class="section-head">
              <h3>搭铁汇总</h3>
              <span class="section-note">按接地点列出挂在上面的孔位与器件端口</span>
            </div>
            <div class="ground-grid">
              <div v-for="ground in circuit.grounds" :key="ground.id" class="ground-card">
                <div class="ground-head">
                  <strong>{{ ground.code }}</strong>
                  <span v-if="ground.place" class="ground-place">{{ ground.place }}</span>
                  <span v-if="ground.kind" class="ground-kind">{{ ground.kind }}</span>
                </div>
                <div v-if="ground.uses.length === 0" class="fuse-empty">没有孔位挂在这个接地点下面</div>
                <div v-for="use in ground.uses" :key="use.netId" class="fuse-down">
                  <button
                    type="button"
                    class="net-chip"
                    :class="[`kind-${use.netKind}`, { active: isNetActive(use.netId) }]"
                    @click="toggleNet(use.netId)"
                  >{{ use.netLabel }}</button>
                  <span v-if="use.pins.length" class="fuse-pins">{{ use.pins.join('、') }}</span>
                  <span v-for="port in use.ports" :key="port.key" class="port-chip">{{ port.label }}</span>
                </div>
              </div>
            </div>
          </section>
        </main>

        <aside class="dc-side">
          <div class="side-card">
            <h4>图例</h4>
            <div class="legend-row"><span class="legend-swatch l-wire" />物理连线</div>
            <div class="legend-row"><span class="legend-swatch l-supply" />电源链路 / 保险丝</div>
            <div class="legend-row"><span class="legend-swatch l-ground" />搭铁</div>
            <div class="legend-row"><span class="legend-swatch l-internal" />器件内部导通</div>
            <div class="legend-sep" />
            <div class="legend-row"><span class="net-chip kind-power">网络</span>电源网络</div>
            <div class="legend-row"><span class="net-chip kind-ground">网络</span>搭铁网络</div>
            <div class="legend-row"><span class="net-chip kind-signal">网络</span>信号网络</div>
          </div>

          <div class="side-card">
            <h4>检查提示 <span class="side-count">{{ circuit.issues.length }}</span></h4>
            <p v-if="circuit.issues.length === 0" class="side-ok">没有发现未绑定端口、悬空端口或功能定义问题。</p>
            <div
              v-for="issue in circuit.issues"
              :key="issue.id"
              class="issue"
              :class="issue.severity"
              :title="issue.deviceId ? '点击定位到器件卡片' : ''"
              @click="issue.deviceId && scrollToDevice(issue.deviceId)"
            >
              <strong>{{ issue.title }}</strong>
              <p>{{ issue.detail }}</p>
            </div>
          </div>
        </aside>
      </div>
    </div>
  </div>
</template>

<style scoped src="./DeviceCircuitView.css"></style>
<script setup lang="ts">
/**
 * 器件视角：一台用电器有哪几个接插件（**跨线束**）。
 *
 * 只有站在全部线束上才看得全 —— 一个 ECU 的 A/B/C 三个插头常常分属三条线束
 * （`docs/harness-model.md` §2.2）。所以这一块读的是全局 `devices.json`，
 * 不是本束的接插件表。
 *
 * **这里是只读概览**：新建 / 编辑 / 删除都收口到独立「器件」页，避免两处都能改
 * 导致一边保存完另一边还是旧数据。
 *
 * 「没挂器件」单独一组、标成提示色：空不等于错（可能是对接件或悬空端），
 * 挂着**已删器件**才要报。
 */
import { useAppStore } from '../../stores/app'
import type { DeviceConnRow, MateRow } from '../../api/harness'

const props = defineProps<{
  devices: DeviceConnRow[]
  orphans: MateRow[]
}>()

const app = useAppStore()

function openDevice(id: string): void {
  void app.requestNav({ tool: 'devices', deviceId: id })
}

function openConnector(item: MateRow): void {
  void app.requestNav({ tool: 'harness', harnessId: item.harnessId, connector: item.id })
}

/** 器件被删掉了，但接插件上还留着它的 id —— 这一组要显眼。 */
function isDangling(item: MateRow): boolean {
  return Boolean(item.deviceId) && !props.devices.some((device) => device.id === item.deviceId)
}
</script>

<template>
  <section class="blk">
    <div class="blk-head">
      <b>器件视角</b>
      <span class="note">跨线束</span>
      <span class="fill" />
      <span class="cnt2">{{ devices.length }} 个器件</span>
    </div>

    <div v-for="device in devices" :key="device.id" class="dev-group">
      <div class="dg1">
        <b>{{ device.tag || device.id }}</b>
        <span>{{ device.name || '未命名器件' }}</span>
        <span class="h">· {{ device.connectors.length }} 个插头</span>
        <span class="fill" />
        <el-button link type="primary" size="small" @click="openDevice(device.id)">打开</el-button>
      </div>
      <div class="items">
        <button
          v-for="item in device.connectors"
          :key="item.key"
          type="button"
          class="it"
          :class="{ gone: isDangling(item) }"
          @click="openConnector(item)"
        >
          <b>{{ item.code || item.id }}</b> {{ item.harnessCode }}
        </button>
        <span v-if="!device.connectors.length" class="h">这个器件还没有挂接插件</span>
      </div>
    </div>

    <div v-if="orphans.length" class="dev-group orphan">
      <div class="dg1">
        <b class="plain">没挂器件</b>
        <span class="h">{{ orphans.length }} 个接插件</span>
      </div>
      <div class="items">
        <button
          v-for="item in orphans"
          :key="item.key"
          type="button"
          class="it"
          @click="openConnector(item)"
        >
          <b>{{ item.code || item.id }}</b> {{ item.harnessCode }}
        </button>
      </div>
    </div>

    <p v-if="!devices.length && !orphans.length" class="hint">
      还没有器件。到侧边栏「器件」页新建；器件在项目内跨线束共用（一个 ECU 的 A/B/C 三个插头可能分属三条线束）。
    </p>

    <div class="tip calm">
      <span class="ic">·</span>
      <span>没挂器件不等于错：空 = 对接件或悬空端，是正常状态。挂着已删器件才会报。</span>
    </div>
  </section>
</template>

<style scoped>
.blk {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  overflow: hidden;
}

.blk-head {
  flex: 0 0 32px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.blk-head b {
  font-size: var(--font-size-sm);
}

.blk-head .note {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.blk-head .cnt2 {
  font-size: var(--font-size-xs);
  color: var(--muted);
}

.fill {
  flex: 1;
}

.dev-group {
  padding: 8px 12px;
  border-bottom: 1px solid var(--row-hover);
}

.dg1 {
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-size: var(--font-size-sm);
}

.dg1 b {
  font-family: var(--font-mono);
  font-weight: var(--font-weight-semibold);
}

.dg1 b.plain {
  font-family: var(--font-ui);
}

.dg1 .h {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.items {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 4px;
}

.items .it {
  padding: 1px 6px;
  border: none;
  border-radius: var(--radius-micro);
  background: var(--row-hover);
  font-size: var(--font-size-xs);
  color: var(--muted);
  cursor: pointer;
}

.items .it:hover {
  color: var(--text);
}

.items .it b {
  font-family: var(--font-mono);
  color: var(--text);
}

.items .it.gone {
  background: var(--card-bg-error);
  color: var(--danger);
}

.items .h {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.dev-group.orphan .it {
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
}

.hint {
  margin: 0;
  padding: 10px 12px;
  font-size: var(--font-size-xs);
  line-height: 1.8;
  color: var(--hint-text);
}

.tip {
  display: flex;
  gap: 7px;
  padding: 7px 10px;
  border-top: 1px solid var(--border);
  background: var(--sheet-bg);
  color: var(--muted);
  font-size: var(--font-size-sm);
  line-height: 1.6;
}

.tip .ic {
  font-weight: var(--font-weight-bold);
}
</style>

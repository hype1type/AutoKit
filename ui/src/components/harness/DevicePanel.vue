<script setup lang="ts">
/**
 * 器件视角：一台用电器有哪几个接插件（**跨线束**）。
 *
 * 只有站在全部线束上才看得全 —— 一个 ECU 的 A/B/C 三个插头常常分属三条线束
 * （`docs/harness-model.md` §2.2）。所以这一块读的是全局 `devices.json`，
 * 不是本束的接插件表。
 *
 * **删器件要看清「谁还挂着它」**：器件是跨线束的，只扫本束会删得毫无感觉，
 * 另一条线束的连接页却多出一堆「没挂器件」。删之前先查影响，删完让父重读。
 *
 * 「没挂器件」单独一组、标成提示色：空不等于错（可能是对接件或悬空端），
 * 挂着**已删器件**才要报。
 */
import { harnessImpact, removeDevice } from '../../api/harness'
import type { DeviceConnRow, MateRow } from '../../api/harness'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../../ui/harnessImpact'

const props = defineProps<{
  devices: DeviceConnRow[]
  orphans: MateRow[]
}>()

const emit = defineEmits<{ changed: [] }>()

async function removeRow(device: { id: string; tag: string; name: string }): Promise<void> {
  const name = device.tag || device.name || device.id
  const impact = await harnessImpact('device', device.id).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned ? impactMessage(impact!, '删除器件') : `删除器件「${name}」？`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  try {
    await removeDevice(device.id)
    emit('changed')
    toastOk('已删除器件')
  } catch (err) {
    toastError(err, '删除器件')
  }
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
        <span>{{ device.name }}</span>
        <span class="h">· {{ device.connectors.length }} 个插头</span>
        <span class="fill" />
        <el-button link type="danger" size="small" @click="removeRow(device)">删除</el-button>
      </div>
      <div class="items">
        <span
          v-for="item in device.connectors"
          :key="item.key"
          class="it"
          :class="{ gone: isDangling(item) }"
        >
          <b>{{ item.code || item.id }}</b> {{ item.harnessCode }}
        </span>
        <span v-if="!device.connectors.length" class="h">这个器件还没有挂接插件</span>
      </div>
    </div>

    <div v-if="orphans.length" class="dev-group orphan">
      <div class="dg1">
        <b class="plain">没挂器件</b>
        <span class="h">{{ orphans.length }} 个接插件</span>
      </div>
      <div class="items">
        <span v-for="item in orphans" :key="item.key" class="it">
          <b>{{ item.code || item.id }}</b> {{ item.harnessCode }}
        </span>
      </div>
    </div>

    <p v-if="!devices.length && !orphans.length" class="hint">
      还没有器件。器件是全局的（一个 ECU 的 A/B/C 三个插头可能分属三条线束）。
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
  border-radius: var(--radius);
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
  font-size: 12px;
}

.blk-head .note {
  font-size: 11px;
  color: var(--hint-text);
}

.blk-head .cnt2 {
  font-size: 11px;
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
  font-size: 12px;
}

.dg1 b {
  font-family: var(--font-mono);
  font-weight: 600;
}

.dg1 b.plain {
  font-family: var(--font-ui);
}

.dg1 .h {
  font-size: 10.5px;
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
  border-radius: 3px;
  background: var(--row-hover);
  font-size: 11px;
  color: var(--muted);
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
  font-size: 11px;
  color: var(--hint-text);
}

.dev-group.orphan .it {
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
}

.hint {
  margin: 0;
  padding: 10px 12px;
  font-size: 11px;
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
  font-size: 11.5px;
  line-height: 1.6;
}

.tip .ic {
  font-weight: 700;
}
</style>

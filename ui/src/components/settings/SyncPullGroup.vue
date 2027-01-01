<script setup lang="ts">
/** 双端同步 · 从共享端同步到本机（B 端）卡片：只展示，状态与动作都在 SyncPane。 */
import { computed } from 'vue'
import { Camera, Refresh } from '@element-plus/icons-vue'

import type { SyncMode, SyncPeer, SyncSummary } from '../../api/sync'
import { fmtBytes, syncModeLabel } from '../../ui/syncFormat'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'
import SyncLibraryScope from './SyncLibraryScope.vue'

const props = defineProps<{
  peers: SyncPeer[]
  scanned: boolean
  scanBusy: boolean
  /** 安卓端才显示「扫码添加」（Windows 端没有相机扫码入口）。 */
  canScanQr: boolean
  qrBusy: boolean
  preview: SyncPeer | null
  previewAddress: string
  previewBusy: boolean
  manualAddress: string
  mode: SyncMode
  /** 是否同步 data/library（资料库图片、规格分片、标准件 / 接插件库等）。 */
  includeLibrary: boolean
  pullBusy: boolean
  summary: SyncSummary | null
  lastError: string
}>()

const emit = defineEmits<{
  (e: 'update:manualAddress', value: string): void
  (e: 'update:mode', value: SyncMode): void
  (e: 'update:includeLibrary', value: boolean): void
  (e: 'scan'): void
  (e: 'scanQr'): void
  (e: 'selectPeer', peer: SyncPeer): void
  (e: 'connect'): void
  (e: 'refreshPreview'): void
  (e: 'sync'): void
}>()

const addressModel = computed({
  get: () => props.manualAddress,
  set: (value: string) => emit('update:manualAddress', value)
})

const actionWarn = computed(() => {
  if (props.mode === 'overwrite') {
    return props.includeLibrary
      ? '本机基础数据与资料库都将被共享端替换，本机独有文件移入回收站。'
      : '本机基础数据将被共享端替换，本机 data/library 资料库保留不动。'
  }
  return props.includeLibrary
    ? '共享端的同名文件（含资料库）会覆盖本机，本机独有内容保留。'
    : '共享端的同名基础文件会覆盖本机；本机独有内容与 data/library 保留。'
})

const syncButtonLabel = computed(() => {
  const kind = props.mode === 'incremental' ? '增量' : '覆盖'
  return `开始${kind}同步${props.includeLibrary ? '（含 library）' : '（不含 library）'}`
})

function isSelectedPeer(peer: SyncPeer): boolean {
  return Boolean(props.preview) && props.previewAddress === `${peer.host}:${peer.port}`
}
</script>

<template>
  <SettingGroup
    title="从共享端同步到本机（本机 B）"
    desc="扫描同一局域网里的共享设备，或手动输入地址；先预览，再选择增量或覆盖以及是否含资料库。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M8 2.2v7.2M5.1 6.8 8 9.7l2.9-2.9M3 11.2v1.5c0 .6.5 1.1 1.1 1.1h7.8c.6 0 1.1-.5 1.1-1.1v-1.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </template>
    <template #actions>
      <div class="pull-actions">
        <el-button
          v-if="canScanQr"
          size="small"
          type="primary"
          plain
          :icon="Camera"
          :loading="qrBusy"
          :disabled="previewBusy"
          @click="emit('scanQr')"
        >
          扫码添加
        </el-button>
        <el-button size="small" :icon="Refresh" :loading="scanBusy" :disabled="qrBusy" @click="emit('scan')">
          扫描设备
        </el-button>
      </div>
    </template>

    <SettingRow
      block
      label="局域网设备"
      :desc="
        canScanQr
          ? '扫描同一局域网里的共享设备，或点右上角「扫码添加」对准 Windows 端「本机共享」里的二维码，识别后自动连接。'
          : '扫描同一局域网里的共享设备；扫描不到时多半是路由器拦截了广播或设备不在同一网段，可直接用下方地址连接。'
      "
    >
      <div v-if="peers.length" class="peer-list">
        <button
          v-for="peer in peers"
          :key="`${peer.host}:${peer.port}`"
          type="button"
          class="peer-item"
          :class="{ selected: isSelectedPeer(peer) }"
          @click="emit('selectPeer', peer)"
        >
          <span class="peer-main">
            <b>{{ peer.name }}</b>
            <small>{{ peer.host }}:{{ peer.port }} · {{ peer.files }} 个文件 · {{ fmtBytes(peer.bytes) }}</small>
          </span>
          <span class="peer-pick">{{ isSelectedPeer(peer) ? '已连接' : '选择' }}</span>
        </button>
      </div>
      <div v-else class="empty-box row-empty">
        {{
          scanned
            ? canScanQr
              ? '没有扫描到共享设备。请确认共享端已开启、两台设备在同一 Wi-Fi / 局域网；也可以点右上角「扫码添加」对准 Windows 端二维码。'
              : '没有扫描到共享设备。请确认共享端已开启、两台设备在同一 Wi-Fi / 局域网，或手动输入地址。'
            : canScanQr
              ? '点右上角「扫描设备」查找已开启共享的设备，或点「扫码添加」对准 Windows 端「本机共享」里的二维码。'
              : '点右上角「扫描设备」查找已开启共享的设备。'
        }}
      </div>
    </SettingRow>

    <SettingRow
      block
      label="手动连接"
      desc="输入共享端界面上显示的地址（默认端口 47821），例如 192.168.1.8:47821。"
    >
      <div class="connect-line">
        <el-input
          v-model="addressModel"
          class="address-input"
          placeholder="192.168.1.8:47821"
          clearable
          @keyup.enter="emit('connect')"
        />
        <el-button type="primary" plain :loading="previewBusy" @click="emit('connect')">
          连接并预览
        </el-button>
      </div>
    </SettingRow>

    <div v-if="preview" class="preview-card">
      <div class="preview-head">
        <span class="ok-dot" aria-hidden="true" />
        <div class="preview-title">
          <b>已连接：{{ preview.name }}</b>
          <small>{{ previewAddress }} · {{ preview.files }} 个文件 · {{ fmtBytes(preview.bytes) }} · 快照 {{ preview.createdAt }} · {{ includeLibrary ? '含 library' : '不含 library' }}</small>
        </div>
        <el-button size="small" text :loading="previewBusy" @click="emit('refreshPreview')">刷新</el-button>
      </div>

      <div class="mode-grid" role="radiogroup" aria-label="同步方式">
        <button
          type="button"
          class="mode-card"
          :class="{ active: mode === 'incremental' }"
          role="radio"
          :aria-checked="mode === 'incremental'"
          @click="emit('update:mode', 'incremental')"
        >
          <span class="mode-radio" aria-hidden="true" />
          <span class="mode-body">
            <span class="mode-title">增量同步 <em class="mode-badge">推荐</em></span>
            <span class="mode-desc">只下载有变化的文件；保留本机独有的文件和数据库行，同主键数据以共享端为准，不传播删除。</span>
            <span class="mode-tags"><i>日常双端同步</i><i>保留本机独有内容</i></span>
          </span>
        </button>
        <button
          type="button"
          class="mode-card"
          :class="{ active: mode === 'overwrite' }"
          role="radio"
          :aria-checked="mode === 'overwrite'"
          @click="emit('update:mode', 'overwrite')"
        >
          <span class="mode-radio" aria-hidden="true" />
          <span class="mode-body">
            <span class="mode-title">覆盖同步</span>
            <span class="mode-desc">用共享端替换本机基础数据（资料库是否替换见下方范围选项）；本机独有的基础文件移入回收站，数据库不会保留本机独有行。</span>
            <span class="mode-tags danger"><i>整机重置 / 新设备初始化</i><i>以共享端为准</i></span>
          </span>
        </button>
      </div>

      <SyncLibraryScope
        :mode="mode"
        :include-library="includeLibrary"
        @update:include-library="emit('update:includeLibrary', $event)"
      />

      <div class="sync-actions">
        <el-button type="primary" :loading="pullBusy" :disabled="pullBusy || scanBusy || previewBusy" @click="emit('sync')">
          {{ syncButtonLabel }}
        </el-button>
        <span class="sync-warn">{{ actionWarn }}</span>
      </div>
    </div>
    <div v-else class="empty-box">
      还没有连接共享端。先扫描选择设备或输入地址，连接并预览后再选择同步方式。
    </div>

    <div v-if="lastError" class="sync-error" role="alert">
      <b>同步没有完成</b>
      <p>{{ lastError }}</p>
    </div>

    <div v-if="summary" class="sync-result">
      <div class="result-head">
        <span class="ok-dot" aria-hidden="true" />
        <b>同步完成</b>
        <small>{{ syncModeLabel(summary.mode, summary.includeLibrary) }} · {{ summary.deviceName }}</small>
      </div>
      <p class="result-msg">{{ summary.message }}</p>
      <div class="result-chips">
        <span>下载 {{ summary.downloaded }} 个文件</span>
        <span>写入 {{ summary.copied }} 个</span>
        <span v-if="summary.skipped">跳过 {{ summary.skipped }} 个未变化</span>
        <span v-if="summary.mergedRows">合并数据库 {{ summary.mergedRows }} 行</span>
        <span v-if="summary.trashed">回收站 {{ summary.trashed }} 项</span>
      </div>
      <p class="result-backup">
        同步前备份已保留：<code>{{ summary.backupName }}</code>，可在下方「同步前备份与恢复」里还原。
        页面、模板与项目清单已重新加载；若其他页面仍处于打开状态，请重新进入查看最新数据。
      </p>
    </div>

    <template #foot>
      同步前会先校验全部下载文件，再自动备份本机数据；网络失败、校验失败或版本不兼容时不会改动本机数据。
      覆盖与增量都遵循「共享端为准，删除不传播」；覆盖模式含 library 时本机独有旧资料文件移入回收站，不含 library 时本机资料库原样保留。
    </template>
  </SettingGroup>
</template>

<style scoped>
.pull-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}
.peer-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 100%;
}
.peer-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  width: 100%;
  padding: 9px 11px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text);
  text-align: left;
  cursor: pointer;
  font: inherit;
  transition: border-color 0.15s, background 0.15s;
}
.peer-item:hover,
.peer-item.selected {
  border-color: var(--color-accent);
  background: var(--color-accent-soft-subtle);
}
.peer-main {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}
.peer-main b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.peer-main small {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  word-break: break-all;
}
.peer-pick {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-accent);
  padding: 4px 9px;
  border-radius: var(--radius-micro);
  background: var(--color-accent-soft-subtle);
}
.empty-box {
  margin: 0 16px 14px;
  padding: 14px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-muted);
  background: var(--color-surface-subtle);
}
.empty-box.row-empty {
  margin: 0;
}
.connect-line {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  flex-wrap: wrap;
}
.address-input {
  flex: 1;
  min-width: 200px;
}
.preview-card,
.sync-result {
  margin: 0 16px 14px;
  padding: 13px 14px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
}
.preview-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.preview-head,
.result-head {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.preview-title {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.preview-title b {
  font-size: var(--font-size-md);
  color: var(--color-text);
}
.preview-title small {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  word-break: break-all;
}
.ok-dot {
  width: 8px;
  height: 8px;
  flex: none;
  border-radius: 50%;
  background: var(--color-success);
}
.mode-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.mode-card {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  padding: 11px 12px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text);
  text-align: left;
  font: inherit;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s, box-shadow 0.15s;
}
.mode-card:hover {
  border-color: var(--color-accent);
}
.mode-card.active {
  border-color: var(--color-accent);
  background: var(--color-accent-soft-subtle);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-accent) 14%, transparent);
}
.mode-radio {
  width: 15px;
  height: 15px;
  flex: none;
  margin-top: 2px;
  border-radius: 50%;
  border: 1.5px solid var(--color-text-faint);
  background: var(--color-surface);
  position: relative;
}
.mode-card.active .mode-radio {
  border-color: var(--color-accent);
}
.mode-card.active .mode-radio::after {
  content: '';
  position: absolute;
  inset: 3px;
  border-radius: 50%;
  background: var(--color-accent);
}
.mode-body {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.mode-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}
.mode-badge {
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--color-success-soft);
  color: var(--color-success);
  font-size: var(--font-size-xs);
  font-style: normal;
  font-weight: var(--font-weight-medium);
}
.mode-desc {
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--color-text-muted);
}
.mode-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  margin-top: 2px;
}
.mode-tags i,
.result-chips span {
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
  font-style: normal;
}
.mode-tags.danger i {
  color: var(--color-warning);
  border-color: color-mix(in srgb, var(--color-warning) 35%, var(--color-border-subtle));
  background: var(--color-warning-soft);
}
.sync-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.sync-warn {
  font-size: var(--font-size-xs);
  line-height: 1.55;
  color: var(--color-text-muted);
}
.sync-error {
  margin: 0 16px 14px;
  padding: 11px 13px;
  border: 1px solid color-mix(in srgb, var(--color-danger) 40%, var(--color-border-subtle));
  border-radius: var(--radius-control);
  background: var(--color-danger-soft);
  color: var(--color-danger);
  font-size: var(--font-size-sm);
}
.sync-error b {
  display: block;
  margin-bottom: 3px;
}
.sync-error p {
  margin: 0;
  line-height: 1.65;
  white-space: pre-wrap;
  word-break: break-word;
}
.sync-result {
  border-color: color-mix(in srgb, var(--color-success) 35%, var(--color-border-subtle));
  background: var(--color-success-soft);
}
.result-head b {
  font-size: var(--font-size-md);
  color: var(--color-text);
}
.result-head small {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
}
.result-msg {
  margin: 7px 0 8px;
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text);
}
.result-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.result-backup {
  margin: 9px 0 0;
  font-size: var(--font-size-xs);
  line-height: 1.7;
  color: var(--color-text-muted);
}
.result-backup code {
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  background: var(--color-surface);
  font-family: var(--font-mono);
}
@media (max-width: 720px) {
  .mode-grid {
    grid-template-columns: 1fr;
  }
}
</style>
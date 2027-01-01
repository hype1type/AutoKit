<script setup lang="ts">
/** 双端同步 · 本机共享（A 端）卡片：只展示，状态与动作都在 SyncPane。 */
import { computed } from 'vue'

import type { SyncHostStatus } from '../../api/sync'
import { fmtBytes } from '../../ui/syncFormat'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'
import SyncQrCode from './SyncQrCode.vue'

const props = defineProps<{
  host: SyncHostStatus | null
  sharing: boolean
  deviceName: string
  hostBusy: boolean
  /** 是否显示共享地址二维码（仅 Windows 共享端显示，安卓端用扫码入口）。 */
  showQr: boolean
  qrMatrix: boolean[][]
}>()

const emit = defineEmits<{
  (e: 'update:deviceName', value: string): void
  (e: 'toggle'): void
  (e: 'copy', address: string): void
}>()

const nameModel = computed({
  get: () => props.deviceName,
  set: (value: string) => emit('update:deviceName', value)
})
const shareAddress = computed(() => props.host?.addresses[0] ?? '')
</script>

<template>
  <SettingGroup
    title="本机共享（共享端 A）"
    desc="把本机内容数据共享给同一局域网里的另一台设备；开始共享只做基础数据快照，资料库按需同步。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <circle cx="8" cy="3.2" r="1.7" fill="none" stroke="currentColor" stroke-width="1.35" />
        <circle cx="3.4" cy="11.8" r="1.7" fill="none" stroke="currentColor" stroke-width="1.35" />
        <circle cx="12.6" cy="11.8" r="1.7" fill="none" stroke="currentColor" stroke-width="1.35" />
        <path d="M7.1 4.7 4.2 10.3M8.9 4.7l2.9 5.6M5.1 11.8h5.8" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </svg>
    </template>
    <template #actions>
      <span class="status-pill" :class="{ on: sharing }"><i class="dot" />{{ sharing ? '共享中' : '未共享' }}</span>
      <el-button v-if="sharing" size="small" type="danger" plain :loading="hostBusy" @click="emit('toggle')">
        停止共享
      </el-button>
      <el-button v-else size="small" type="primary" :loading="hostBusy" @click="emit('toggle')">
        开始共享
      </el-button>
    </template>

    <SettingRow label="设备名称" desc="对方扫描或连接时看到的名字，默认用本机主机名。">
      <el-input
        v-model="nameModel"
        class="name-input"
        maxlength="32"
        :disabled="sharing || hostBusy"
        placeholder="例如 车间电脑-A"
        clearable
      />
    </SettingRow>

    <div v-if="sharing && host" class="share-card">
      <div class="share-body">
        <div class="share-info">
          <div class="share-head">
            <span class="pulse" aria-hidden="true" />
            <b>{{ host.deviceName || deviceName || '本机' }} 正在共享</b>
            <small>快照 {{ host.createdAt }}</small>
          </div>
          <div class="addr-line">
            <span class="addr-label">连接地址</span>
            <code class="addr">{{ host.addresses.join('  /  ') || '—' }}</code>
            <el-button size="small" :disabled="!shareAddress" @click="emit('copy', shareAddress)">复制</el-button>
          </div>
          <div class="share-meta">
            <span>{{ host.files }} 个基础文件</span>
            <span>{{ fmtBytes(host.bytes) }}</span>
            <span>端口 {{ host.port }}</span>
            <span v-if="host.libraryAvailable">资料库按需同步</span>
          </div>
          <p class="share-tip">
            快照已排除 <code>data/library</code>（规格图片、规格分片等），开始共享更快；对方选择「含 library」时再按需读取资料库并缓存变化。
            同一 Wi-Fi / 局域网里的设备打开「双端同步 → 从共享端同步到本机」，
            <template v-if="showQr">
              点「扫描设备」，或用安卓端点「扫码添加」对准右侧二维码；也可直接输入上面的地址。
            </template>
            <template v-else>扫描或输入上面的地址即可。</template>
            离开设置页后共享会继续，直到点「停止共享」或退出程序；首次开启若系统弹出防火墙提示，请允许专用网络访问。
          </p>
        </div>
        <div v-if="showQr && qrMatrix.length" class="qr-box">
          <div class="qr-canvas"><SyncQrCode :matrix="qrMatrix" /></div>
          <span>安卓端扫码添加</span>
        </div>
      </div>
    </div>
    <div v-else class="share-empty">
      <b>还没有开启共享</b>
      <span>
        填好设备名后点右上角「开始共享」，本机会为当前数据目录生成一份不含 <code>data/library</code> 的基础快照并开始监听局域网连接。
        <template v-if="showQr">开启后这里会显示连接地址和二维码，安卓端点「扫码添加」对准二维码即可连接。</template>
      </span>
    </div>

    <template #foot>
      共享的是 <code>carre/data/</code> 内容数据：数据库、页面、模板、线束项目等走基础快照；
      <code>data/library/</code>（规格图片、分片、标准件 / 接插件库等）不预先复制，对方勾选「含 library」时按需读取；
      <code>carre/config/</code>（注册信息、界面偏好、外部程序路径）与日志不会跨设备。
    </template>
  </SettingGroup>
</template>

<style scoped>
.status-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}
.status-pill .dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-text-faint);
}
.status-pill.on {
  color: var(--color-success);
}
.status-pill.on .dot {
  background: var(--color-success);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-success) 18%, transparent);
}
.name-input {
  width: 220px;
}
.share-card {
  margin: 0 16px 14px;
  padding: 13px 14px;
  border: 1px solid color-mix(in srgb, var(--color-success) 35%, var(--color-border-subtle));
  border-radius: var(--radius-control);
  background: var(--color-success-soft);
}
.share-body {
  display: flex;
  align-items: flex-start;
  gap: 16px;
}
.share-info {
  flex: 1;
  min-width: 0;
}
.qr-box {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 8px 8px 7px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  box-shadow: 0 2px 10px rgba(0, 0, 0, 0.08);
}
.qr-canvas {
  width: 132px;
  height: 132px;
  overflow: hidden;
}
.qr-box span {
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
  line-height: 1.2;
}
.share-head {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.share-head b {
  font-size: var(--font-size-md);
  color: var(--color-text);
}
.share-head small {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
}
.pulse {
  width: 8px;
  height: 8px;
  flex: none;
  border-radius: 50%;
  background: var(--color-success);
  animation: sync-pulse 1.8s ease-in-out infinite;
}
@keyframes sync-pulse {
  0%,
  100% {
    box-shadow: 0 0 0 0 color-mix(in srgb, var(--color-success) 35%, transparent);
  }
  50% {
    box-shadow: 0 0 0 5px transparent;
  }
}
.addr-line {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-top: 10px;
  flex-wrap: wrap;
}
.addr-label {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}
.addr {
  padding: 3px 8px;
  border-radius: var(--radius-micro);
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  color: var(--color-text);
  word-break: break-all;
}
.share-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 9px;
}
.share-meta span {
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
.share-tip {
  margin: 9px 0 0;
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-muted);
}
.share-empty {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: 0 16px 14px;
  padding: 14px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-muted);
  background: var(--color-surface-subtle);
}
.share-empty b {
  color: var(--color-text);
  font-size: var(--font-size-md);
}
@media (max-width: 720px) {
  .name-input {
    width: 100%;
  }
  .share-body {
    flex-direction: column;
    align-items: stretch;
  }
  .qr-box {
    align-self: center;
  }
}
</style>
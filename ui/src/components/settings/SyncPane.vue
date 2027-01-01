<script setup lang="ts">
/**
 * 双端同步页：本机共享（A 端）→ 扫描 / 手动连接 → 预览并选择增量 / 覆盖 → 同步前备份与恢复。
 *
 * 所有网络、快照、SQLite 合并都在 Rust core（`carre_core::sync`）里完成；这里只持有状态并编排界面。
 * 三张卡片拆成纯展示子组件（`SyncShareGroup` / `SyncPullGroup` / `SyncBackupGroup`），
 * 选择同步方式用两张自绘卡片，不用原生 `<select>`（Android WebView 的系统弹层是黑底白字）。
 */
import { computed, onMounted, ref, watch } from 'vue'

import { copyText } from '../../ui/clipboard'
import { isAndroidClient } from '../../ui/platform'
import { parseQrAddress } from '../../ui/syncFormat'
import { isCancelled } from '../../api/jobs'
import {
  deleteBackup,
  listBackups,
  makeBackup,
  openDir,
  restoreBackup,
  type BackupRow
} from '../../api/maintenance'
import {
  syncDeviceInfo,
  syncDiscover,
  syncHostStart,
  syncHostStatus,
  syncHostStop,
  syncLocalNetworkGranted,
  syncPreview,
  syncPull,
  syncQrMatrix,
  syncRequestLocalNetwork,
  syncScanQr,
  type SyncDeviceInfo,
  type SyncHostStatus,
  type SyncMode,
  type SyncPeer,
  type SyncSummary
} from '../../api/sync'
import { runJob } from '../../composables/useJob'
import { useAppStore } from '../../stores/app'
import { confirmAction, toast, toastError, toastOk } from '../../ui/feedback'
import SyncBackupGroup from './SyncBackupGroup.vue'
import SyncPullGroup from './SyncPullGroup.vue'
import SyncShareGroup from './SyncShareGroup.vue'

const NAME_KEY = 'autokit.sync.deviceName'

const app = useAppStore()
const device = ref<SyncDeviceInfo | null>(null)
const deviceName = ref('')
const host = ref<SyncHostStatus | null>(null)
const hostBusy = ref(false)

const scanBusy = ref(false)
const scanned = ref(false)
const peers = ref<SyncPeer[]>([])
const qrBusy = ref(false)

// 只有 Windows 共享端显示二维码；安卓端提供「扫码添加」入口。
const android = isAndroidClient()
const qrMatrix = ref<boolean[][]>([])
let qrToken = 0

const manualAddress = ref('')
const preview = ref<SyncPeer | null>(null)
const previewAddress = ref('')
const previewBusy = ref(false)
let previewToken = 0

const mode = ref<SyncMode>('incremental')
/** 是否同步 data/library（图片 / 规格分片等大头）；独立于增量 / 覆盖模式。 */
const includeLibrary = ref(false)
const pullBusy = ref(false)
const summary = ref<SyncSummary | null>(null)
const lastError = ref('')

const backups = ref<BackupRow[]>([])
const backupBusy = ref(false)

// Android 17 起，targetSdk 37 的应用默认无法访问局域网（广播 EPERM、连接超时）。
// 桌面端这两个接口恒返回 true，不显示任何提示。
const localNetworkGranted = ref(true)
const localNetworkBusy = ref(false)

const sharing = computed(() => Boolean(host.value?.active))
const canReveal = computed(() => app.capabilities.folderReveal)

async function refreshLocalNetwork(): Promise<boolean> {
  try {
    localNetworkGranted.value = await syncLocalNetworkGranted()
  } catch {
    // 旧版本后端没有该命令时按已授权处理，不阻断同步。
    localNetworkGranted.value = true
  }
  return localNetworkGranted.value
}

async function requestLocalNetwork(): Promise<boolean> {
  if (localNetworkBusy.value) return localNetworkGranted.value
  localNetworkBusy.value = true
  try {
    localNetworkGranted.value = await syncRequestLocalNetwork()
    if (!localNetworkGranted.value) {
      toast('需要允许「附近的设备」权限才能访问局域网，请到系统设置中为汽车工具箱开启', 'error')
    }
    return localNetworkGranted.value
  } catch (err) {
    toastError(err, '申请本地网络权限失败')
    return false
  } finally {
    localNetworkBusy.value = false
  }
}

async function ensureLocalNetwork(): Promise<boolean> {
  if (await refreshLocalNetwork()) return true
  return requestLocalNetwork()
}

function readSavedName(): string {
  try {
    return localStorage.getItem(NAME_KEY) ?? ''
  } catch {
    return ''
  }
}

function saveName(name: string): void {
  try {
    if (name) localStorage.setItem(NAME_KEY, name)
    else localStorage.removeItem(NAME_KEY)
  } catch {
    /* 存储不可用只影响下次默认值，不影响共享 */
  }
}

async function reloadBackups(): Promise<void> {
  backups.value = await listBackups().catch(() => [])
}

onMounted(async () => {
  const [info, status] = await Promise.all([
    syncDeviceInfo().catch(() => null),
    syncHostStatus().catch(() => null)
  ])
  device.value = info
  host.value = status
  deviceName.value = readSavedName() || status?.deviceName || info?.deviceName || ''
  // 进入同步页时如果还没授权，直接把系统授权框弹出来（用户拒绝后由顶部提示条再引导）。
  if (!(await refreshLocalNetwork())) {
    try {
      localNetworkGranted.value = await syncRequestLocalNetwork()
    } catch {
      localNetworkGranted.value = false
    }
  }
  await reloadBackups()
})

async function toggleHost(): Promise<void> {
  if (!sharing.value && !(await ensureLocalNetwork())) return
  hostBusy.value = true
  try {
    if (sharing.value) {
      host.value = await syncHostStop()
      toastOk('已停止共享')
    } else {
      const name = deviceName.value.trim() || device.value?.deviceName || undefined
      saveName(deviceName.value.trim())
      host.value = await syncHostStart(name)
      toastOk(`已开启共享：${host.value.addresses.join(' / ')}`)
    }
  } catch (err) {
    toastError(err, sharing.value ? '停止共享失败' : '开启共享失败')
  } finally {
    hostBusy.value = false
  }
}

async function copyAddress(address: string): Promise<void> {
  if (!address) return
  try {
    if (!(await copyText(address))) throw new Error('当前环境无法访问剪贴板')
    toastOk('已复制连接地址')
  } catch (err) {
    toastError(err, '复制失败')
  }
}

/** 共享地址变化时重算二维码矩阵（仅 Windows 端）；请求号防止旧结果覆盖新地址。 */
async function refreshQrMatrix(address: string): Promise<void> {
  const token = ++qrToken
  if (android || !address) {
    qrMatrix.value = []
    return
  }
  try {
    const matrix = await syncQrMatrix(address)
    if (token === qrToken) qrMatrix.value = matrix
  } catch {
    if (token === qrToken) qrMatrix.value = []
  }
}

watch(
  () => host.value?.addresses?.[0] ?? '',
  (address) => {
    void refreshQrMatrix(address)
  },
  { immediate: true }
)

/** 安卓端：打开实时扫码页，对准 Windows 端二维码自动识别 → 解出地址 → 填入并连接预览。 */
async function scanQrAdd(): Promise<void> {
  if (qrBusy.value) return
  if (!(await ensureLocalNetwork())) return
  qrBusy.value = true
  try {
    const raw = await syncScanQr()
    if (raw == null) return
    const addr = parseQrAddress(raw)
    if (!addr) {
      toast('二维码里不是有效的共享端地址，请确认扫的是 Windows 端「本机共享」里的二维码', 'error')
      return
    }
    manualAddress.value = addr
    await loadPreview(addr)
  } catch (err) {
    toastError(err, '扫码失败')
  } finally {
    qrBusy.value = false
  }
}

async function openBackupsDir(): Promise<void> {
  try {
    await openDir('backups')
  } catch (err) {
    toastError(err, '打开备份目录失败')
  }
}

async function scanLan(): Promise<void> {
  if (!(await ensureLocalNetwork())) return
  scanBusy.value = true
  try {
    peers.value = await syncDiscover(2500)
    scanned.value = true
    if (peers.value.length === 0) {
      toast('没有扫描到共享设备，可手动输入共享端地址', 'info')
    }
  } catch (err) {
    toastError(err, '扫描局域网失败')
  } finally {
    scanBusy.value = false
  }
}

async function loadPreview(address: string, quiet = false): Promise<void> {
  const addr = address.trim()
  if (!addr) {
    toast('请先填写共享端地址，例如 192.168.1.8:47821', 'error')
    return
  }
  if (!(await ensureLocalNetwork())) return
  const token = ++previewToken
  previewBusy.value = true
  if (!quiet) {
    preview.value = null
    previewAddress.value = ''
  }
  lastError.value = ''
  try {
    const result = await syncPreview(addr, includeLibrary.value)
    if (token !== previewToken) return
    preview.value = result
    previewAddress.value = addr
    manualAddress.value = addr
    if (!quiet) summary.value = null
    if (!quiet) toastOk(`已连接共享端：${preview.value.name}`)
  } catch (err) {
    if (token !== previewToken) return
    preview.value = null
    if (!quiet) previewAddress.value = ''
    lastError.value = typeof err === 'string' ? err : err instanceof Error ? err.message : String(err)
    toastError(err, quiet ? '刷新资料库范围失败' : '连接共享端失败')
  } finally {
    if (token === previewToken) previewBusy.value = false
  }
}

// 切换「含 library」时重新向共享端要一次对应范围的清单，预览里的文件数与大小才和实际同步一致。
watch(includeLibrary, () => {
  if (previewAddress.value) void loadPreview(previewAddress.value, true)
})

async function selectPeer(peer: SyncPeer): Promise<void> {
  manualAddress.value = `${peer.host}:${peer.port}`
  await loadPreview(manualAddress.value)
}

async function connectManual(): Promise<void> {
  await loadPreview(manualAddress.value)
}

async function refreshPreview(): Promise<void> {
  await loadPreview(previewAddress.value, true)
}

async function startSync(): Promise<void> {
  if (!preview.value || !previewAddress.value) {
    toast('请先扫描选择设备或手动连接共享端', 'error')
    return
  }
  if (!(await ensureLocalNetwork())) return
  const who = preview.value.name
  const overwrite = mode.value === 'overwrite'
  const withLibrary = includeLibrary.value
  const message = overwrite
    ? withLibrary
      ? `从「${who}」含 library 覆盖同步到本机？\n\n· 本机基础数据与资料库（data/library）将变成共享端的完整副本\n· 本机独有的文件（含旧资料库文件）会移入回收站，数据库独有行不会保留\n· 开始前会自动备份当前数据，可在下方还原`
      : `从「${who}」不含 library 覆盖同步到本机？\n\n· 本机基础数据（db / json 等）将变成共享端的完整副本\n· 本机 data/library 资料库原样保留，不会被清掉\n· 其他本机独有文件移入回收站，数据库独有行不会保留\n· 开始前会自动备份当前数据，可在下方还原`
    : withLibrary
      ? `从「${who}」含 library 增量同步到本机？\n\n· 只下载有变化的文件（含 data/library 资料库）\n· 本机独有的文件与数据库行保留，不传播删除\n· 开始前会自动备份当前数据，可在下方还原`
      : `从「${who}」不含 library 增量同步到本机？\n\n· 只下载有变化的基础数据，本机 data/library 资料库不会被下载覆盖\n· 本机独有的文件与数据库行保留，不传播删除\n· 开始前会自动备份当前数据，可在下方还原`
  const modeText = `${overwrite ? '覆盖同步' : '增量同步'}${withLibrary ? '（含 library）' : '（不含 library）'}`
  const ok = await confirmAction(message, {
    title: modeText,
    danger: overwrite,
    confirmText: overwrite ? '覆盖本机并同步' : '开始同步'
  })
  if (!ok) return

  pullBusy.value = true
  lastError.value = ''
  summary.value = null
  try {
    const result = await runJob('sync', overwrite ? '正在覆盖同步…' : '正在增量同步…', (id) =>
      syncPull(previewAddress.value, mode.value, withLibrary, id)
    )
    summary.value = result
    await reloadBackups()
    await app.loadPageTools().catch(() => undefined)
    await app.loadProjects().catch(() => undefined)
    toastOk('同步完成，数据已重新加载')
  } catch (err) {
    if (isCancelled(err)) {
      app.setStatus('已取消同步', 'info')
    } else {
      lastError.value = typeof err === 'string' ? err : err instanceof Error ? err.message : String(err)
      toastError(err, '同步失败')
      await reloadBackups()
    }
  } finally {
    pullBusy.value = false
  }
}

async function doBackup(): Promise<void> {
  backupBusy.value = true
  try {
    const row = await runJob('backup', '正在备份整库…', (id) => makeBackup(id, '手动'))
    await reloadBackups()
    toastOk(`备份完成：${row.name}（${row.summary}）`)
  } catch (err) {
    if (!isCancelled(err)) toastError(err, '备份失败')
  } finally {
    backupBusy.value = false
  }
}

async function restoreFromBackup(row: BackupRow): Promise<void> {
  const ok = await confirmAction(
    `还原备份「${row.name}」？\n\n当前数据会被备份内容覆盖；还原前会自动再做一次安全备份。`,
    { title: '还原备份', danger: true, confirmText: '还原' }
  )
  if (!ok) return
  backupBusy.value = true
  try {
    const result = await runJob('restore', '正在还原备份…', (id) => restoreBackup(row.name, id))
    await reloadBackups()
    await app.loadPageTools().catch(() => undefined)
    await app.loadProjects().catch(() => undefined)
    toastOk(`已还原 ${result.files} 个文件`)
  } catch (err) {
    if (isCancelled(err)) app.setStatus('已取消还原', 'info')
    else toastError(err, '还原失败')
  } finally {
    backupBusy.value = false
  }
}

async function deleteFromBackup(row: BackupRow): Promise<void> {
  const ok = await confirmAction(
    `彻底删除备份「${row.name}」？\n\n删除后无法再用这份备份还原，但不会影响当前数据。`,
    { title: '删除备份', danger: true, confirmText: '删除备份' }
  )
  if (!ok) return
  backupBusy.value = true
  try {
    await deleteBackup(row.name)
    await reloadBackups()
    toastOk(`已删除备份：${row.name}`)
  } catch (err) {
    toastError(err, '删除备份失败')
  } finally {
    backupBusy.value = false
  }
}
</script>

<template>
  <div v-if="!localNetworkGranted" class="sync-perm-banner">
    <span>安卓 17 默认禁止访问局域网，需要允许「附近的设备」权限才能扫描和连接共享端。</span>
    <el-button size="small" :loading="localNetworkBusy" @click="requestLocalNetwork">去授权</el-button>
  </div>
  <SyncShareGroup
    v-model:device-name="deviceName"
    :host="host"
    :sharing="sharing"
    :host-busy="hostBusy"
    :show-qr="!android"
    :qr-matrix="qrMatrix"
    @toggle="toggleHost"
    @copy="copyAddress"
  />
  <SyncPullGroup
    v-model:manual-address="manualAddress"
    v-model:mode="mode"
    v-model:include-library="includeLibrary"
    :peers="peers"
    :scanned="scanned"
    :scan-busy="scanBusy"
    :can-scan-qr="android"
    :qr-busy="qrBusy"
    :preview="preview"
    :preview-address="previewAddress"
    :preview-busy="previewBusy"
    :pull-busy="pullBusy"
    :summary="summary"
    :last-error="lastError"
    @scan="scanLan"
    @scan-qr="scanQrAdd"
    @select-peer="selectPeer"
    @connect="connectManual"
    @refresh-preview="refreshPreview"
    @sync="startSync"
  />
  <SyncBackupGroup
    :backups="backups"
    :backup-busy="backupBusy"
    :can-reveal="canReveal"
    @reveal="openBackupsDir"
    @refresh="reloadBackups"
    @backup="doBackup"
    @restore="restoreFromBackup"
    @delete="deleteFromBackup"
  />
</template>

<style scoped>
.sync-perm-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
  padding: 10px 14px;
  border: 1px solid color-mix(in srgb, var(--color-warning) 45%, transparent);
  border-radius: var(--radius-control);
  background: var(--color-warning-soft);
  color: var(--color-text);
  font-size: var(--font-size-sm);
  line-height: 1.5;
}
</style>
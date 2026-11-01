<script setup lang="ts">
/**
 * 设置面板（旧版 settings/ 那一套：界面、备份、清理、日志、注册）。
 *
 * 每个改动都落 core 的 `UiState` / `ConfigManager`，**重启保持**；
 * 备份/还原、孤儿清理、日志读取全部走 command（§4 数据目录兼容）。
 */
import { computed, onMounted, ref } from 'vue'

import {
  makeBackup,
  licenseStatus,
  listBackups,
  openDir,
  pathsView,
  recentLogs,
  restoreBackup,
  saveLicense,
  scanOrphans,
  trashAllOrphans,
  trashOrphan,
  type BackupRow,
  type LicenseView,
  type OrphanRow,
  type PathsView
} from '../api/maintenance'
import { resetUi, saveUi, settingsView, type SettingsView } from '../api/settings'
import { imageTrash, purgeTrashedImage, restoreTrashedImage, thumbBytes, type TrashRow } from '../api/image'
import { errorText } from '../api/ipc'
import { useAppStore } from '../stores/app'

const app = useAppStore()

const settings = ref<SettingsView | null>(null)
const backups = ref<BackupRow[]>([])
const orphans = ref<OrphanRow[]>([])
const trash = ref<TrashRow[]>([])
const thumbs = ref<Record<string, string>>({})
const paths = ref<PathsView | null>(null)
const license = ref<LicenseView | null>(null)
const licenseInput = ref('')
const busy = ref(false)
const tab = ref<'ui' | 'data' | 'clean' | 'about'>('ui')

const limits = computed(() => settings.value?.limits)
const ui = computed(() => settings.value?.ui)

async function reload() {
  try {
    settings.value = await settingsView()
    paths.value = await pathsView()
    license.value = await licenseStatus()
    licenseInput.value = license.value.code
  } catch (err) {
    app.fail(err, '读取设置失败')
  }
}

async function reloadBackups() {
  backups.value = await listBackups().catch(() => [])
}

async function reloadTrash() {
  trash.value = await imageTrash().catch(() => [])
  for (const item of trash.value) {
    if (thumbs.value[item.file]) continue
    try {
      const bytes = await thumbBytes(item.path)
      thumbs.value[item.file] = URL.createObjectURL(new Blob([bytes]))
    } catch {
      thumbs.value[item.file] = ''
    }
  }
}

// ---- 界面 ----

async function updateUi(patch: Record<string, unknown>) {
  try {
    const next = await saveUi(patch)
    if (settings.value) settings.value.ui = next
    app.dark = next.themeDark
    document.documentElement.dataset.theme = next.themeDark ? 'dark' : ''
    app.setStatus('设置已保存', 'ok')
  } catch (err) {
    app.fail(err, '保存设置失败')
  }
}

async function toggleTopmost(event: Event) {
  const checked = (event.target as HTMLInputElement).checked
  await updateUi({ windowTopmost: checked })
  app.topmost = checked
}

async function doResetUi() {
  if (!window.confirm('把界面设置恢复成默认？（输出字段与历史库不动）')) return
  try {
    await resetUi()
    await reload()
    app.setStatus('界面设置已恢复默认', 'ok')
  } catch (err) {
    app.fail(err, '恢复默认失败')
  }
}

// ---- 备份 ----

async function doBackup() {
  busy.value = true
  try {
    const row = await makeBackup('手动')
    await reloadBackups()
    app.setStatus(`备份完成：${row.name}（${row.summary}）`, 'ok')
  } catch (err) {
    app.fail(err, '备份失败')
  } finally {
    busy.value = false
  }
}

async function doRestore(row: BackupRow) {
  if (!window.confirm(`还原备份「${row.name}」？\n\n当前的数据会被备份内容覆盖（建议先做一次新备份）。`)) return
  busy.value = true
  try {
    const result = await restoreBackup(row.name)
    await reload()
    await reloadBackups()
    app.setStatus(`已还原 ${result.files} 个文件 → ${result.dir}`, 'ok')
  } catch (err) {
    app.fail(err, '还原失败')
  } finally {
    busy.value = false
  }
}

// ---- 清理 ----

async function doScanOrphans() {
  busy.value = true
  try {
    orphans.value = await scanOrphans()
    app.setStatus(`扫到 ${orphans.value.length} 个没人用的图片文件`)
  } catch (err) {
    app.fail(err, '扫描失败')
  } finally {
    busy.value = false
  }
}

async function doTrashOrphan(row: OrphanRow) {
  try {
    await trashOrphan(row.path)
    orphans.value = orphans.value.filter((item) => item.path !== row.path)
    app.setStatus(`已移入回收站：${row.rel}`, 'ok')
  } catch (err) {
    app.fail(err, '移入回收站失败')
  }
}

async function doTrashAll() {
  if (!window.confirm(`把 ${orphans.value.length} 个孤儿图片全部移入回收站？`)) return
  busy.value = true
  try {
    const [count, bytes] = await trashAllOrphans()
    orphans.value = []
    app.setStatus(`已移入回收站 ${count} 个文件（${(bytes / 1024 / 1024).toFixed(1)} MB）`, 'ok')
  } catch (err) {
    app.fail(err, '清理失败')
  } finally {
    busy.value = false
  }
}

async function doRestoreImage(row: TrashRow) {
  try {
    await restoreTrashedImage(row.file)
    await reloadTrash()
    app.setStatus(`已挂回：${row.code} · ${row.slot}`, 'ok')
  } catch (err) {
    app.fail(err, '挂回失败')
  }
}

async function doPurgeImage(row: TrashRow) {
  if (!window.confirm(`彻底删除「${row.original}」？不可恢复。`)) return
  try {
    await purgeTrashedImage(row.file)
    await reloadTrash()
    app.setStatus('已彻底删除', 'ok')
  } catch (err) {
    app.fail(err, '删除失败')
  }
}

// ---- 日志 / 注册 ----

async function copyLogs() {
  try {
    const text = await recentLogs(150)
    await navigator.clipboard.writeText(text || '（没有日志）')
    app.setStatus('已复制最近日志到剪贴板', 'ok')
  } catch (err) {
    app.fail(err, '复制日志失败')
  }
}

async function doSaveLicense() {
  try {
    license.value = await saveLicense(licenseInput.value)
    app.setStatus(license.value.hint, license.value.ok ? 'ok' : 'error')
  } catch (err) {
    app.setStatus(errorText(err), 'error')
  }
}

onMounted(async () => {
  await reload()
  await reloadBackups()
  await reloadTrash()
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>设置</strong>
      <span class="sep" />
      <button :class="{ primary: tab === 'ui' }" @click="tab = 'ui'">界面</button>
      <button :class="{ primary: tab === 'data' }" @click="tab = 'data'">备份与还原</button>
      <button :class="{ primary: tab === 'clean' }" @click="tab = 'clean'">清理</button>
      <button :class="{ primary: tab === 'about' }" @click="tab = 'about'">关于 / 日志</button>
      <span class="fill" />
      <button @click="doResetUi">恢复默认界面</button>
    </div>

    <div class="body scroll">
      <!-- 界面 -->
      <section v-if="tab === 'ui' && settings && ui" class="panel card">
        <h3>界面</h3>
        <div class="grid">
          <label class="field">
            <span>目录两栏比例：左栏 {{ Math.round((ui.catalogSplit ?? 0) * 100) }}%</span>
            <input
              type="range"
              :min="limits?.splitMin"
              :max="limits?.splitMax"
              step="0.01"
              :value="ui.catalogSplit"
              @change="updateUi({ catalogSplit: Number(($event.target as HTMLInputElement).value) })"
            />
          </label>
          <label class="field">
            <span>选型夹占左栏：{{ Math.round((ui.pickRatio ?? 0) * 100) }}%</span>
            <input
              type="range"
              :min="limits?.pickMin"
              :max="limits?.pickMax"
              step="0.01"
              :value="ui.pickRatio"
              @change="updateUi({ pickRatio: Number(($event.target as HTMLInputElement).value) })"
            />
          </label>
          <label class="field">
            <span>解析输入栏宽度：{{ Math.round(ui.parserInputWidth ?? 0) }} px</span>
            <input
              type="range"
              :min="limits?.inputMin"
              :max="limits?.inputMax"
              step="10"
              :value="ui.parserInputWidth"
              @change="updateUi({ parserInputWidth: Number(($event.target as HTMLInputElement).value) })"
            />
          </label>
          <div class="checks">
            <label class="check">
              <input
                type="checkbox"
                :checked="ui.themeDark"
                @change="updateUi({ themeDark: ($event.target as HTMLInputElement).checked })"
              />
              <span>深色主题</span>
            </label>
            <label class="check">
              <input type="checkbox" :checked="ui.windowTopmost" @change="toggleTopmost" />
              <span>窗口置顶</span>
            </label>
            <label class="check">
              <input
                type="checkbox"
                :checked="ui.inputPaneVisible"
                @change="updateUi({ inputPaneVisible: ($event.target as HTMLInputElement).checked })"
              />
              <span>显示解析输入栏</span>
            </label>
            <label class="check">
              <input
                type="checkbox"
                :checked="ui.clipboardWatch"
                @change="updateUi({ clipboardWatch: ($event.target as HTMLInputElement).checked })"
              />
              <span>监听剪贴板里的编号</span>
            </label>
          </div>
        </div>
        <p class="hint">
          这些值都存在 <code>config.json</code> 的 <code>ui</code> 段里（与旧版同一份数据），
          重启后原样回来。
        </p>
      </section>

      <!-- 备份 -->
      <section v-if="tab === 'data'" class="panel card">
        <h3>备份与还原</h3>
        <div class="row">
          <button class="primary" :disabled="busy" @click="doBackup">立即备份</button>
          <button @click="openDir('backups')">打开备份目录</button>
          <span class="fill" />
          <span class="hint">{{ backups.length }} 份备份</span>
        </div>
        <div class="table">
          <div v-for="row in backups" :key="row.name" class="tr">
            <span class="mono name">{{ row.name }}</span>
            <span class="hint">{{ row.summary }}</span>
            <span class="fill" />
            <button class="mini" :disabled="busy" @click="doRestore(row)">还原</button>
          </div>
          <div v-if="backups.length === 0" class="hint">还没有备份</div>
        </div>
        <p class="hint">
          备份是整库复制（<code>carre/backups/&lt;时间戳&gt;/</code>），还原会用备份内容覆盖当前数据目录。
        </p>
      </section>

      <!-- 清理 -->
      <section v-if="tab === 'clean'" class="panel card">
        <h3>孤儿图片（没有被任何页面引用的文件）</h3>
        <div class="row">
          <button :disabled="busy" @click="doScanOrphans">扫描</button>
          <button :disabled="busy || orphans.length === 0" @click="doTrashAll">全部移入回收站</button>
          <span class="fill" />
          <span class="hint">{{ orphans.length }} 个</span>
        </div>
        <div class="table">
          <div v-for="row in orphans" :key="row.path" class="tr">
            <span class="mono name">{{ row.rel }}</span>
            <span class="hint">{{ row.sizeText }}</span>
            <span class="fill" />
            <button class="mini" @click="doTrashOrphan(row)">移入回收站</button>
          </div>
          <div v-if="orphans.length === 0" class="hint">还没扫（或没有孤儿）</div>
        </div>
      </section>

      <section v-if="tab === 'clean'" class="panel card">
        <h3>图片回收站（摘图 / 换图留下的旧图）</h3>
        <div class="row">
          <button @click="reloadTrash">刷新</button>
          <span class="fill" />
          <span class="hint">{{ trash.length }} 条</span>
        </div>
        <div class="trash">
          <div v-for="row in trash" :key="row.file" class="trash-item">
            <img v-if="thumbs[row.file]" :src="thumbs[row.file]" alt="" />
            <div v-else class="thumb-empty hint">无预览</div>
            <div class="trash-info">
              <span class="mono">{{ row.code }} · {{ row.slot }}</span>
              <span class="hint">{{ row.original }}</span>
              <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
            </div>
            <div class="trash-actions">
              <button class="mini" :disabled="!row.canRestore" @click="doRestoreImage(row)">挂回</button>
              <button class="mini danger" @click="doPurgeImage(row)">彻底删</button>
            </div>
          </div>
          <div v-if="trash.length === 0" class="hint">回收站是空的</div>
        </div>
      </section>

      <!-- 关于 -->
      <section v-if="tab === 'about'" class="panel card">
        <h3>关于</h3>
        <div class="kv">
          <span class="k">版本</span><span class="v mono">{{ app.info?.version }}</span>
          <span class="k">项目根</span><span class="v mono selectable">{{ paths?.baseDir }}</span>
          <span class="k">配置</span><span class="v mono selectable">{{ paths?.configDir }}</span>
          <span class="k">数据</span><span class="v mono selectable">{{ paths?.dataDir }}</span>
          <span class="k">日志</span><span class="v mono selectable">{{ paths?.logsDir }}</span>
          <span class="k">备份</span><span class="v mono selectable">{{ paths?.backupsDir }}</span>
        </div>
        <div class="row">
          <button @click="openDir('config')">打开配置目录</button>
          <button @click="openDir('logs')">打开日志目录</button>
          <button @click="copyLogs">复制最近日志</button>
        </div>
        <h3>注册</h3>
        <div class="kv">
          <span class="k">机器码</span><span class="v mono selectable">{{ license?.machine }}</span>
          <span class="k">状态</span>
          <span class="v" :class="license?.ok ? 'ok' : 'warn'">{{ license?.hint }}</span>
        </div>
        <div class="row">
          <input v-model="licenseInput" placeholder="粘贴注册码" class="license-input mono" />
          <button @click="doSaveLicense">保存注册码</button>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.body {
  flex: 1;
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
}

.card {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.card h3 {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
  font-weight: 600;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 10px 20px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
}

.field input[type='range'] {
  width: 100%;
}

.checks {
  display: flex;
  flex-wrap: wrap;
  gap: 10px 18px;
  align-items: center;
}

.table {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  max-height: 320px;
  overflow: auto;
}

.tr {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px;
  font-size: 12px;
  border-bottom: 1px solid var(--border);
}

.tr:last-child {
  border-bottom: none;
}

.name {
  max-width: 55%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mini {
  font-size: 11px;
  padding: 1px 8px;
}

.mini.danger {
  color: var(--danger);
}

.trash {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 360px;
  overflow: auto;
}

.trash-item {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 6px;
}

.trash-item img {
  width: 56px;
  height: 56px;
  object-fit: contain;
  background: #fff;
  border: 1px solid var(--border);
}

.thumb-empty {
  width: 56px;
  height: 56px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px dashed var(--border);
  font-size: 10px;
}

.trash-info {
  display: flex;
  flex-direction: column;
  gap: 1px;
  font-size: 11px;
  flex: 1;
  min-width: 0;
}

.trash-actions {
  display: flex;
  gap: 6px;
}

.kv {
  display: grid;
  grid-template-columns: 70px 1fr;
  gap: 4px 10px;
  font-size: 12px;
}

.k {
  color: var(--muted);
}

.v.ok {
  color: var(--spec-ok);
}

.v.warn {
  color: var(--spec-attention);
}

.license-input {
  max-width: 320px;
}

.fill {
  flex: 1;
}
</style>

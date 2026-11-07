<script setup lang="ts">
/**
 * 设置面板（旧版 settings/ 那一套：界面、备份、清理、日志、注册）。
 *
 * 每个改动都落 core 的 `UiState` / `ConfigManager`，**重启保持**；
 * 备份/还原、孤儿清理、日志读取全部走 command（§4 数据目录兼容）。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { Delete, FolderOpened, Refresh } from '@element-plus/icons-vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'

import {
  licenseStatus,
  listBackups,
  makeBackup,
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
import { kbRead, kbSetPython, kbStatus, type KbStatus } from '../api/kb'
import { scriptDirGet, scriptDirSet } from '../api/uiExtra'
import { catiaMacroDirGet, catiaMacroDirSet } from '../api/catia'
import { resetUi, saveUi, settingsView, type SettingsView } from '../api/settings'
import { copyText } from '../api/clipboard'
import {
  imageTrash,
  purgeTrashedImage,
  restoreTrashedImage,
  thumbBytes,
  type TrashRow
} from '../api/image'
import { imageHistoryUsage } from '../api/imageHistory'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { makeBlobUrl, releaseBlobUrls } from '../ui/blobUrl'

const app = useAppStore()

const settings = ref<SettingsView | null>(null)
const backups = ref<BackupRow[]>([])
const orphans = ref<OrphanRow[]>([])
const trash = ref<TrashRow[]>([])
const thumbs = ref<Record<string, string>>({})
const paths = ref<PathsView | null>(null)
const license = ref<LicenseView | null>(null)
const licenseInput = ref('')
const historyUsage = ref('')
const busy = ref(false)
/** 知识工程：Python 解释器路径（脚本按约定放同目录）。 */
const kb = ref<KbStatus | null>(null)
const kbPython = ref('')
const kbBusy = ref(false)
const tab = ref<'ui' | 'data' | 'clean' | 'about'>('ui')

const limits = computed(() => settings.value?.limits)
const ui = computed(() => settings.value?.ui)

async function reload() {
  try {
    settings.value = await settingsView()
    paths.value = await pathsView()
    license.value = await licenseStatus()
    licenseInput.value = license.value.code
    historyUsage.value = await imageHistoryUsage().catch(() => '')
  } catch (err) {
    toastError(err, '读取设置失败')
  }
}

async function reloadBackups() {
  backups.value = await listBackups().catch(() => [])
}

async function reloadTrash() {
  trash.value = await imageTrash().catch(() => [])
  for (const item of trash.value) {
    if (thumbs.value[item.file] !== undefined) continue
    try {
      const bytes = await thumbBytes(item.path)
      thumbs.value[item.file] = makeBlobUrl(bytes)
    } catch {
      thumbs.value[item.file] = ''
    }
  }
}

// 回收站缩略图同样是 blob URL：这张表按文件缓存，卸载时整表回收
onBeforeUnmount(() => releaseBlobUrls(thumbs.value))

async function updateUi(patch: Record<string, unknown>) {
  try {
    const next = await saveUi(patch)
    if (settings.value) settings.value.ui = next
    app.applyTheme(next.themeDark)
    toastOk('设置已保存')
  } catch (err) {
    toastError(err, '保存设置失败')
  }
}

async function doResetUi() {
  const ok = await confirmAction('把界面设置恢复成默认？（输出字段与历史库不动）', {
    title: '恢复默认',
    confirmText: '恢复'
  })
  if (!ok) return
  try {
    await resetUi()
    await reload()
    toastOk('界面设置已恢复默认')
  } catch (err) {
    toastError(err, '恢复默认失败')
  }
}

async function doBackup() {
  busy.value = true
  try {
    const row = await makeBackup('手动')
    await reloadBackups()
    toastOk(`备份完成：${row.name}（${row.summary}）`)
  } catch (err) {
    toastError(err, '备份失败')
  } finally {
    busy.value = false
  }
}

async function doRestore(row: BackupRow) {
  const ok = await confirmAction(
    `还原备份「${row.name}」？\n\n当前的数据会被备份内容覆盖（建议先做一次新备份）。`,
    { title: '还原备份', danger: true, confirmText: '还原' }
  )
  if (!ok) return
  busy.value = true
  try {
    const result = await restoreBackup(row.name)
    await reload()
    await app.loadPageTools()
    toastOk(`已还原 ${result.files} 个文件 → ${result.dir}`)
  } catch (err) {
    toastError(err, '还原失败')
  } finally {
    busy.value = false
  }
}

async function doScanOrphans() {
  busy.value = true
  try {
    orphans.value = await scanOrphans()
    app.setStatus(`扫到 ${orphans.value.length} 个没人用的图片文件`)
  } catch (err) {
    toastError(err, '扫描失败')
  } finally {
    busy.value = false
  }
}

async function doTrashOrphan(row: OrphanRow) {
  try {
    await trashOrphan(row.path)
    orphans.value = orphans.value.filter((item) => item.path !== row.path)
    toastOk(`已移入回收站：${row.rel}`)
  } catch (err) {
    toastError(err, '移入回收站失败')
  }
}

async function doTrashAll() {
  const ok = await confirmAction(`把 ${orphans.value.length} 个孤儿图片全部移入回收站？`, {
    title: '清理孤儿图片',
    danger: true,
    confirmText: '全部移入'
  })
  if (!ok) return
  busy.value = true
  try {
    const [count, bytes] = await trashAllOrphans()
    orphans.value = []
    toastOk(`已移入回收站 ${count} 个文件（${(bytes / 1024 / 1024).toFixed(1)} MB）`)
  } catch (err) {
    toastError(err, '清理失败')
  } finally {
    busy.value = false
  }
}

async function doRestoreImage(row: TrashRow) {
  try {
    await restoreTrashedImage(row.file)
    await reloadTrash()
    toastOk(`已挂回：${row.code} · ${row.slot}`)
  } catch (err) {
    toastError(err, '挂回失败')
  }
}

async function doPurgeImage(row: TrashRow) {
  const ok = await confirmAction(`彻底删除「${row.original}」？不可恢复。`, {
    title: '彻底删除',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    await purgeTrashedImage(row.file)
    await reloadTrash()
    toastOk('已彻底删除')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

async function copyLogs() {
  try {
    const text = await recentLogs(150)
    await copyText(text || '（没有日志）')
    toastOk('已复制最近日志到剪贴板')
  } catch (err) {
    toastError(err, '复制日志失败')
  }
}

async function doSaveLicense() {
  try {
    license.value = await saveLicense(licenseInput.value)
    app.setStatus(license.value.hint, license.value.ok ? 'ok' : 'error')
  } catch (err) {
    app.setStatus(String(err), 'error')
  }
}

/** 读一次知识工程设置状态（解释器路径 + 脚本是否就位）。 */
async function loadKb() {
  try {
    kb.value = await kbStatus()
    kbPython.value = kb.value.pythonPath
  } catch (err) {
    toastError(err, '读知识工程设置失败')
  }
}

/** 选 python.exe。 */
async function pickPython() {
  try {
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: 'Python 解释器', extensions: ['exe'] }]
    })
    if (!picked || Array.isArray(picked)) return
    kbPython.value = picked
    await saveKbPython()
  } catch (err) {
    toastError(err, '选文件失败')
  }
}

/** 保存解释器路径（后端先校验文件存在，写错会当场报出来）。 */
async function saveKbPython() {
  kbBusy.value = true
  try {
    await kbSetPython(kbPython.value.trim())
    await loadKb()
    toastOk('已保存解释器路径')
  } catch (err) {
    toastError(err, '保存失败')
  } finally {
    kbBusy.value = false
  }
}

// ---- 脚本目录（所有 Python 脚本都从这里找） ----
const scriptDir = ref('')
/** 搜索按正则解析（存 ui_extra 的 searchRegex）。 */



async function loadScriptDir() {
  try {
    scriptDir.value = await scriptDirGet()
  } catch (err) {
    toastError(err, '读脚本目录失败')
  }
}

async function pickScriptDir() {
  try {
    const picked = await openDialog({ directory: true, multiple: false })
    if (!picked || Array.isArray(picked)) return
    scriptDir.value = picked
    await saveScriptDir()
  } catch (err) {
    toastError(err, '选目录失败')
  }
}

async function saveScriptDir() {
  kbBusy.value = true
  try {
    await scriptDirSet(scriptDir.value.trim())
    await loadScriptDir()
    await loadKb()
    toastOk('已保存脚本目录')
  } catch (err) {
    toastError(err, '保存脚本目录失败')
  } finally {
    kbBusy.value = false
  }
}

// ---- 宏目录（「CATIA宏」块用的 .catvbs；没单独配就跟脚本文件夹走） ----
const macroDir = ref('')

async function loadMacroDir() {
  try {
    macroDir.value = await catiaMacroDirGet()
  } catch (err) {
    toastError(err, '读宏目录失败')
  }
}

async function pickMacroDir() {
  try {
    const picked = await openDialog({ directory: true, multiple: false })
    if (!picked || Array.isArray(picked)) return
    macroDir.value = picked
    await saveMacroDir()
  } catch (err) {
    toastError(err, '选目录失败')
  }
}

async function saveMacroDir() {
  kbBusy.value = true
  try {
    await catiaMacroDirSet(macroDir.value.trim())
    await loadMacroDir()
    toastOk('已保存宏目录')
  } catch (err) {
    toastError(err, '保存宏目录失败')
  } finally {
    kbBusy.value = false
  }
}

/** 试读一次：能连上 CATIA 就把读到的零件和参数个数报出来。 */
async function testKbRead() {
  kbBusy.value = true
  try {
    const snapshot = await kbRead()
    const detail = snapshot.parts
      .map((part) => `${part.fileName}（${part.parameterCount} 个参数）`)
      .join('、')
    toastOk(`读到 ${snapshot.parts.length} 个 CATPart：${detail}`)
  } catch (err) {
    toastError(err, '试读失败')
  } finally {
    kbBusy.value = false
  }
}

onMounted(async () => {
  await reload()
  await reloadBackups()
  await reloadTrash()
  await loadKb()
  await loadScriptDir()
  await loadMacroDir()
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>设置</strong>
      <span class="sep" />
      <el-radio-group v-model="tab" size="small">
        <el-radio-button value="ui">界面</el-radio-button>
        <el-radio-button value="data">备份与还原</el-radio-button>
        <el-radio-button value="clean">清理</el-radio-button>
        <el-radio-button value="about">关于 / 日志</el-radio-button>
      </el-radio-group>
      <span class="fill" />
      <el-button @click="doResetUi">恢复默认界面</el-button>
    </div>

    <div class="body scroll">
      <!-- 界面 -->
      <el-card v-if="tab === 'ui' && settings && ui" shadow="never">
        <template #header><span class="card-title">界面</span></template>
        <div class="grid">
          <label class="field">
            <span>目录两栏比例：左栏 {{ Math.round((ui.catalogSplit ?? 0) * 100) }}%</span>
            <el-slider
              :model-value="ui.catalogSplit"
              :min="limits?.splitMin ?? 0.15"
              :max="limits?.splitMax ?? 0.85"
              :step="0.01"
              @change="updateUi({ catalogSplit: Number($event) })"
            />
          </label>
          <label class="field">
            <span>选型夹占左栏：{{ Math.round((ui.pickRatio ?? 0) * 100) }}%</span>
            <el-slider
              :model-value="ui.pickRatio"
              :min="limits?.pickMin ?? 0.1"
              :max="limits?.pickMax ?? 0.6"
              :step="0.01"
              @change="updateUi({ pickRatio: Number($event) })"
            />
          </label>
          <label class="field">
            <span>解析输入栏宽度：{{ Math.round(ui.parserInputWidth ?? 0) }} px</span>
            <el-slider
              :model-value="ui.parserInputWidth"
              :min="limits?.inputMin ?? 240"
              :max="limits?.inputMax ?? 900"
              :step="10"
              @change="updateUi({ parserInputWidth: Number($event) })"
            />
          </label>
          <div class="switches">
            <el-switch
              :model-value="ui.themeDark"
              active-text="深色主题"
              @change="updateUi({ themeDark: Boolean($event) })"
            />
            <el-switch
              :model-value="ui.windowTopmost"
              active-text="窗口置顶"
              @change="app.toggleTopmost()"
            />

            <el-switch
              :model-value="ui.clipboardWatch"
              active-text="监听剪贴板里的编号"
              @change="updateUi({ clipboardWatch: Boolean($event) })"
            />
          </div>
        </div>
        <div class="hint note">
          这些值都存在 <code>config.json</code> 的 <code>ui</code> 段里（与旧版同一份数据），
          重启后原样回来。
        </div>
      </el-card>

      <!-- 知识工程：Python 解释器路径（脚本 read_current_admin.py 放同目录） -->
      <el-card v-if="tab === 'ui'" shadow="never">
        <template #header><span class="card-title">知识工程（读 CATIA 参数）</span></template>
        <div class="grid">
          <label class="field">
            <span>Python 解释器（脚本 <code>read_current_admin.py</code> 要和它同目录）</span>
            <div class="row">
              <el-input v-model="kbPython" placeholder="D:\CarRe\python-3.10.2\python.exe" />
              <el-button :loading="kbBusy" @click="pickPython">浏览…</el-button>
              <el-button type="primary" :loading="kbBusy" @click="saveKbPython">保存</el-button>
              <el-button :loading="kbBusy" @click="testKbRead">试读一次</el-button>
            </div>
          </label>
          <label class="field">
            <span>脚本文件夹（所有 Python 脚本都从这里找，含知识工程脚本与「脚本块」）</span>
            <div class="row">
              <el-input v-model="scriptDir" placeholder="D:\CarRe\python-3.10.2" />
              <el-button :loading="kbBusy" @click="pickScriptDir">选目录…</el-button>
              <el-button type="primary" :loading="kbBusy" @click="saveScriptDir">保存</el-button>
            </div>
          </label>
          <div class="hint note">
            <template v-if="kb">
              解释器：{{ kb.pythonExists ? '已就位' : '找不到' }} ·
              脚本：{{ kb.scriptExists ? '已就位' : '找不到' }}
              <br />
              <span class="mono">{{ kb.scriptPath }}</span>
            </template>
            配置存在 <code>carre/data/kb_python.json</code>。读取时连的是「当前已打开」的
            CATIA（不新建实例），所以要先把零件打开；CATIA 与程序权限要一致（都用普通权限）。
          </div>
        </div>
      </el-card>

      <!-- CATIA 宏：数据页「CATIA宏」块用的 .catvbs / .CATScript 放这里 -->
      <el-card v-if="tab === 'ui'" shadow="never">
        <template #header><span class="card-title">CATIA 宏（定位并居中）</span></template>
        <div class="grid">
          <label class="field">
            <span>宏文件夹（「CATIA宏」块从这个目录找 <code>.catvbs</code> / <code>.CATScript</code>）</span>
            <div class="row">
              <el-input v-model="macroDir" placeholder="默认与脚本文件夹相同" />
              <el-button :loading="kbBusy" @click="pickMacroDir">选目录…</el-button>
              <el-button type="primary" :loading="kbBusy" @click="saveMacroDir">保存</el-button>
            </div>
          </label>
          <div class="hint note">
            宏由 CATIA 自己执行（<code>SystemService.ExecuteScript</code>），程序只发一次 COM
            调用：搜索、居中都在 CATIA 进程内完成，不会新开 CATIA。
            <br />
            只认 <code>.catvbs</code>（VBScript）和 <code>.CATScript</code> 两种后缀 ——
            普通的 <code>.vbs</code> 不是 CATIA 宏，改名成 <code>.catvbs</code> 就能用。
            <br />
            入口函数：<code>CATMain(target)</code>；自己写的宏如果不要参数，
            写成 <code>Sub CATMain()</code> 即可（块里把「目标值取哪个块」留空就不传参）。
            <br />
            <strong>宏文件放在这个目录里</strong>：程序不再内置宏，这里有什么，模板里的
            下拉框就列什么。改宏、加宏都不用重新编译程序，点一下 ↻ 就能刷出新列表。
          </div>
        </div>
      </el-card>

      <!-- 备份 -->
      <el-card v-if="tab === 'data'" shadow="never">
        <template #header>
          <div class="card-head">
            <span class="card-title">备份与还原</span>
            <span class="fill" />
            <el-button size="small" :icon="FolderOpened" @click="openDir('backups')">
              打开备份目录
            </el-button>
          </div>
        </template>
        <div class="bar">
          <el-button type="primary" :loading="busy" @click="doBackup">立即备份</el-button>
          <span class="hint">共 {{ backups.length }} 份备份</span>
        </div>
        <el-table :data="backups" size="small" height="320" empty-text="还没有备份">
          <el-table-column prop="name" label="备份" min-width="200" />
          <el-table-column prop="summary" label="大小" width="160" />
          <el-table-column width="90" align="right">
            <template #default="{ row }">
              <el-button size="small" :disabled="busy" @click="doRestore(row)">还原</el-button>
            </template>
          </el-table-column>
        </el-table>
        <div class="hint note">
          备份是整库复制（<code>carre/backups/&lt;时间戳&gt;/</code>），还原会用备份内容覆盖当前数据目录。
        </div>
      </el-card>

      <!-- 清理 -->
      <el-card v-if="tab === 'clean'" shadow="never">
        <template #header>
          <div class="card-head">
            <span class="card-title">孤儿图片（没有被任何页面引用的文件）</span>
            <span class="fill" />
            <el-button size="small" :icon="Refresh" :loading="busy" @click="doScanOrphans">
              扫描
            </el-button>
            <el-button
              size="small"
              type="danger"
              plain
              :disabled="busy || orphans.length === 0"
              @click="doTrashAll"
            >
              全部移入回收站
            </el-button>
          </div>
        </template>
        <el-table :data="orphans" size="small" height="260" empty-text="还没扫（或没有孤儿）">
          <el-table-column prop="rel" label="文件" min-width="320" />
          <el-table-column prop="sizeText" label="大小" width="100" />
          <el-table-column width="120" align="right">
            <template #default="{ row }">
              <el-button size="small" @click="doTrashOrphan(row)">移入回收站</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-card>

      <el-card v-if="tab === 'clean'" shadow="never">
        <template #header>
          <div class="card-head">
            <span class="card-title">图片回收站（摘图 / 换图留下的旧图）</span>
            <span class="fill" />
            <span class="hint">图片编辑历史占用：{{ historyUsage }}</span>
            <el-button size="small" :icon="Refresh" @click="reloadTrash">刷新</el-button>
          </div>
        </template>
        <div class="trash scroll">
          <div v-for="row in trash" :key="row.file" class="trash-item">
            <el-image
              v-if="thumbs[row.file]"
              :src="thumbs[row.file]"
              fit="contain"
              class="trash-img"
              :preview-src-list="[thumbs[row.file]]"
              preview-teleported
            />
            <div v-else class="thumb-empty hint">无预览</div>
            <div class="trash-info">
              <span class="mono">{{ row.code }} · {{ row.slot }}</span>
              <span class="hint">{{ row.original }}</span>
              <span class="hint">{{ row.sizeText }} · {{ row.time }}</span>
            </div>
            <div class="trash-actions">
              <el-button size="small" :disabled="!row.canRestore" @click="doRestoreImage(row)">
                挂回
              </el-button>
              <el-button size="small" type="danger" plain :icon="Delete" @click="doPurgeImage(row)">
                彻底删
              </el-button>
            </div>
          </div>
          <el-empty v-if="trash.length === 0" description="回收站是空的" :image-size="60" />
        </div>
      </el-card>

      <!-- 关于 -->
      <el-card v-if="tab === 'about'" shadow="never">
        <template #header><span class="card-title">关于</span></template>
        <el-descriptions :column="1" border size="small">
          <el-descriptions-item label="版本">{{ app.info?.version }}</el-descriptions-item>
          <el-descriptions-item label="项目根">
            <span class="mono selectable">{{ paths?.baseDir }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="配置">
            <span class="mono selectable">{{ paths?.configDir }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="数据">
            <span class="mono selectable">{{ paths?.dataDir }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="日志">
            <span class="mono selectable">{{ paths?.logsDir }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="备份">
            <span class="mono selectable">{{ paths?.backupsDir }}</span>
          </el-descriptions-item>
        </el-descriptions>
        <div class="bar">
          <el-button :icon="FolderOpened" @click="openDir('data')">打开数据目录</el-button>
          <el-button :icon="FolderOpened" @click="openDir('config')">打开配置目录</el-button>
          <el-button :icon="FolderOpened" @click="openDir('logs')">打开日志目录</el-button>
          <el-button @click="copyLogs">复制最近日志</el-button>
          <el-button :icon="Refresh" @click="app.boot()">重新连接后端</el-button>
        </div>
      </el-card>

      <el-card v-if="tab === 'about'" shadow="never">
        <template #header><span class="card-title">注册</span></template>
        <el-descriptions :column="1" border size="small">
          <el-descriptions-item label="机器码">
            <span class="mono selectable">{{ license?.machine }}</span>
          </el-descriptions-item>
          <el-descriptions-item label="状态">
            <el-tag size="small" :type="license?.ok ? 'success' : 'warning'" effect="plain">
              {{ license?.hint }}
            </el-tag>
          </el-descriptions-item>
        </el-descriptions>
        <div class="bar">
          <el-input v-model="licenseInput" placeholder="粘贴注册码" class="mono license-input" />
          <el-button @click="doSaveLicense">保存注册码</el-button>
        </div>
      </el-card>
    </div>
  </div>
</template>

<style scoped>
.body {
  flex: 1;
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
}

.card-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
}

.card-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 10px 20px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 12px;
}

.switches {
  display: flex;
  flex-wrap: wrap;
  gap: 10px 18px;
  align-items: center;
}

.bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 6px 0;
}

.note {
  margin-top: 8px;
  line-height: 1.7;
}

code {
  font-family: var(--font-mono);
  font-size: 11.5px;
}

.trash {
  max-height: 340px;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.trash-item {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 6px;
}

.trash-img {
  width: 56px;
  height: 56px;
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

.license-input {
  max-width: 320px;
}

.fill {
  flex: 1;
}
</style>

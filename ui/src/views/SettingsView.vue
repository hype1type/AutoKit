<script setup lang="ts">
/**
 * 设置面板（旧版 settings/ 那一套：界面、备份、清理、日志、注册）。
 *
 * 每个改动都落 core 的 `UiState` / `ConfigManager`，**重启保持**；
 * 备份/还原、孤儿清理、日志读取全部走 command（§4 数据目录兼容）。
 *
 * 版面：左侧设置分类 + 右侧分区卡片（`SettingGroup` / `SettingRow`）。
 * 页面头部带当前页说明与搜索框，可按关键词筛当前页设置项。
 */
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { FolderOpened, Refresh } from '@element-plus/icons-vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'

import {
  licenseStatus,
  openDir,
  pathsView,
  recentLogs,
  saveLicense,
  type LicenseView,
  type PathsView
} from '../api/maintenance'
import { kbRead, kbSetPython, kbStatus, pythonEnvScan, type KbStatus } from '../api/kb'
import { copyDiagnosis } from '../ui/errors'
import { scriptDirGet, scriptDirSet } from '../api/uiExtra'
import { catiaMacroDirGet, catiaMacroDirSet } from '../api/catia'
import { resetUi, saveUi, settingsView, type SettingsView, type UiPatch } from '../api/settings'
import { copyText } from '../api/clipboard'
import {
  androidAllFilesGranted,
  androidPickDataRoot,
  androidRequestAllFiles,
  dataRootSet,
  dataRootView,
  type DataRootView,
  type PlatformCapabilities
} from '../api/system'
import { capabilitiesOf } from '../ui/platform'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { visibleTabs, type SettingsTab } from '../ui/settingsForm'
import { RELEASES, normalizeVersion } from '../ui/releaseNotes'
import BackupPane from '../components/settings/BackupPane.vue'
import CleanPane from '../components/settings/CleanPane.vue'
import ConnectorCodePane from '../components/settings/ConnectorCodePane.vue'
import ClearDataGroup from '../components/settings/ClearDataGroup.vue'
import HarnessCodePane from '../components/settings/HarnessCodePane.vue'
import HarnessColorPane from '../components/settings/HarnessColorPane.vue'
import LookPane from '../components/settings/LookPane.vue'
import PathsPane from '../components/settings/PathsPane.vue'
import SettingGroup from '../components/settings/SettingGroup.vue'
import SettingRow from '../components/settings/SettingRow.vue'
import McpPane from '../components/settings/McpPane.vue'
import SyncPane from '../components/settings/SyncPane.vue'
import TerminalPane from '../components/settings/TerminalPane.vue'
import UpdatesPane from '../components/settings/UpdatesPane.vue'

const app = useAppStore()

const settings = ref<SettingsView | null>(null)
const paths = ref<PathsView | null>(null)
const license = ref<LicenseView | null>(null)
const licenseInput = ref('')
/** 知识工程：Python 解释器路径（脚本按约定放同目录）。 */
const kb = ref<KbStatus | null>(null)
const kbPython = ref('')
const kbBusy = ref(false)
const kbScanning = ref(false)
const tab = ref<SettingsTab>('look')
const searchQuery = ref('')
const noMatch = ref(false)
const paneScroll = ref<HTMLElement | null>(null)
/** 脚本目录（所有 Python 脚本都从这里找；传给外部程序面板）。 */
const scriptDir = ref('')
/** 宏目录（「CATIA宏」块用的 .catvbs；没单独配就跟脚本文件夹走）。 */
const macroDir = ref('')
/** 数据根目录（Android 通过全文件权限选真实目录；Windows 也可自定义）。 */
const dataRoot = ref<DataRootView | null>(null)
const dataRootBusy = ref(false)
const isAndroid = computed(
  () => dataRoot.value?.platform === 'android' || app.info?.platform === 'android'
)

const caps = computed(() =>
  capabilitiesOf({ capabilities: (app as unknown as { capabilities?: PlatformCapabilities }).capabilities })
)
const availableTabs = computed(() => visibleTabs(caps.value))
const limits = computed(() => settings.value?.limits)
const ui = computed(() => settings.value?.ui)

const heading = computed(() => ({
  title: availableTabs.value.find((item) => item.value === tab.value)?.label ?? '设置',
  desc: availableTabs.value.find((item) => item.value === tab.value)?.pageDesc ?? ''
}))
const updatesCount = RELEASES.length
const updatesVersionLabel = computed(() => {
  const version = normalizeVersion(app.info?.version)
  return version ? `当前版本 v${version}` : '当前版本 —'
})

function setTab(next: SettingsTab) {
  if (tab.value === next) return
  tab.value = next
  searchQuery.value = ''
  if (paneScroll.value) paneScroll.value.scrollTop = 0
}

/** 按关键词筛当前页的设置行；只动 DOM 显隐，不改任何业务状态。 */
function applyFilter() {
  const host = paneScroll.value
  if (!host) return
  const q = searchQuery.value.trim().toLowerCase()
  const cards = Array.from(host.querySelectorAll<HTMLElement>('.s-card'))
  let anyVisible = false
  for (const card of cards) {
    const rows = Array.from(card.querySelectorAll<HTMLElement>('.s-row, .path-line'))
    if (rows.length === 0) {
      card.style.display = ''
      anyVisible = true
      continue
    }
    let visibleRows = 0
    for (const row of rows) {
      const hit = !q || row.textContent.toLowerCase().includes(q)
      row.style.display = hit ? '' : 'none'
      if (hit) visibleRows++
    }
    card.style.display = !q || visibleRows > 0 ? '' : 'none'
    if (card.style.display !== 'none') anyVisible = true
  }
  noMatch.value = Boolean(q) && !anyVisible
}

watch([tab, searchQuery], () => {
  void nextTick(applyFilter)
})

async function reload() {
  try {
    settings.value = await settingsView()
    paths.value = await pathsView()
    license.value = await licenseStatus()
    licenseInput.value = license.value.code
    app.applyLicense(license.value)
    dataRoot.value = await dataRootView().catch(() => null)
  } catch (err) {
    toastError(err, '读取设置失败')
  }
}

async function updateUi(patch: UiPatch) {
  try {
    const next = await saveUi(patch)
    if (settings.value) settings.value.ui = next
    app.applyTheme(next.themeDark)
    app.applyColorScheme(next.colorScheme)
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
    const next = await resetUi()
    await reload()
    app.applyTheme(next.themeDark)
    app.applyColorScheme(next.colorScheme)
    await app.resetFontSizes()
    toastOk('界面设置已恢复默认')
  } catch (err) {
    toastError(err, '恢复默认失败')
  }
}

async function copyPath(value: string | undefined) {
  if (!value) return
  try {
    await copyText(value)
    toastOk('已复制路径')
  } catch (err) {
    toastError(err, '复制失败')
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

/** 复制诊断信息：版本 / 数据目录 / 最近错误 / 最近日志，一次给全。 */
async function copyDiag() {
  if (await copyDiagnosis()) toastOk('诊断信息已复制，可直接发给维护者')
  else toastError('剪贴板不可用', '复制诊断信息失败')
}

async function doSaveLicense() {
  try {
    license.value = await saveLicense(licenseInput.value)
    licenseInput.value = license.value.code
    app.applyLicense(license.value)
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

/** 自动检索：扫描程序目录 / 当前目录，找到的 Python 与脚本文件夹直接填好并保存。 */
async function scanPythonEnv() {
  if (kbScanning.value) return
  kbScanning.value = true
  try {
    const found = await pythonEnvScan()
    const saved: string[] = []
    if (found.pythonPath) {
      kbPython.value = found.pythonPath
      await kbSetPython(found.pythonPath)
      saved.push('Python 解释器')
    }
    if (found.scriptDir) {
      scriptDir.value = found.scriptDir
      await scriptDirSet(found.scriptDir)
      saved.push(`脚本文件夹（${found.scriptCount} 个 .py）`)
    }
    const where = found.searched.join('、') || '当前目录'
    if (!saved.length) {
      toastError(`没在 ${where} 下找到 python.exe 或包含 .py 的脚本文件夹`, '自动检索')
      return
    }
    await loadKb()
    await loadScriptDir()
    toastOk(`已自动配置 ${saved.join('、')}（扫描：${where}）`)
  } catch (err) {
    toastError(err, '自动检索失败')
  } finally {
    kbScanning.value = false
  }
}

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

async function pickDataRoot() {
  try {
    let picked: string | null = null
    if (isAndroid.value) {
      if (!(await androidAllFilesGranted())) {
        await androidRequestAllFiles()
        toastOk('请打开“允许访问所有文件”，返回后再点一次“更改数据根目录”')
        return
      }
      picked = await androidPickDataRoot()
    } else {
      const res = await openDialog({ directory: true, multiple: false })
      picked = !res || Array.isArray(res) ? null : res
    }
    if (!picked) return
    dataRootBusy.value = true
    try {
      dataRoot.value = await dataRootSet(picked)
      toastOk(dataRoot.value.restartRequired ? '数据根目录已保存，重启后生效' : '数据根目录已保存')
    } finally {
      dataRootBusy.value = false
    }
  } catch (err) {
    toastError(err, '保存数据根目录失败')
  }
}

onMounted(async () => {
  await reload()
  // Android 没有 Python/CATIA，跳过这些桌面命令，避免一进设置就弹错。
  if (caps.value.pythonKb) {
    await loadKb()
    await loadScriptDir()
  }
  if (caps.value.catia) await loadMacroDir()
})
</script>

<template>
  <div class="settings">
    <!-- 设置分类 -->
    <nav class="settings-nav">
      <div class="nav-head">
        <b>设置</b>
        <span>界面与工具偏好</span>
      </div>
      <button
        v-for="item in availableTabs"
        :key="item.value"
        class="nav-item"
        :class="{ active: tab === item.value }"
        type="button"
        :data-tab="item.value"
        @click="setTab(item.value)"
      >
        <span class="nav-ico">
          <svg v-if="item.value === 'look'" viewBox="0 0 16 16">
            <circle cx="8" cy="8" r="3" fill="none" stroke="currentColor" stroke-width="1.4" />
            <path
              d="M8 1.8v1.5M8 12.7v1.5M1.8 8h1.5M12.7 8h1.5M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1"
              stroke="currentColor"
              stroke-width="1.3"
              stroke-linecap="round"
            />
          </svg>
          <svg v-else-if="item.value === 'terminal'" viewBox="0 0 16 16">
            <rect x="2.4" y="3" width="11.2" height="4.2" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.35" />
            <rect x="2.4" y="8.8" width="11.2" height="4.2" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.35" />
            <path d="M5.2 5.1h.2M7.4 5.1h3.4M5.2 10.9h.2M7.4 10.9h3.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
          <svg v-else-if="item.value === 'harness-code'" viewBox="0 0 16 16">
            <path d="M2.5 4.2c0-.7.6-1.2 1.3-1.2h3l1.1 1.3h4.3c.7 0 1.3.5 1.3 1.2v6.3c0 .7-.6 1.2-1.3 1.2H3.8c-.7 0-1.3-.5-1.3-1.2V4.2Z" fill="none" stroke="currentColor" stroke-width="1.35" />
            <path d="M5 8h6M5 10.2h4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
          </svg>
          <svg v-else-if="item.value === 'connector-code'" viewBox="0 0 16 16">
            <rect x="2.2" y="4.2" width="11.6" height="7.6" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.35" />
            <path d="M5.2 4.2V2.8M8 4.2V2.8M10.8 4.2V2.8M5.2 11.8v1.4M8 11.8v1.4M10.8 11.8v1.4" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" />
            <path d="M5 7.2h2M9 7.2h2M5 9.2h6" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" />
          </svg>
          <svg v-else-if="item.value === 'paths'" viewBox="0 0 16 16">
            <rect x="2" y="3" width="12" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" />
            <path d="m5 7 2 2-2 2M8.5 11H11" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <svg v-else-if="item.value === 'data'" viewBox="0 0 16 16">
            <path d="M3 5.2c0-1 2.2-1.8 5-1.8s5 .8 5 1.8-2.2 1.8-5 1.8-5-.8-5-1.8Z" fill="none" stroke="currentColor" stroke-width="1.35" />
            <path d="M3 5.2v5.4c0 1 2.2 1.8 5 1.8s5-.8 5-1.8V5.2M3 8c0 1 2.2 1.8 5 1.8s5-.8 5-1.8" fill="none" stroke="currentColor" stroke-width="1.35" />
          </svg>
          <svg v-else-if="item.value === 'sync'" viewBox="0 0 16 16">
            <circle cx="8" cy="3.2" r="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
            <circle cx="3.4" cy="11.8" r="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
            <circle cx="12.6" cy="11.8" r="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
            <path d="M7.2 4.6 4.3 10.4M8.8 4.6l2.9 5.8M5 11.8h6" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" />
          </svg>
          <svg v-else-if="item.value === 'mcp'" viewBox="0 0 16 16"><path d="M6 3.2v2.2M10 3.2v2.2M4.2 5.4h7.6v3.2a3.8 3.8 0 0 1-3.8 3.8A3.8 4 0 0 1 4.2 8.6V5.4Z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round" /><path d="M8 12.4v1.4M6.4 9.2h.1M9.5 9.2h.1" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
          <svg v-else-if="item.value === 'clean'" viewBox="0 0 16 16">
            <path d="M2.8 4.6h10.4M6 4.6V3.2h4v1.4M4.3 4.6l.5 8.2h6.4l.5-8.2M6.7 7v3.4M9.3 7v3.4" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <svg v-else-if="item.value === 'updates'" viewBox="0 0 16 16">
            <path d="M3.2 2.8h7.2l2.4 2.4v8H3.2z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round" />
            <path d="M10.2 2.8v2.6h2.4M5.5 8h5M5.5 10.4h4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <svg v-else viewBox="0 0 16 16">
            <circle cx="8" cy="8" r="5.8" fill="none" stroke="currentColor" stroke-width="1.4" />
            <path d="M8 7.2v3.6M8 4.9v.2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
          </svg>
        </span>
        <span class="nav-text">
          <span class="nav-label">{{ item.label }}</span>
          <span class="nav-desc">{{ item.navDesc }}</span>
        </span>
      </button>
    </nav>

    <!-- 设置内容 -->
    <div class="settings-main">
      <div class="settings-top" :class="{ 'look-only': tab === 'look', 'updates-only': tab === 'updates' }">
        <div class="page-heading">
          <h2>{{ heading.title }}</h2>
          <p>{{ heading.desc }}</p>
        </div>
        <div class="top-actions">
          <template v-if="tab === 'updates'">
            <span class="soft-pill">共 <b>{{ updatesCount }}</b> 个版本</span>
            <span class="ver-pill"><span class="dot" />{{ updatesVersionLabel }}</span>
          </template>
          <template v-else>
            <label class="search-box">
              <svg viewBox="0 0 16 16">
                <circle cx="7" cy="7" r="4.3" fill="none" stroke="currentColor" stroke-width="1.4" />
                <path d="m10.2 10.2 3 3" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
              </svg>
              <input v-model="searchQuery" type="text" placeholder="搜索当前页设置项" autocomplete="off" aria-label="搜索当前页设置项" />
            </label>
            <button v-if="tab === 'look'" class="btn-ghost" type="button" @click="doResetUi">恢复默认界面</button>
          </template>
        </div>
      </div>

      <div
        ref="paneScroll"
        class="pane-scroll scroll"
        :class="{ 'updates-scroll': tab === 'updates' }"
      >
        <div class="pane">
          <LookPane
            v-if="tab === 'look'"
            :ui="ui"
            :limits="limits"
            :dark="app.dark"
            :topmost="app.topmost"
            :follow-cursor="app.followCursor"
            :desktop-window="caps.desktopWindow"
            @patch="updateUi"
            @toggle-topmost="app.toggleTopmost()"
            @toggle-follow-cursor="app.toggleFollowCursor()"
          />

          <!-- 端子代号：哪一册在用、条目编辑、导入导出（自己读盘，不占视图状态） -->
          <TerminalPane v-else-if="tab === 'terminal'" />

          <!-- 线束代号：按公司分册，新建线束下拉与接插件编号都读当前册 -->
          <HarnessCodePane v-else-if="tab === 'harness-code'" />

          <!-- 接插件代号：按线束前缀分组的完整代号表，接插件属性弹窗读当前册 -->
          <ConnectorCodePane v-else-if="tab === 'connector-code'" />

          <!-- 线束颜色：导线色、线束图纸 / 图框 / 回路图配色 -->
          <HarnessColorPane v-else-if="tab === 'harness-colors'" />

          <PathsPane
            v-else-if="tab === 'paths'"
            v-model:kb-python="kbPython"
            v-model:script-dir="scriptDir"
            v-model:macro-dir="macroDir"
            :kb="kb"
            :kb-busy="kbBusy"
            :kb-scanning="kbScanning"
            @scan-env="scanPythonEnv"
            @pick-python="pickPython"
            @save-kb-python="saveKbPython"
            @test-kb-read="testKbRead"
            @pick-script-dir="pickScriptDir"
            @save-script-dir="saveScriptDir"
            @pick-macro-dir="pickMacroDir"
            @save-macro-dir="saveMacroDir"
          />

          <!-- ------------------------------ 备份与还原 ------------------------------ -->
          <BackupPane
            v-else-if="tab === 'data'"
            :folder-reveal="caps.folderReveal"
            @restored="reload"
          />

          <!-- 双端同步：本机共享、扫描 / 手动连接、增量 / 覆盖同步与同步前备份恢复 -->
          <SyncPane v-else-if="tab === 'sync'" />
          <McpPane v-else-if="tab === 'mcp'" />
          <!-- 清理：孤儿扫描 + 图片回收站，两块自己读盘、自己回收缩略图 -->
          <CleanPane v-else-if="tab === 'clean'" />

          <!-- 更新说明：内置全部版本记录，自带筛选与搜索，不与顶部通用搜索混用 -->
          <UpdatesPane v-else-if="tab === 'updates'" :current-version="app.info?.version" />

          <!-- ------------------------------ 关于 ------------------------------ -->
          <template v-else-if="tab === 'about'">
            <SettingGroup
              v-if="dataRoot?.customizable"
              title="数据根目录"
              desc="自定义数据存放位置（配置、数据、日志、备份都在根目录下）；修改后需要重启应用才生效。"
            >
              <template #icon>
                <svg viewBox="0 0 16 16">
                  <rect x="2" y="3" width="12" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" />
                  <path d="m5 7 2 2-2 2M8.5 11H11" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </template>
              <div class="path-line">
                <span class="path-label">当前根目录</span>
                <span class="mono selectable path-value">{{ dataRoot.currentRoot }}</span>
              </div>
              <div v-if="dataRoot.configuredRoot" class="path-line">
                <span class="path-label">下次启动</span>
                <span class="mono selectable path-value">{{ dataRoot.configuredRoot }}</span>
                <el-tag v-if="dataRoot.restartRequired" size="small" type="warning" effect="plain">重启后生效</el-tag>
              </div>
              <template #foot>
                <div class="foot-actions">
                  <el-button size="small" type="primary" :loading="dataRootBusy" @click="pickDataRoot">
                    更改数据根目录
                  </el-button>
                  <span v-if="isAndroid" class="hint">需在系统设置中允许“所有文件访问权限”后才能选目录</span>
                  <span class="hint">配置文件：{{ dataRoot.bootstrapFile }}</span>
                </div>
              </template>
            </SettingGroup>

            <SettingGroup title="版本与目录" :desc="`当前版本 ${app.info?.version ?? '—'}`">
              <template #icon>
                <svg viewBox="0 0 16 16">
                  <circle cx="8" cy="8" r="5.8" fill="none" stroke="currentColor" stroke-width="1.4" />
                  <path d="M8 7.2v3.6M8 4.9v.2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
                </svg>
              </template>
              <div
                v-for="row in [
                  { label: '项目根', value: paths?.baseDir },
                  { label: '配置', value: paths?.configDir },
                  { label: '数据', value: paths?.dataDir },
                  { label: '日志', value: paths?.logsDir },
                  { label: '备份', value: paths?.backupsDir }
                ]"
                :key="row.label"
                class="path-line"
              >
                <span class="path-label">{{ row.label }}</span>
                <span class="mono selectable path-value">{{ row.value }}</span>
                <button class="icon-btn" type="button" title="复制路径" @click="copyPath(row.value)">
                  <svg viewBox="0 0 16 16">
                    <rect x="5.2" y="5.2" width="7.6" height="7.6" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" />
                    <path d="M3.2 10.2V4.8a1.5 1.5 0 0 1 1.5-1.5h5.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
                  </svg>
                </button>
              </div>
              <template #foot>
                <div class="foot-actions">
                  <el-button v-if="caps.folderReveal" size="small" :icon="FolderOpened" @click="openDir('data')">打开数据目录</el-button>
                  <el-button v-if="caps.folderReveal" size="small" :icon="FolderOpened" @click="openDir('config')">打开配置目录</el-button>
                  <el-button v-if="caps.folderReveal" size="small" :icon="FolderOpened" @click="openDir('logs')">打开日志目录</el-button>
                  <el-button size="small" @click="copyLogs">复制最近日志</el-button>
                  <el-button size="small" type="primary" @click="copyDiag">复制诊断信息</el-button>
                  <el-button size="small" :icon="Refresh" @click="app.boot()">重新连接后端</el-button>
                </div>
                出了问题时先「复制诊断信息」（版本、最近错误、最近的日志一起带走），
                把它发过来能少问好几轮。
              </template>
            </SettingGroup>

            <SettingGroup title="注册" desc="注册码绑定本机的机器码，换电脑或重装系统要重新要一份。">
              <template #icon>
                <svg viewBox="0 0 16 16">
                  <path d="M8 2.2 12.6 4v3.7c0 2.8-1.9 4.8-4.6 6.1-2.7-1.3-4.6-3.3-4.6-6.1V4L8 2.2Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />
                  <path d="m5.9 7.9 1.5 1.5 2.8-2.9" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </template>
              <div class="path-line">
                <span class="path-label">机器码</span>
                <span class="mono selectable path-value">{{ license?.machine }}</span>
              </div>
              <div class="path-line">
                <span class="path-label">状态</span>
                <el-tag size="small" :type="license?.ok ? 'success' : 'warning'" effect="plain">
                  {{ license?.hint }}
                </el-tag>
              </div>
              <SettingRow v-if="!license?.ok" label="注册码" block desc="粘贴新的注册码后点击保存即可更新授权信息">
                <div class="row-line" data-readonly-allow>
                  <el-input v-model="licenseInput" class="mono license-input" placeholder="粘贴注册码" />
                  <el-button type="primary" @click="doSaveLicense">保存注册码</el-button>
                </div>
              </SettingRow>
            </SettingGroup>

            <!-- Android 没有「备份与还原」页签：清空数据放在关于页，备份提示按无还原入口说明 -->
            <ClearDataGroup v-if="caps.platform === 'android'" :can-restore="false" />
          </template>

          <div v-if="noMatch" class="empty-filter">当前页没有匹配的设置项，换个关键词试试。</div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.settings {
  flex: 1;
  min-height: 0;
  display: flex;
}
/* ---------- 设置分类 ---------- */
.settings-nav {
  width: 194px;
  flex: none;
  display: flex;
  flex-direction: column;
  padding: 14px 10px 12px;
  background: var(--color-surface);
  border-right: 1px solid var(--color-border-subtle);
  overflow: auto;
}
.nav-head {
  padding: 2px 8px 12px;
}
.nav-head b { display: block; font-size: var(--font-size-lg); font-weight: var(--font-weight-semibold); letter-spacing: 0.2px; color: var(--color-text); }
.nav-head span { display: block; margin-top: 2px; font-size: var(--font-size-xs); color: var(--color-text-faint); }
.nav-item {
  width: 100%;
  display: flex;
  align-items: flex-start;
  gap: 9px;
  padding: 8px 9px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  text-align: left;
  color: var(--color-text-secondary);
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast);
}
.nav-item + .nav-item {
  margin-top: 2px;
}

.nav-item:hover {
  background: var(--color-surface-hover);
}

.nav-item.active {
  background: var(--color-accent-soft-subtle);
  /* 不能直接用 --color-accent-deep：深色主题里它是深色（给 hover 背景用的），当字会看不见 */
  color: var(--color-accent-soft-fg);
}

.nav-ico {
  width: 24px;
  height: 24px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}

.nav-item.active .nav-ico {
  background: var(--color-accent-soft);
  color: var(--color-accent);
}

.nav-ico svg { width: 14px; height: 14px; }

.nav-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.nav-label {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-medium);
  line-height: 1.45;
}

.nav-desc {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  line-height: 1.4;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.nav-item.active .nav-desc {
  color: var(--color-accent);
  opacity: 0.78;
}
/* ---------- 右侧内容 ---------- */
.settings-main {
  flex: 1;
  min-width: 0;
  /* Android 改为纵向布局后，这里必须允许收缩，否则 pane-scroll 会被内容撑开而无法滚动 */
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-bg);
}

.settings-top {
  flex: none;
  display: flex;
  align-items: flex-start;
  gap: 14px;
  padding: 15px 18px 10px;
}

.page-heading {
  min-width: 0;
  flex: 1;
}

.page-heading h2 {
  margin: 0;
  font-size: 16px;
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  line-height: 1.35;
}

.page-heading p {
  margin: 3px 0 0;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
  line-height: 1.5;
}

.top-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding-top: 2px;
}

.search-box {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 196px;
  height: 32px;
  padding: 0 9px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-faint);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.search-box:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 12%, transparent);
}

.search-box svg { width: 14px; height: 14px; flex: none; }

.search-box input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  font-size: var(--font-size-sm);
  color: var(--color-text);
}

.search-box input::placeholder {
  color: var(--color-text-placeholder);
}

.btn-ghost {
  height: 32px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast);
}

.btn-ghost:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.soft-pill,
.ver-pill {
  height: 28px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 10px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.soft-pill {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
}

.soft-pill b {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}

.ver-pill .dot {
  width: 6px;
  height: 6px;
  border-radius: var(--radius-circle);
  background: var(--color-success);
}

.pane-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px 18px 26px;
}
.pane { display: flex; flex-direction: column; gap: 12px; }
.pane-scroll.updates-scroll {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding-bottom: 18px;
}
.updates-scroll .pane {
  flex: 1;
  min-height: 0;
  gap: 0;
}
/* 路径 / 注册码那一行：输入框吃掉剩余宽度，按钮不换行 */
.row-line {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
}

.row-line :deep(.el-input) {
  flex: 1;
  min-width: 0;
}

.row-line :deep(.el-button + .el-button) {
  margin-left: 0;
}

.license-input {
  max-width: 360px;
}

.path-line {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 36px;
  padding: 7px 16px;
  font-size: var(--font-size-sm);
}

.path-line + .path-line {
  border-top: 1px solid var(--color-border-subtle);
}

.path-label {
  width: 64px;
  flex: none;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}

.path-value {
  flex: 1;
  min-width: 0;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.icon-btn {
  width: 26px;
  height: 26px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-faint);
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast);
}

.icon-btn:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.icon-btn svg { width: 13px; height: 13px; }

.foot-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 8px;
}

.foot-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

.empty-filter {
  padding: 38px 16px;
  text-align: center;
  color: var(--color-text-faint);
  font-size: var(--font-size-sm);
}

@media (max-width: 920px) {
  .settings-nav {
    width: 168px;
  }
  .top-actions .search-box {
    width: 150px;
  }
}

/* ── Android 平板：设置分类改成顶部横滑胶囊，把整块宽度让给右侧代号册表格 ── */
html.is-android .settings {
  flex-direction: column;
}
html.is-android .settings-nav {
  width: auto;
  flex: none;
  flex-direction: row;
  align-items: center;
  gap: 4px;
  padding: 6px 10px;
  border-right: 0;
  border-bottom: 1px solid var(--color-border-subtle);
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: none;
}
html.is-android .settings-nav::-webkit-scrollbar {
  display: none;
}
html.is-android .nav-head {
  display: none;
}
html.is-android .nav-item {
  width: auto;
  flex: none;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: var(--radius-pill);
}
html.is-android .nav-item + .nav-item {
  margin-top: 0;
}
html.is-android .nav-ico {
  width: 22px;
  height: 22px;
  border-radius: var(--radius-circle);
}
html.is-android .nav-text {
  flex-direction: row;
  align-items: center;
}
html.is-android .nav-label {
  font-size: var(--font-size-sm);
  white-space: nowrap;
}
html.is-android .nav-desc {
  display: none;
}
/* Android 平板：顶部分组胶囊已经标出当前页，不再重复 h2 标题和页内搜索框，
 * 释放纵向空间给代号册表格；外观页只保留恢复默认按钮，更新说明页只保留版本统计胶囊。 */
html.is-android .settings-top {
  display: none;
}
html.is-android .settings-top.look-only {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  padding: 2px 12px 0;
}
html.is-android .settings-top.updates-only {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  padding: 2px 12px 0;
}
html.is-android .page-heading,
html.is-android .search-box {
  display: none;
}
html.is-android .pane-scroll {
  padding: 2px 10px 10px;
}
html.is-android .pane {
  gap: 8px;
}
</style>

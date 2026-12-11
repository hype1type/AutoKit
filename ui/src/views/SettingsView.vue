<script setup lang="ts">
/**
 * 设置面板（旧版 settings/ 那一套：界面、备份、清理、日志、注册）。
 *
 * 每个改动都落 core 的 `UiState` / `ConfigManager`，**重启保持**；
 * 备份/还原、孤儿清理、日志读取全部走 command（§4 数据目录兼容）。
 *
 * 版面是「一块一组」（`SettingGroup`）+「一项一行」（`SettingRow`）：
 * 组标题说这块管什么，行里的说明说这一项什么时候要改。事项分成五个标签页，
 * 界面相关的三项（主题 / 布局 / 外部程序）分开 —— 以前全挤在「界面」里，
 * 找 Python 路径要先往下滚三屏。
 */
import { computed, onMounted, ref } from 'vue'
import { FolderOpened, Refresh } from '@element-plus/icons-vue'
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
  type BackupRow,
  type LicenseView,
  type PathsView
} from '../api/maintenance'
import { kbRead, kbSetPython, kbStatus, type KbStatus } from '../api/kb'
import { copyDiagnosis } from '../ui/errors'
import { isCancelled } from '../api/jobs'
import { runJob } from '../composables/useJob'
import { scriptDirGet, scriptDirSet } from '../api/uiExtra'
import { catiaMacroDirGet, catiaMacroDirSet } from '../api/catia'
import { resetUi, saveUi, settingsView, type SettingsView } from '../api/settings'
import { copyText } from '../api/clipboard'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { TABS, macroDirText, pct, placeTag, px, type SettingsTab } from '../ui/settingsForm'
import AiPane from '../components/settings/AiPane.vue'
import CleanPane from '../components/settings/CleanPane.vue'
import SettingGroup from '../components/settings/SettingGroup.vue'
import SettingRow from '../components/settings/SettingRow.vue'

const app = useAppStore()

const settings = ref<SettingsView | null>(null)
const backups = ref<BackupRow[]>([])
const paths = ref<PathsView | null>(null)
const license = ref<LicenseView | null>(null)
const licenseInput = ref('')
const busy = ref(false)
/** 知识工程：Python 解释器路径（脚本按约定放同目录）。 */
const kb = ref<KbStatus | null>(null)
const kbPython = ref('')
const kbBusy = ref(false)
const tab = ref<SettingsTab>('look')

const limits = computed(() => settings.value?.limits)
const ui = computed(() => settings.value?.ui)

async function reload() {
  try {
    settings.value = await settingsView()
    paths.value = await pathsView()
    license.value = await licenseStatus()
    licenseInput.value = license.value.code
  } catch (err) {
    toastError(err, '读取设置失败')
  }
}

async function reloadBackups() {
  backups.value = await listBackups().catch(() => [])
}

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
    const row = await runJob('backup', '正在备份整库…', (id) => makeBackup(id, '手动'))
    await reloadBackups()
    toastOk(`备份完成：${row.name}（${row.summary}）`)
  } catch (err) {
    if (!isCancelled(err)) toastError(err, '备份失败')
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
    const result = await runJob('restore', '正在还原…', (id) => restoreBackup(row.name, id))
    await reload()
    await app.loadPageTools()
    toastOk(`已还原 ${result.files} 个文件 → ${result.dir}`)
  } catch (err) {
    if (isCancelled(err)) app.setStatus('已取消还原', 'info')
    else toastError(err, '还原失败')
  } finally {
    busy.value = false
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
        <el-radio-button v-for="item in TABS" :key="item.value" :value="item.value">
          {{ item.label }}
        </el-radio-button>
      </el-radio-group>
      <span class="fill" />
      <el-button v-if="tab === 'look'" @click="doResetUi">恢复默认界面</el-button>
    </div>

    <div class="body scroll">
      <!-- ------------------------------ 外观与布局 ------------------------------ -->
      <template v-if="tab === 'look'">
        <SettingGroup title="主题与窗口" desc="配色和窗口行为，只改界面，不动数据。">
          <SettingRow label="深色主题" desc="深色配色。夜里对着零件屏幕看图纸不刺眼">
            <el-switch
              :model-value="ui?.themeDark"
              @change="updateUi({ themeDark: Boolean($event) })"
            />
          </SettingRow>
          <SettingRow label="窗口置顶" desc="总浮在别的程序前面，方便对着 CATIA 抄参数（Ctrl+T 也能切）">
            <!-- 绑 store 而不是 `ui`：`ui` 是进页面时的快照，Ctrl+T 或侧栏按钮改完之后
                 它不会更新，开关就停在未选中 —— 看起来像「置顶没生效」。 -->
            <el-switch :model-value="app.topmost" @change="app.toggleTopmost()" />
          </SettingRow>
          <SettingRow
            label="启动时跟随鼠标屏幕"
            desc="开在哪块屏，就看启动时鼠标在哪块屏（窗口居中）。关掉则记住上次关闭时的位置"
          >
            <!-- 同样绑 store：这个值只在下次启动生效，改完开关要立刻反映出来 -->
            <el-switch :model-value="app.followCursor" @change="app.toggleFollowCursor()" />
          </SettingRow>
          <SettingRow label="监听剪贴板里的编号" desc="复制一段编号就自动填进查询框，省一次粘贴">
            <el-switch
              :model-value="ui?.clipboardWatch"
              @change="updateUi({ clipboardWatch: Boolean($event) })"
            />
          </SettingRow>
        </SettingGroup>

        <SettingGroup
          title="布局比例"
          desc="窗口里几块区域各占多宽。直接拖分隔条也行，这里显示的就是当前值。"
        >
          <SettingRow label="目录两栏比例" desc="目录页左栏（清单）占整页的宽度">
            <el-slider
              class="slider"
              :model-value="ui?.catalogSplit"
              :min="limits?.splitMin ?? 0.15"
              :max="limits?.splitMax ?? 0.85"
              :step="0.01"
              @change="updateUi({ catalogSplit: Number($event) })"
            />
            <span class="val mono">{{ pct(ui?.catalogSplit) }}</span>
          </SettingRow>
          <SettingRow label="选型夹占左栏" desc="目录页左栏里，选型夹（上面那块）占的高度">
            <el-slider
              class="slider"
              :model-value="ui?.pickRatio"
              :min="limits?.pickMin ?? 0.1"
              :max="limits?.pickMax ?? 0.6"
              :step="0.01"
              @change="updateUi({ pickRatio: Number($event) })"
            />
            <span class="val mono">{{ pct(ui?.pickRatio) }}</span>
          </SettingRow>
          <SettingRow label="解析输入栏宽度" desc="解析页左边输入栏的宽度，右边结果区自动占剩下的">
            <el-slider
              class="slider"
              :model-value="ui?.parserInputWidth"
              :min="limits?.inputMin ?? 240"
              :max="limits?.inputMax ?? 900"
              :step="10"
              @change="updateUi({ parserInputWidth: Number($event) })"
            />
            <span class="val mono">{{ px(ui?.parserInputWidth) }}</span>
          </SettingRow>
        </SettingGroup>

        <p class="page-foot">改动即时保存，重启后保持。</p>
      </template>

      <!-- ------------------------------ 外部程序 ------------------------------ -->
      <template v-else-if="tab === 'paths'">
        <SettingGroup
          title="知识工程（读 CATIA 参数）"
          desc="读参数时用这个解释器跑脚本，连上“已经打开”的那份 CATIA。"
        >
          <SettingRow
            label="Python 解释器"
            block
            desc="只用它来执行脚本，脚本放在下面那个「脚本文件夹」里，不必和它同目录"
          >
            <template #tag>
              <el-tag size="small" effect="plain" :type="placeTag(kb?.pythonExists, '解释器').type">
                {{ placeTag(kb?.pythonExists, '解释器').text }}
              </el-tag>
            </template>
            <div class="row-line">
              <el-input v-model="kbPython" class="mono" placeholder="D:\CarRe\python-3.10.2\python.exe" />
              <el-button :loading="kbBusy" @click="pickPython">浏览…</el-button>
              <el-button type="primary" :loading="kbBusy" @click="saveKbPython">保存</el-button>
              <el-button :loading="kbBusy" @click="testKbRead">试读一次</el-button>
            </div>
          </SettingRow>

          <SettingRow
            label="脚本文件夹"
            block
            desc="所有 Python 脚本都从这里找，包括知识工程脚本和模板里的「脚本块」"
          >
            <template #tag>
              <el-tag size="small" effect="plain" :type="placeTag(kb?.scriptExists, '脚本').type">
                {{ placeTag(kb?.scriptExists, '脚本').text }}
              </el-tag>
            </template>
            <div class="row-line">
              <el-input v-model="scriptDir" class="mono" placeholder="D:\CarRe\python-3.10.2" />
              <el-button :loading="kbBusy" @click="pickScriptDir">选目录…</el-button>
              <el-button type="primary" :loading="kbBusy" @click="saveScriptDir">保存</el-button>
            </div>
          </SettingRow>

          <template #foot>
            <template v-if="kb">
              当前脚本：<span class="mono">{{ kb.scriptPath || '（还没配）' }}</span><br />
            </template>
            读取时连的是当前已打开的那份 CATIA，不会新建实例 —— 先把零件打开再读。
            CATIA 和本程序的权限要一致（都用普通权限，别一边管理员一边普通）。
          </template>
        </SettingGroup>

        <SettingGroup
          title="CATIA 宏"
          desc="数据页「CATIA宏」块从这个目录找宏文件；留空就跟脚本文件夹走。"
        >
          <SettingRow label="宏文件夹" block :desc="macroDirText(macroDir, scriptDir)">
            <div class="row-line">
              <el-input v-model="macroDir" class="mono" placeholder="留空 = 跟脚本文件夹" />
              <el-button :loading="kbBusy" @click="pickMacroDir">选目录…</el-button>
              <el-button type="primary" :loading="kbBusy" @click="saveMacroDir">保存</el-button>
            </div>
          </SettingRow>

          <template #foot>
            <ul class="notes">
              <li>
                只认 <code>.catvbs</code> 和 <code>.CATScript</code>；普通的 <code>.vbs</code>
                不是 CATIA 宏，改名成 <code>.catvbs</code> 就能用。
              </li>
              <li>
                入口函数是 <code>CATMain(target)</code>；自己写的宏不需要参数，写成
                <code>Sub CATMain()</code>。
              </li>
              <li>
                这个目录里有什么，模板的下拉框就列什么 —— 改宏、加宏都不用重新编译程序。
              </li>
              <li>
                宏在 CATIA 进程内执行（<code>SystemService.ExecuteScript</code>），搜索和居中
                都在里面完成，不会另开一个 CATIA。
              </li>
            </ul>
          </template>
        </SettingGroup>
      </template>

      <!-- ------------------------------ 备份与还原 ------------------------------ -->
      <SettingGroup
        v-else-if="tab === 'data'"
        title="备份与还原"
        desc="备份是整个数据目录的副本；还原会用备份内容覆盖当前数据。"
      >
        <template #actions>
          <el-button size="small" :icon="FolderOpened" @click="openDir('backups')">
            打开备份目录
          </el-button>
          <el-button size="small" type="primary" :loading="busy" @click="doBackup">
            立即备份
          </el-button>
        </template>
        <el-table :data="backups" size="small" height="320" empty-text="还没有备份">
          <el-table-column prop="name" label="备份" min-width="200" />
          <el-table-column prop="summary" label="大小" width="160" />
          <el-table-column width="90" align="right">
            <template #default="{ row }">
              <el-button size="small" :disabled="busy" @click="doRestore(row)">还原</el-button>
            </template>
          </el-table-column>
        </el-table>
        <template #foot>
          共 {{ backups.length }} 份，放在 <code>carre/backups/&lt;时间戳&gt;/</code>。
          还原前建议先做一次新备份。
        </template>
      </SettingGroup>

      <!-- AI 识别：供应商列表 + 调用参数（自己读写 config/ai.json） -->
      <AiPane v-else-if="tab === 'ai'" />

      <!-- 清理：孤儿扫描 + 图片回收站，两块自己读盘、自己回收缩略图 -->
      <CleanPane v-else-if="tab === 'clean'" />

      <!-- ------------------------------ 关于 ------------------------------ -->
      <template v-else-if="tab === 'about'">
        <SettingGroup title="版本与目录" :desc="`当前版本 ${app.info?.version ?? '—'}`">
          <div class="paths-table">
            <div v-for="row in [
              { label: '项目根', value: paths?.baseDir },
              { label: '配置', value: paths?.configDir },
              { label: '数据', value: paths?.dataDir },
              { label: '日志', value: paths?.logsDir },
              { label: '备份', value: paths?.backupsDir }
            ]" :key="row.label" class="path-line">
              <span class="path-label">{{ row.label }}</span>
              <span class="mono selectable">{{ row.value }}</span>
            </div>
          </div>
          <template #foot>
            <div class="foot-actions">
              <el-button size="small" :icon="FolderOpened" @click="openDir('data')">
                打开数据目录
              </el-button>
              <el-button size="small" :icon="FolderOpened" @click="openDir('config')">
                打开配置目录
              </el-button>
              <el-button size="small" :icon="FolderOpened" @click="openDir('logs')">
                打开日志目录
              </el-button>
              <el-button size="small" @click="copyLogs">复制最近日志</el-button>
              <el-button size="small" @click="copyDiag">复制诊断信息</el-button>
              <el-button size="small" :icon="Refresh" @click="app.boot()">重新连接后端</el-button>
            </div>
            出了问题时先「复制诊断信息」（版本、最近错误、最近的日志一起带走），
            把它发过来能少问好几轮。
          </template>
        </SettingGroup>

        <SettingGroup
          title="注册"
          desc="注册码绑定本机的机器码，换电脑或重装系统要重新要一份。"
        >
          <div class="path-line">
            <span class="path-label">机器码</span>
            <span class="mono selectable">{{ license?.machine }}</span>
          </div>
          <div class="path-line">
            <span class="path-label">状态</span>
            <el-tag size="small" :type="license?.ok ? 'success' : 'warning'" effect="plain">
              {{ license?.hint }}
            </el-tag>
          </div>
          <div class="row-line paste-line">
            <el-input v-model="licenseInput" class="mono" placeholder="粘贴注册码" />
            <el-button type="primary" @click="doSaveLicense">保存注册码</el-button>
          </div>
        </SettingGroup>
      </template>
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

/* 一列滑杆的右边缘要对齐：宽度写在父级（插槽内容带父级 scope），数值固定占位 */
.slider {
  width: 220px;
}

.val {
  width: 52px;
  text-align: right;
  color: var(--muted);
  font-size: 12px;
}

/* 路径 / 注册码那一行：输入框吃掉剩余宽度，按钮不换行 */
.row-line {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
}

.row-line .el-input {
  flex: 1;
  min-width: 0;
}

.notes {
  margin: 0;
  padding-left: 16px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.notes li {
  line-height: 1.7;
}

.notes code {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--muted);
}

.page-foot {
  margin: 0 2px;
  font-size: 12px;
  color: var(--hint-text);
}

/* 关于页的路径清单：标签定宽，路径可以选中复制 */
.paths-table {
  padding: 4px 0;
}

.path-line {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 0;
  font-size: 12px;
}

.path-label {
  width: 52px;
  flex: none;
  color: var(--muted);
}

.path-line .mono {
  min-width: 0;
  overflow-wrap: anywhere;
}

.paste-line {
  margin-top: 8px;
}

.paste-line .el-input {
  max-width: 360px;
}

.foot-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 6px;
}

</style>

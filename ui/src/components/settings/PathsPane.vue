<script setup lang="ts">
/** 外部程序：Python 解释器 / 脚本文件夹 / CATIA 宏目录（状态与路径由 SettingsView 持有）。 */
import { Search } from '@element-plus/icons-vue'
import type { KbStatus } from '../../api/kb'
import { macroDirText, placeTag } from '../../ui/settingsForm'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

defineProps<{
  kb: KbStatus | null
  kbBusy: boolean
  kbScanning: boolean
  kbPython: string
  scriptDir: string
  macroDir: string
}>()

const emit = defineEmits<{
  'update:kbPython': [value: string]
  'update:scriptDir': [value: string]
  'update:macroDir': [value: string]
  scanEnv: []
  pickPython: []
  saveKbPython: []
  testKbRead: []
  pickScriptDir: []
  saveScriptDir: []
  pickMacroDir: []
  saveMacroDir: []
}>()
</script>

<template>
  <SettingGroup
    title="知识工程（读 CATIA 参数）"
    desc="读参数时用这个解释器跑脚本，连上“已经打开”的那份 CATIA。自动检索：Python 在程序所在目录与当前目录里找，脚本文件夹在数据目录（carre/data）下找。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="2" y="3" width="12" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" />
        <path d="m5 7 2 2-2 2M8.5 11H11" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </template>
    <template #actions>
      <el-button
        size="small"
        :icon="Search"
        :loading="kbScanning"
        title="程序目录 / 当前目录里找 python.exe；数据目录（carre/data）里找 .py 脚本文件夹"
        @click="emit('scanEnv')"
      >
        自动检索
      </el-button>
    </template>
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
        <el-input
          class="mono"
          :model-value="kbPython"
          placeholder="D:\CarRe\python-3.10.2\python.exe"
          @update:model-value="emit('update:kbPython', String($event ?? ''))"
        />
        <el-button :loading="kbBusy" @click="emit('pickPython')">浏览…</el-button>
        <el-button type="primary" :loading="kbBusy" @click="emit('saveKbPython')">保存</el-button>
        <el-button :loading="kbBusy" @click="emit('testKbRead')">试读一次</el-button>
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
        <el-input
          class="mono"
          :model-value="scriptDir"
          placeholder="D:\CarRe\python-3.10.2"
          @update:model-value="emit('update:scriptDir', String($event ?? ''))"
        />
        <el-button :loading="kbBusy" @click="emit('pickScriptDir')">选目录…</el-button>
        <el-button type="primary" :loading="kbBusy" @click="emit('saveScriptDir')">保存</el-button>
      </div>
    </SettingRow>

    <template #foot>
      <div class="callout">
        <svg viewBox="0 0 16 16">
          <circle cx="8" cy="8" r="5.8" fill="none" stroke="currentColor" stroke-width="1.4" />
          <path d="M8 7.2v3.6M8 4.9v.2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
        </svg>
        <span>
          <template v-if="kb">
            当前脚本：<span class="mono">{{ kb.scriptPath || '（还没配）' }}</span><br />
          </template>
          读取时连的是当前已打开的那份 CATIA，不会新建实例 —— 先把零件打开再读。
          CATIA 和本程序的权限要一致（都用普通权限，别一边管理员一边普通）。
        </span>
      </div>
    </template>
  </SettingGroup>

  <SettingGroup title="CATIA 宏" desc="数据页「CATIA宏」块从这个目录找宏文件；留空就跟脚本文件夹走。">
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M4.2 5.2 2.4 8l1.8 2.8M11.8 5.2 13.6 8l-1.8 2.8M9.2 3.8 6.8 12.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </template>
    <SettingRow label="宏文件夹" block :desc="macroDirText(macroDir, scriptDir)">
      <div class="row-line">
        <el-input
          class="mono"
          :model-value="macroDir"
          placeholder="留空 = 跟脚本文件夹"
          @update:model-value="emit('update:macroDir', String($event ?? ''))"
        />
        <el-button :loading="kbBusy" @click="emit('pickMacroDir')">选目录…</el-button>
        <el-button type="primary" :loading="kbBusy" @click="emit('saveMacroDir')">保存</el-button>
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
        <li>这个目录里有什么，模板的下拉框就列什么 —— 改宏、加宏都不用重新编译程序。</li>
        <li>
          宏在 CATIA 进程内执行（<code>SystemService.ExecuteScript</code>），搜索和居中都在里面完成，不会另开一个 CATIA。
        </li>
      </ul>
    </template>
  </SettingGroup>
</template>

<style scoped>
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

.callout {
  display: flex;
  gap: 8px;
  padding: 9px 11px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  font-size: var(--font-size-sm);
  line-height: 1.65;
  color: var(--color-text-muted);
}

.callout svg {
  width: 14px;
  height: 14px;
  flex: none;
  margin-top: 2px;
  color: var(--color-accent);
}

.notes {
  margin: 0;
  padding-left: 16px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.notes li {
  line-height: 1.7;
}

.notes code {
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  background: var(--color-surface-muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
</style>
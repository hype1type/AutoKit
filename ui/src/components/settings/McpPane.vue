<script setup lang="ts">
/**
 * MCP 接入设置页：AutoKit 作为只读 MCP Server。
 *
 * 本组件只持有页面状态与动作；桌面 / Android 接入卡与能力诊断卡拆成子组件，
 * 避免设置页继续膨胀，也方便以后单独调整某一端。
 */
import { computed, onMounted, ref } from 'vue'

import { copyText } from '../../api/clipboard'
import {
  mcpCheck,
  mcpRegenerateToken,
  mcpStart,
  mcpStatus,
  mcpStop,
  type McpCheckResult,
  type McpStatus
} from '../../api/mcp'
import { recentLogs } from '../../api/maintenance'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import {
  buildAndroidMcpConfig,
  buildMcpDiagnosis,
  buildWindowsMcpConfig,
  maskToken,
  mcpPlatformLabel,
  templateDef,
  type McpClientTemplate
} from '../../ui/mcpConfig'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'
import McpAccessCard from './McpAccessCard.vue'
import McpDiagnosticsCard from './McpDiagnosticsCard.vue'

const status = ref<McpStatus | null>(null)
const check = ref<McpCheckResult | null>(null)
const loading = ref(false)
const serviceBusy = ref(false)
const checkBusy = ref(false)
const template = ref<McpClientTemplate>('generic')
const tokenVisible = ref(false)
const logs = ref('')
const logsOpen = ref(false)
const logsLoading = ref(false)

const android = computed(() => status.value?.platform === 'android')
const templateInfo = computed(() => templateDef(template.value))
const windowsConfig = computed(() => buildWindowsMcpConfig(status.value))
const androidConfig = computed(() => buildAndroidMcpConfig(status.value?.url, status.value?.token))
const tokenText = computed(() => {
  const token = status.value?.token ?? ''
  if (!token) return '启用后生成'
  return tokenVisible.value ? token : maskToken(token)
})

async function refreshStatus(showError = true): Promise<McpStatus | null> {
  try {
    status.value = await mcpStatus()
    return status.value
  } catch (err) {
    if (showError) toastError(err, '读取 MCP 状态失败')
    return null
  }
}

async function refreshCheck(notify = false): Promise<void> {
  checkBusy.value = true
  try {
    check.value = await mcpCheck()
    if (notify) toastOk(check.value.ok ? '自检通过' : '自检完成，有需要处理的项')
  } catch (err) {
    if (notify) toastError(err, 'MCP 自检失败')
  } finally {
    checkBusy.value = false
  }
}

async function reload(): Promise<void> {
  loading.value = true
  try {
    await refreshStatus()
    await refreshCheck(false)
  } finally {
    loading.value = false
  }
}

async function copy(value: string | null | undefined, okText: string): Promise<void> {
  const text = value?.trim()
  if (!text) {
    toastError('内容为空，暂时没有可复制的内容', '复制失败')
    return
  }
  try {
    await copyText(text)
    toastOk(okText)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

async function toggleService(): Promise<void> {
  if (!status.value || serviceBusy.value) return
  serviceBusy.value = true
  try {
    if (status.value.running) {
      status.value = await mcpStop()
      tokenVisible.value = false
      toastOk('本机 MCP 服务已停止')
    } else {
      status.value = await mcpStart()
      toastOk('本机 MCP 服务已开启（仅本机 127.0.0.1 可访问）')
    }
    await refreshCheck(false)
  } catch (err) {
    toastError(err, status.value.running ? '停止本机 MCP 服务失败' : '开启本机 MCP 服务失败')
  } finally {
    serviceBusy.value = false
  }
}

async function regenerateToken(): Promise<void> {
  if (!status.value?.running || serviceBusy.value) return
  const ok = await confirmAction(
    '重新生成后，已连接的客户端需要更新 Bearer Token 才能继续访问。继续？',
    { title: '重新生成 Token', confirmText: '重新生成' }
  )
  if (!ok) return
  serviceBusy.value = true
  try {
    status.value = await mcpRegenerateToken()
    tokenVisible.value = false
    toastOk('Token 已重新生成，请更新客户端配置')
  } catch (err) {
    toastError(err, '重新生成 Token 失败')
  } finally {
    serviceBusy.value = false
  }
}

async function toggleLogs(): Promise<void> {
  logsOpen.value = !logsOpen.value
  if (!logsOpen.value || logs.value) return
  logsLoading.value = true
  try {
    logs.value = await recentLogs(120)
  } catch (err) {
    toastError(err, '读取近期日志失败')
  } finally {
    logsLoading.value = false
  }
}

async function copyClientConfig(): Promise<void> {
  await copy(android.value ? androidConfig.value : windowsConfig.value, '已复制客户端配置片段')
}

async function copyDiagnosis(): Promise<void> {
  await copy(buildMcpDiagnosis(status.value, check.value, logs.value), '已复制 MCP 诊断信息')
}

onMounted(() => {
  void reload()
})
</script>

<template>
  <SettingGroup
    title="MCP 接入状态"
    desc="AutoKit 先作为只读 MCP Server，让外部 AI 客户端查询线束、器件、电源、节点与资料库；不提供写入、删除、SQL 或脚本执行。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <path d="M6 3.2v2.2M10 3.2v2.2M4.2 5.4h7.6v3.2a3.8 3.8 0 0 1-3.8 3.8A3.8 4 0 0 1 4.2 8.6V5.4Z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round" />
        <path d="M8 12.4v1.4M6.4 9.2h.1M9.5 9.2h.1" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
      </svg>
    </template>
    <template #actions>
      <button class="mcp-btn" type="button" :disabled="checkBusy" @click="refreshCheck(true)">
        {{ checkBusy ? '检查中…' : '检查环境' }}
      </button>
      <button class="mcp-btn primary" type="button" :disabled="loading || !status" @click="copyClientConfig">
        复制客户端配置
      </button>
    </template>

    <SettingRow label="当前平台" desc="不同平台使用不同的接入方式与工具范围。">
      <template #tag>
        <span class="mcp-tag accent">只读模式</span>
      </template>
      <span class="mcp-value">{{ mcpPlatformLabel(status?.platform) }}</span>
    </SettingRow>

    <SettingRow label="可用工具" desc="工具按平台能力过滤；Android 端不会列出 Windows 专属工具。">
      <span class="mcp-value strong">{{ status?.toolCount ?? 0 }} 个只读工具</span>
    </SettingRow>

    <SettingRow label="数据库只读检查" desc="只读入口不会建表、升级 schema 或导入旧 JSON；未初始化时请先打开一次汽车工具箱。">
      <template #tag>
        <span class="mcp-tag" :class="status?.dbReady ? 'ok' : 'warn'">
          {{ status?.dbReady ? '已就绪' : '未就绪' }}
        </span>
      </template>
      <span class="mcp-value">{{ status?.dbReady ? `schema v${status.schemaVersion}` : status?.dbMessage || '等待检查' }}</span>
    </SettingRow>

    <template #foot>
      客户端发起的是本机查询：Windows 通过独立 stdio 进程，Android 通过应用内 127.0.0.1 loopback HTTP。关闭应用后服务不会常驻。
    </template>
  </SettingGroup>

  <McpAccessCard
    :status="status"
    :template="template"
    :template-info="templateInfo"
    :windows-config="windowsConfig"
    :android-config="androidConfig"
    :token-text="tokenText"
    :token-visible="tokenVisible"
    :service-busy="serviceBusy"
    :loading="loading"
    @update:template="template = $event"
    @update:token-visible="tokenVisible = $event"
    @toggle-service="toggleService"
    @regenerate-token="regenerateToken"
    @copy="copy"
  />

  <McpDiagnosticsCard
    :status="status"
    :check="check"
    :check-busy="checkBusy"
    :logs="logs"
    :logs-open="logsOpen"
    :logs-loading="logsLoading"
    @refresh-check="refreshCheck(true)"
    @copy-diagnosis="copyDiagnosis"
    @toggle-logs="toggleLogs"
  />
</template>

<style src="./mcpPane.css"></style>

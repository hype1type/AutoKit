<script setup lang="ts">
/**
 * MCP 接入设置页：AutoKit 作为 MCP Server，默认只读，可开启受控写入。
 *
 * 本组件只持有页面状态与动作；桌面 / Android 接入卡与能力诊断卡拆成子组件，
 * 避免设置页继续膨胀，也方便以后单独调整某一端。
 */
import { computed, onMounted, ref } from 'vue'

import { copyText } from '../../api/clipboard'
import {
  mcpCheck,
  mcpRegenerateAddress,
  mcpRegenerateToken,
  mcpSetWriteEnabled,
  mcpStart,
  mcpStatus,
  mcpStop,
  type McpCheckResult,
  type McpStatus
} from '../../api/mcp'
import { recentLogs } from '../../api/maintenance'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import {
  buildHttpMcpConfig,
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
const httpUrl = computed(() => status.value?.lanUrl || status.value?.url || null)
const httpConfig = computed(() =>
  buildHttpMcpConfig(httpUrl.value, status.value?.token, android.value ? 'autokit-android' : 'autokit-http')
)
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

async function toggleWriteEnabled(): Promise<void> {
  if (!status.value || serviceBusy.value) return
  const next = !status.value.writeEnabled
  if (next) {
    const ok = await confirmAction(
      '开启后，MCP 客户端可预览并提交受控写入（线束信息、走向节点与分支段、接插件、孔位、导线、器件、电源分配与接地、代号册、符号库、接插件库）；每次写入仍需要先生成计划再提交，并可通过变更集撤销。继续？',
      { title: '开启受控写入', confirmText: '开启写入' }
    )
    if (!ok) return
  }
  serviceBusy.value = true
  try {
    status.value = await mcpSetWriteEnabled(next)
    toastOk(next ? '受控写入已开启' : '已关闭受控写入，恢复只读模式')
    await refreshCheck(false)
  } catch (err) {
    toastError(err, next ? '开启受控写入失败' : '关闭受控写入失败')
  } finally {
    serviceBusy.value = false
  }
}

async function toggleService(): Promise<void> {
  if (!status.value || serviceBusy.value) return
  serviceBusy.value = true
  try {
    if (status.value.running) {
      status.value = await mcpStop()
      tokenVisible.value = false
      toastOk('MCP 服务已停止')
    } else {
      status.value = await mcpStart()
      toastOk(
        status.value.lanUrl
          ? `MCP 服务已开启，局域网地址：${status.value.lanUrl}`
          : 'MCP 服务已开启（本机 127.0.0.1 可访问，未检测到局域网地址）'
      )
    }
    await refreshCheck(false)
  } catch (err) {
    toastError(err, status.value.running ? '停止 MCP 服务失败' : '开启 MCP 服务失败')
  } finally {
    serviceBusy.value = false
  }
}

async function regenerateAddress(): Promise<void> {
  if (!status.value || serviceBusy.value) return
  const running = status.value.running
  const ok = await confirmAction(
    running
      ? '重新生成后服务会切换到新端口，正在连接的客户端需要更新服务地址。继续？'
      : '重新生成后，下次启用服务将使用新端口。继续？',
    { title: '重新生成地址', confirmText: '重新生成' }
  )
  if (!ok) return
  serviceBusy.value = true
  try {
    status.value = await mcpRegenerateAddress()
    toastOk(
      status.value.lanUrl
        ? `服务地址已更新：${status.value.lanUrl}`
        : `服务地址已更新：${status.value.url ?? `${status.value.port}`}`
    )
    await refreshCheck(false)
  } catch (err) {
    toastError(err, '重新生成地址失败')
  } finally {
    serviceBusy.value = false
  }
}

async function regenerateToken(): Promise<void> {
  if (!status.value || serviceBusy.value) return
  const hasToken = Boolean(status.value.token)
  const ok = await confirmAction(
    hasToken
      ? '重新生成后，已连接的客户端需要更新 Bearer Token 才能继续访问。继续？'
      : '将生成新的访问 Token 并保存。继续？',
    { title: hasToken ? '重新生成 Token' : '生成 Token', confirmText: hasToken ? '重新生成' : '生成' }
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
  await copy(android.value ? httpConfig.value : windowsConfig.value, '已复制客户端配置片段')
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
    desc="AutoKit 作为 MCP Server，让外部 AI 客户端查询线束、器件、电源、节点与资料库（含接插件 DJ / AMP 在线补全）；默认只读，可在下方开启受控写入（线束、走向节点、接插件、孔位与导线、器件、电源、代号册、符号库与接插件库；需要预览计划并确认提交）。不提供 SQL 或脚本执行。"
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
        <span class="mcp-tag" :class="status?.writeEnabled ? 'warn' : 'accent'">
          {{ status?.writeEnabled ? '受控写入' : '只读模式' }}
        </span>
      </template>
      <span class="mcp-value">{{ mcpPlatformLabel(status?.platform) }}</span>
    </SettingRow>

    <SettingRow label="可用工具" desc="工具按平台能力过滤；Android 端不会列出 Windows 专属工具。">
      <span class="mcp-value strong">
        {{ status?.toolCount ?? 0 }} 个{{ status?.writeEnabled ? '工具（含受控写入）' : '只读工具' }}
      </span>
    </SettingRow>

    <SettingRow
      label="受控写入"
      desc="默认关闭。开启后暴露受控写入工具：线束基础信息、走向节点与分支段、接插件、孔位、导线、器件、电源分配与接地、代号册、符号库、接插件库；每次修改先预览计划、再提交，并记录可撤销变更集。"
    >
      <template #tag>
        <span class="mcp-tag" :class="status?.writeEnabled ? 'warn' : 'muted'">
          {{ status?.writeEnabled ? '已开启' : '已关闭' }}
        </span>
      </template>
      <button
        class="mcp-btn"
        :class="{ danger: status?.writeEnabled }"
        type="button"
        :disabled="serviceBusy || !status"
        @click="toggleWriteEnabled"
      >
        {{ status?.writeEnabled ? '关闭受控写入' : '开启受控写入' }}
      </button>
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
      客户端发起的是查询或受控写入：Windows 默认通过独立 stdio 进程，也可开启应用内局域网 HTTP 服务；Android 通过应用内 HTTP 服务（支持本机与局域网）。端口与 Token 固定保存在本机配置，只有点击「重新生成」才更换；应用内 HTTP 服务关闭应用后不会常驻。
    </template>
  </SettingGroup>

  <McpAccessCard
    :status="status"
    :template="template"
    :template-info="templateInfo"
    :windows-config="windowsConfig"
    :http-config="httpConfig"
    :token-text="tokenText"
    :token-visible="tokenVisible"
    :service-busy="serviceBusy"
    :loading="loading"
    @update:template="template = $event"
    @update:token-visible="tokenVisible = $event"
    @toggle-service="toggleService"
    @regenerate-address="regenerateAddress"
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

<script setup lang="ts">
/** 桌面端（stdio）与 Android（loopback HTTP）接入卡：纯展示 + emit，不持有状态。 */
import { computed } from 'vue'

import type { McpStatus } from '../../api/mcp'
import {
  MCP_CLIENT_TEMPLATES,
  type McpClientTemplate,
  type McpClientTemplateDef
} from '../../ui/mcpConfig'
import AppSelect from '../common/AppSelect.vue'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const props = defineProps<{
  status: McpStatus | null
  template: McpClientTemplate
  templateInfo: McpClientTemplateDef
  windowsConfig: string
  androidConfig: string
  tokenText: string
  tokenVisible: boolean
  serviceBusy: boolean
  loading: boolean
}>()

const emit = defineEmits<{
  (e: 'update:template', value: McpClientTemplate): void
  (e: 'update:tokenVisible', value: boolean): void
  (e: 'toggle-service'): void
  (e: 'regenerate-token'): void
  (e: 'copy', value: string | null | undefined, okText: string): void
}>()

const android = computed(() => props.status?.platform === 'android')
const desktop = computed(() => Boolean(props.status) && !android.value)

function onTemplate(value: string): void {
  emit('update:template', value as McpClientTemplate)
}
</script>

<template>
  <!-- ------------------------------ Windows / 桌面端 ------------------------------ -->
  <SettingGroup
    v-if="desktop"
    title="桌面端接入（stdio）"
    desc="复制配置到 MCP 客户端，由客户端直接启动同目录的 autokit-mcp 程序；不需要在本应用里开启监听端口。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="2" y="3" width="12" height="8" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.35" />
        <path d="M5.6 13h4.8M8 11v2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
        <path d="m6 6 1.5 1.5L6 9M8.6 9h1.8" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </template>

    <SettingRow block label="客户端模板" :desc="templateInfo.hint">
      <div class="mcp-pick">
        <AppSelect
          :model-value="template"
          aria-label="选择 MCP 客户端模板"
          @update:model-value="onTemplate"
        >
          <option v-for="item in MCP_CLIENT_TEMPLATES" :key="item.id" :value="item.id">
            {{ item.label }}
          </option>
        </AppSelect>
        <span class="mcp-file-hint">配置文件：{{ templateInfo.configFile }}</span>
      </div>
    </SettingRow>

    <SettingRow label="MCP 程序" desc="与汽车工具箱同目录的独立可执行程序；若不存在，请重新执行构建或安装包。">
      <template #tag>
        <span class="mcp-tag" :class="status?.binaryExists ? 'ok' : 'danger'">
          {{ status?.binaryExists ? '已找到' : '找不到' }}
        </span>
      </template>
      <div class="mcp-inline">
        <code class="mcp-path selectable">{{ status?.binaryPath || '—' }}</code>
        <button class="mcp-btn small" type="button" :disabled="!status?.binaryPath" @click="emit('copy', status?.binaryPath, '已复制程序路径')">
          复制
        </button>
      </div>
    </SettingRow>

    <SettingRow label="数据根目录" desc="配置里显式带 --data-root，客户端启动 MCP 时读取的就是这里的数据。">
      <div class="mcp-stack">
        <code class="mcp-path selectable">{{ status?.dataRoot || '—' }}</code>
        <span class="mcp-sub">bootstrap：{{ status?.bootstrapFile || '—' }}</span>
      </div>
    </SettingRow>

    <SettingRow block label="客户端配置 JSON" desc="复制后合并到客户端配置文件的 mcpServers 字段；本页不会自动修改第三方客户端配置。保存后请重启客户端。">
      <div class="mcp-code-wrap">
        <button class="mcp-btn small copy-abs" type="button" @click="emit('copy', windowsConfig, '已复制 Windows MCP 配置')">
          复制
        </button>
        <pre class="mcp-code selectable">{{ windowsConfig }}</pre>
      </div>
    </SettingRow>

    <template #foot>
      自检命令：<code>autokit-mcp --doctor --data-root "&lt;数据根目录&gt;"</code>；stdout 只输出 JSON-RPC，日志走 stderr。
    </template>
  </SettingGroup>

  <!-- ------------------------------ Android 本机服务 ------------------------------ -->
  <SettingGroup
    v-else-if="android"
    title="Android 本机服务（loopback HTTP）"
    desc="在应用内开启 MCP Streamable HTTP 服务，只绑定 127.0.0.1 的随机端口，不带局域网访问；是否允许写入由上方受控写入开关决定。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="3.2" y="2.4" width="9.6" height="11.2" rx="2" fill="none" stroke="currentColor" stroke-width="1.35" />
        <path d="M5.4 6.4h5.2M5.4 8.8h3.4M10.3 10.6h.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </svg>
    </template>

    <SettingRow
      label="本机 MCP 服务"
      desc="服务仅在本应用运行期间有效；退出应用、系统回收或从最近任务划掉后都会停止，下次启动默认关闭。"
    >
      <template #tag>
        <span class="mcp-tag" :class="status?.running ? 'ok' : 'muted'">
          {{ status?.running ? '运行中' : '未启用' }}
        </span>
      </template>
      <button
        class="mcp-btn"
        :class="{ danger: status?.running, primary: !status?.running }"
        type="button"
        :disabled="serviceBusy || loading"
        @click="emit('toggle-service')"
      >
        {{ serviceBusy ? '处理中…' : status?.running ? '停止服务' : '启用本机服务' }}
      </button>
    </SettingRow>

    <SettingRow label="服务地址" desc="只监听本机回环地址，同一设备的 MCP 客户端才能连接。">
      <div class="mcp-inline">
        <code class="mcp-path selectable">{{ status?.url || '启用后显示' }}</code>
        <button class="mcp-btn small" type="button" :disabled="!status?.url" @click="emit('copy', status?.url, '已复制服务地址')">
          复制
        </button>
      </div>
    </SettingRow>

    <SettingRow label="访问 Token" desc="客户端请求需要带 Authorization: Bearer <token>；重新生成后旧 Token 立即失效。">
      <div class="mcp-inline wrap">
        <code class="mcp-path selectable">{{ tokenText }}</code>
        <button class="mcp-btn small" type="button" :disabled="!status?.token" @click="emit('update:tokenVisible', !tokenVisible)">
          {{ tokenVisible ? '隐藏' : '显示' }}
        </button>
        <button class="mcp-btn small" type="button" :disabled="!status?.token" @click="emit('copy', status?.token, '已复制访问 Token')">
          复制
        </button>
        <button class="mcp-btn small" type="button" :disabled="!status?.running || serviceBusy" @click="emit('regenerate-token')">
          重新生成
        </button>
      </div>
    </SettingRow>

    <SettingRow block label="客户端配置 JSON" desc="合并到支持 Streamable HTTP 的 MCP 客户端配置中；若客户端不支持 headers 字段，请按其文档配置 Bearer Token。">
      <div class="mcp-code-wrap">
        <button class="mcp-btn small copy-abs" type="button" :disabled="!status?.running" @click="emit('copy', androidConfig, '已复制 Android MCP 配置')">
          复制
        </button>
        <pre class="mcp-code selectable">{{ androidConfig }}</pre>
      </div>
    </SettingRow>

    <template #foot>
      Android 端不出现 Windows 专属的数据模板 / 数据页工具；服务不申请局域网权限，不对外网或同网段设备开放。
    </template>
  </SettingGroup>
</template>

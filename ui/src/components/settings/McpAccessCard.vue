<script setup lang="ts">
/** 桌面端（stdio / 可选局域网 HTTP）与 Android（HTTP）接入卡：纯展示 + emit，不持有状态。 */
import { computed } from 'vue'

import type { McpStatus } from '../../api/mcp'
import {
  MCP_CLIENT_TEMPLATES,
  type McpClientTemplate,
  type McpClientTemplateDef
} from '../../ui/mcpConfig'
import AppSelect from '../common/AppSelect.vue'
import McpHttpServiceRows from './McpHttpServiceRows.vue'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

const props = defineProps<{
  status: McpStatus | null
  template: McpClientTemplate
  templateInfo: McpClientTemplateDef
  windowsConfig: string
  httpConfig: string
  tokenText: string
  tokenVisible: boolean
  serviceBusy: boolean
  loading: boolean
}>()

const emit = defineEmits<{
  (e: 'update:template', value: McpClientTemplate): void
  (e: 'update:tokenVisible', value: boolean): void
  (e: 'toggle-service'): void
  (e: 'regenerate-address'): void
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
  <template v-if="desktop">
    <!-- ------------------------------ Windows / 桌面端 ------------------------------ -->
    <SettingGroup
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

    <SettingGroup
      title="局域网 MCP 服务（可选）"
      desc="不启用时，桌面端仍通过上面的 stdio 配置由客户端直接启动 autokit-mcp；需要让同一局域网内的其他设备通过 HTTP 调用时，可在此开启应用内服务。"
    >
      <McpHttpServiceRows
        :status="status"
        :http-config="httpConfig"
        :token-text="tokenText"
        :token-visible="tokenVisible"
        :service-busy="serviceBusy"
        :loading="loading"
        @update:token-visible="emit('update:tokenVisible', $event)"
        @toggle-service="emit('toggle-service')"
        @regenerate-address="emit('regenerate-address')"
        @regenerate-token="emit('regenerate-token')"
        @copy="(value, okText) => emit('copy', value, okText)"
      />
      <template #foot>
        局域网访问使用 Bearer Token 鉴权；Windows 首次开启时如弹出防火墙提示，请允许专用网络访问，否则其他设备会连接超时。
      </template>
    </SettingGroup>
  </template>

  <!-- ------------------------------ Android HTTP 服务 ------------------------------ -->
  <SettingGroup
    v-if="android"
    title="Android MCP 服务（HTTP）"
    desc="在应用内开启 MCP Streamable HTTP 服务，绑定固定端口并同时提供本机回环地址和局域网地址；重启应用或启停服务端口保持不变，只有点击「重新生成」才更换。同一局域网设备可通过局域网地址调用，是否允许写入由上方受控写入开关决定。"
  >
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="3.2" y="2.4" width="9.6" height="11.2" rx="2" fill="none" stroke="currentColor" stroke-width="1.35" />
        <path d="M5.4 6.4h5.2M5.4 8.8h3.4M10.3 10.6h.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
      </svg>
    </template>

    <McpHttpServiceRows
      :status="status"
      :http-config="httpConfig"
      :token-text="tokenText"
      :token-visible="tokenVisible"
      :service-busy="serviceBusy"
      :loading="loading"
      @update:token-visible="emit('update:tokenVisible', $event)"
      @toggle-service="emit('toggle-service')"
      @regenerate-token="emit('regenerate-token')"
      @copy="(value, okText) => emit('copy', value, okText)"
    />

    <template #foot>
      Android 端不出现 Windows 专属的数据模板 / 数据页工具；局域网调用需授予系统「附近的设备」本地网络权限，并在路由器 / 防火墙允许同网段访问。
    </template>
  </SettingGroup>
</template>

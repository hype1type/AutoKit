<script setup lang="ts">
/** 应用内 HTTP MCP 服务公共行：服务启停、本机/局域网地址、Token 与客户端配置。 */
import type { McpStatus } from '../../api/mcp'
import SettingRow from './SettingRow.vue'

defineProps<{
  status: McpStatus | null
  httpConfig: string
  tokenText: string
  tokenVisible: boolean
  serviceBusy: boolean
  loading: boolean
}>()

const emit = defineEmits<{
  (e: 'update:tokenVisible', value: boolean): void
  (e: 'toggle-service'): void
  (e: 'regenerate-address'): void
  (e: 'regenerate-token'): void
  (e: 'copy', value: string | null | undefined, okText: string): void
}>()
</script>

<template>
  <SettingRow
    label="MCP HTTP 服务"
    desc="服务仅在本应用运行期间有效；退出应用、系统回收或从最近任务划掉后都会停止，下次启动默认关闭。同一局域网设备可通过下方局域网地址调用。"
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
      {{ serviceBusy ? '处理中…' : status?.running ? '停止服务' : '启用服务' }}
    </button>
  </SettingRow>

  <SettingRow
    block
    label="服务地址"
    desc="端口固定保存在本机配置里，重启应用或启停服务都不会变化，只有点击「重新生成」才更换端口；本机地址供同一设备使用，局域网地址供同一 Wi-Fi / 以太网内的其他设备调用（局域网 IP 随网络环境变化）。"
  >
    <div class="mcp-stack mcp-addr-stack">
      <div class="mcp-inline">
        <span class="mcp-addr-tag">本机</span>
        <code class="mcp-path selectable">{{ status?.url || '启用后显示' }}</code>
        <button
          class="mcp-btn small"
          type="button"
          :disabled="!status?.url"
          @click="emit('copy', status?.url, '已复制本机服务地址')"
        >
          复制
        </button>
        <button
          class="mcp-btn small"
          type="button"
          :disabled="serviceBusy || loading || !status"
          @click="emit('regenerate-address')"
        >
          重新生成
        </button>
      </div>
      <div v-if="status?.lanUrl" class="mcp-inline">
        <span class="mcp-addr-tag">局域网</span>
        <code class="mcp-path selectable">{{ status.lanUrl }}</code>
        <button class="mcp-btn small" type="button" @click="emit('copy', status?.lanUrl, '已复制局域网服务地址')">
          复制
        </button>
      </div>
      <span v-else-if="status?.running" class="mcp-sub">未检测到局域网 IPv4 地址，请确认设备已连接 Wi-Fi / 以太网。</span>
      <span v-else class="mcp-sub">端口已固定；启用服务后同时提供本机回环地址和局域网地址。</span>
    </div>
  </SettingRow>

  <SettingRow
    block
    label="访问 Token"
    desc="客户端请求需要带 Authorization: Bearer <token>；Token 固定保存在本机配置里，重启或启停服务都不变，只有点击「重新生成」才更换并让旧 Token 立即失效。窄屏时省略显示，完整内容可点「复制」。"
  >
    <div class="mcp-inline wrap mcp-token-line">
      <code class="mcp-path selectable mcp-token" :title="status?.token || undefined">{{ tokenText }}</code>
      <button class="mcp-btn small" type="button" :disabled="!status?.token" @click="emit('update:tokenVisible', !tokenVisible)">
        {{ tokenVisible ? '隐藏' : '显示' }}
      </button>
      <button class="mcp-btn small" type="button" :disabled="!status?.token" @click="emit('copy', status?.token, '已复制访问 Token')">
        复制
      </button>
      <button class="mcp-btn small" type="button" :disabled="serviceBusy || loading || !status" @click="emit('regenerate-token')">
        {{ status?.token ? '重新生成' : '生成' }}
      </button>
    </div>
  </SettingRow>

  <SettingRow
    block
    label="HTTP 客户端配置 JSON"
    desc="合并到支持 Streamable HTTP 的 MCP 客户端配置中；优先使用局域网地址（未检测到时回退本机回环地址）。若客户端不支持 headers 字段，请按其文档配置 Bearer Token。"
  >
    <div class="mcp-code-wrap">
      <button
        class="mcp-btn small copy-abs"
        type="button"
        :disabled="!status?.running"
        @click="emit('copy', httpConfig, '已复制 HTTP MCP 配置')"
      >
        复制
      </button>
      <pre class="mcp-code selectable">{{ httpConfig }}</pre>
    </div>
  </SettingRow>
</template>

<script setup lang="ts">
/** 可用能力清单 + 自检诊断卡：按平台展示工具分组、自检项与近期日志。 */
import type { McpCheckResult, McpStatus, McpToolGroup } from '../../api/mcp'
import SettingGroup from './SettingGroup.vue'
import SettingRow from './SettingRow.vue'

function formatTool(group: McpToolGroup, name: string): string {
  const label = group.toolLabels?.[name]
  return label ? `${label}（${name}）` : name
}

function groupToolsDesc(group: McpToolGroup): string {
  if (group.tools.length) return group.tools.map((name) => formatTool(group, name)).join('、')
  return group.requiresWrite ? '在「MCP 接入状态」开启受控写入后可用' : '当前平台不提供这组工具'
}

defineProps<{
  status: McpStatus | null
  check: McpCheckResult | null
  checkBusy: boolean
  logs: string
  logsOpen: boolean
  logsLoading: boolean
}>()

const emit = defineEmits<{
  (e: 'refresh-check'): void
  (e: 'copy-diagnosis'): void
  (e: 'toggle-logs'): void
}>()
</script>

<template>
  <SettingGroup title="可用能力清单" desc="按平台和能力开关过滤后的工具分组；灰色分组表示当前平台不提供或受控写入未开启。">
    <template #icon>
      <svg viewBox="0 0 16 16">
        <rect x="2.4" y="2.6" width="4.6" height="4.6" rx="1" fill="none" stroke="currentColor" stroke-width="1.35" />
        <rect x="9" y="2.6" width="4.6" height="4.6" rx="1" fill="none" stroke="currentColor" stroke-width="1.35" />
        <rect x="2.4" y="8.8" width="4.6" height="4.6" rx="1" fill="none" stroke="currentColor" stroke-width="1.35" />
        <rect x="9" y="8.8" width="4.6" height="4.6" rx="1" fill="none" stroke="currentColor" stroke-width="1.35" />
      </svg>
    </template>

    <SettingRow
      v-for="group in status?.groups ?? []"
      :key="group.id"
      :label="group.label"
      :desc="groupToolsDesc(group)"
    >
      <template #tag>
        <span class="mcp-tag" :class="group.available ? 'ok' : 'muted'">
          {{ group.available ? `${group.tools.length} 个工具` : group.requiresWrite ? '未开启' : '当前平台不提供' }}
        </span>
      </template>
    </SettingRow>

    <SettingRow v-if="!status?.groups?.length" label="能力分组" desc="点击上方「检查环境」重新读取当前平台可用能力。">
      <span class="mcp-value">—</span>
    </SettingRow>
  </SettingGroup>

  <SettingGroup title="自检与诊断" desc="检查数据根、只读数据库、MCP 程序 / 服务与工具数量；出错时复制诊断信息便于排查。">
    <template #icon>
      <svg viewBox="0 0 16 16">
        <circle cx="8" cy="8" r="5.8" fill="none" stroke="currentColor" stroke-width="1.4" />
        <path d="M8 4.8v3.6l2.2 1.4" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </template>

    <SettingRow label="诊断项" :desc="`数据库文件：${status?.dbFile || '—'}`">
      <template #tag>
        <span class="mcp-tag" :class="check?.ok ? 'ok' : 'warn'">
          {{ check?.ok ? '全部通过' : '需处理' }}
        </span>
      </template>
      <span class="mcp-value">{{ check?.items?.length ?? 0 }} 项</span>
    </SettingRow>

    <div class="mcp-checks">
      <div v-for="item in check?.items ?? []" :key="item.id" class="mcp-check">
        <span class="dot" :class="item.ok ? 'ok' : 'bad'"></span>
        <div class="check-text">
          <b>{{ item.label }}</b>
          <span>{{ item.detail }}</span>
        </div>
      </div>
      <div v-if="!check?.items?.length" class="mcp-empty">还没有自检结果，点击下方「重新检查」。</div>
    </div>

    <div v-if="logsOpen" class="mcp-log-wrap">
      <pre class="mcp-code log selectable">{{ logsLoading ? '读取中…' : logs || '（没有日志）' }}</pre>
    </div>

    <template #foot>
      <div class="mcp-foot-actions">
        <button class="mcp-btn" type="button" :disabled="checkBusy" @click="emit('refresh-check')">
          {{ checkBusy ? '检查中…' : '重新检查' }}
        </button>
        <button class="mcp-btn" type="button" @click="emit('copy-diagnosis')">复制诊断信息</button>
        <button class="mcp-btn" type="button" @click="emit('toggle-logs')">
          {{ logsOpen ? '收起近期日志' : '查看近期日志' }}
        </button>
      </div>
    </template>
  </SettingGroup>
</template>

/** MCP 接入页的纯展示逻辑：客户端配置片段、Token 遮盖与诊断文本。 */

import type { McpCheckResult, McpStatus } from '../api/mcp'

export type McpClientTemplate = 'generic' | 'claude' | 'cursor'

export interface McpClientTemplateDef {
  id: McpClientTemplate
  label: string
  configFile: string
  hint: string
}

export const MCP_CLIENT_TEMPLATES: readonly McpClientTemplateDef[] = [
  {
    id: 'generic',
    label: '通用 MCP 客户端（mcpServers）',
    configFile: '客户端 MCP 配置文件',
    hint: '把配置合并到客户端的 mcpServers 字段；不同客户端文件名不同，以客户端文档为准。'
  },
  {
    id: 'claude',
    label: 'Claude Desktop',
    configFile: '%APPDATA%\\Claude\\claude_desktop_config.json',
    hint: '合并到 Claude Desktop 的配置文件中，保存后重启 Claude Desktop。'
  },
  {
    id: 'cursor',
    label: 'Cursor',
    configFile: '.cursor/mcp.json',
    hint: '项目级配置写到 .cursor/mcp.json；全局配置可放到用户目录的 Cursor MCP 配置。'
  }
]

export function mcpPlatformLabel(platform: McpStatus['platform'] | undefined): string {
  if (platform === 'android') return 'Android 平板端'
  if (platform === 'windows') return 'Windows 桌面端'
  return '桌面端'
}

export function templateDef(id: McpClientTemplate): McpClientTemplateDef {
  return MCP_CLIENT_TEMPLATES.find((item) => item.id === id) ?? MCP_CLIENT_TEMPLATES[0]
}

/** Windows / 桌面端：生成启动独立 stdio 程序的 mcpServers 配置。 */
export function buildWindowsMcpConfig(status: McpStatus | null | undefined): string {
  if (!status) return '{}'
  const command = status.binaryPath?.trim() || (status.platform === 'windows' ? 'autokit-mcp.exe' : 'autokit-mcp')
  const args = status.dataRoot?.trim() ? ['--data-root', status.dataRoot.trim()] : []
  return JSON.stringify(
    {
      mcpServers: {
        autokit: {
          command,
          args
        }
      }
    },
    null,
    2
  )
}

/** 生成连接应用内 Streamable HTTP 服务的配置片段。 */
export function buildHttpMcpConfig(
  url: string | null | undefined,
  token: string | null | undefined,
  serverKey = 'autokit'
): string {
  const endpoint = url?.trim() || 'http://127.0.0.1:<port>/mcp'
  const bearer = token?.trim() || '<启用服务后生成的 token>'
  return JSON.stringify(
    {
      mcpServers: {
        [serverKey]: {
          type: 'http',
          url: endpoint,
          headers: {
            Authorization: `Bearer ${bearer}`
          }
        }
      }
    },
    null,
    2
  )
}

/** Android：保留旧调用名，生成 loopback/局域网 Streamable HTTP 配置片段。 */
export function buildAndroidMcpConfig(url: string | null | undefined, token: string | null | undefined): string {
  return buildHttpMcpConfig(url, token, 'autokit-android')
}

export function maskToken(token: string | null | undefined): string {
  const value = token?.trim() ?? ''
  if (!value) return ''
  if (value.length <= 12) return '••••••••'
  return `${value.slice(0, 4)}••••••••${value.slice(-4)}`
}

export function buildMcpDiagnosis(
  status: McpStatus | null | undefined,
  check: McpCheckResult | null | undefined,
  logs: string | null | undefined
): string {
  const lines: string[] = []
  lines.push(`AutoKit MCP 诊断信息`)
  lines.push(`版本: ${status?.version ?? '—'}`)
  lines.push(`平台: ${mcpPlatformLabel(status?.platform)}`)
  lines.push(`访问模式: ${status?.writeEnabled ? '受控写入已开启' : '只读'}`)
  lines.push(`数据根: ${status?.dataRoot ?? '—'}`)
  lines.push(`数据库: ${status?.dbFile ?? '—'} (schema v${status?.schemaVersion ?? '—'})`)
  lines.push(`数据库只读检查: ${status?.dbReady ? '通过' : `失败 - ${status?.dbMessage ?? '未知原因'}`}`)
  lines.push(`MCP 程序: ${status?.binaryPath ?? '—'} (${status?.binaryExists ? '存在' : '不存在'})`)
  lines.push(`可用工具数: ${status?.toolCount ?? 0}`)
  lines.push(`MCP 服务: ${status?.running ? `运行中 ${status?.url ?? ''}` : '未启用'}`)
  lines.push(`局域网地址: ${status?.lanUrl ?? '—'}`)
  if (check?.items?.length) {
    lines.push('')
    lines.push('自检结果:')
    for (const item of check.items) {
      lines.push(`- [${item.ok ? '通过' : '失败'}] ${item.label}: ${item.detail}`)
    }
  }
  const tail = logs?.trim()
  if (tail) {
    lines.push('')
    lines.push('最近日志:')
    lines.push(tail.split('\n').slice(-80).join('\n'))
  }
  return lines.join('\n')
}

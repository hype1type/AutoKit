/** MCP 接入设置页接口（对应 carre-tauri 的 commands/mcp.rs）。 */

import { call } from './ipc'

export interface McpToolGroup {
  id: string
  label: string
  available: boolean
  requiresDataTools: boolean
  requiresWrite: boolean
  tools: string[]
  toolLabels: Record<string, string>
}

export interface McpStatus {
  platform: 'windows' | 'android' | 'other'
  readOnly: boolean
  writeEnabled: boolean
  version: string
  toolCount: number
  groups: McpToolGroup[]
  binaryPath: string | null
  binaryExists: boolean
  dataRoot: string
  dbFile: string
  bootstrapFile: string | null
  schemaVersion: number
  dbReady: boolean
  dbMessage: string | null
  running: boolean
  url: string | null
  lanUrl: string | null
  token: string | null
  port: number | null
}

export interface McpCheckItem {
  id: string
  label: string
  ok: boolean
  detail: string
}

export interface McpCheckResult {
  ok: boolean
  items: McpCheckItem[]
}

export const mcpStatus = () => call<McpStatus>('mcp_status')

export const mcpCheck = () => call<McpCheckResult>('mcp_check')

export const mcpStart = () => call<McpStatus>('mcp_start')

export const mcpStop = () => call<McpStatus>('mcp_stop')

export const mcpRegenerateAddress = () => call<McpStatus>('mcp_regenerate_address')

export const mcpRegenerateToken = () => call<McpStatus>('mcp_regenerate_token')

export const mcpSetWriteEnabled = (enabled: boolean) =>
  call<McpStatus>('mcp_set_write_enabled', { enabled })

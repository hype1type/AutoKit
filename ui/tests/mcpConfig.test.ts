import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import type { McpStatus } from '../src/api/mcp'
import {
  MCP_CLIENT_TEMPLATES,
  buildAndroidMcpConfig,
  buildHttpMcpConfig,
  buildMcpDiagnosis,
  buildWindowsMcpConfig,
  maskToken,
  mcpPlatformLabel,
  templateDef
} from '../src/ui/mcpConfig'

function status(overrides: Partial<McpStatus> = {}): McpStatus {
  return {
    platform: 'windows',
    readOnly: true,
    writeEnabled: false,
    version: '1.30.40',
    toolCount: 26,
    groups: [],
    binaryPath: 'C:\\AutoKit\\autokit-mcp.exe',
    binaryExists: true,
    dataRoot: 'C:\\AutoKitData',
    dbFile: 'C:\\AutoKitData\\carre\\data\\db\\autokit.db',
    bootstrapFile: 'C:\\Users\\u\\AppData\\Roaming\\com.carre.toolbox\\bootstrap.json',
    schemaVersion: 2,
    dbReady: true,
    dbMessage: null,
    running: false,
    url: null,
    lanUrl: null,
    token: null,
    port: null,
    ...overrides
  }
}

describe('MCP 接入页配置片段', () => {
  it('Windows 配置指向独立程序并显式带数据根', () => {
    const config = JSON.parse(buildWindowsMcpConfig(status()))
    expect(config.mcpServers.autokit.command).toBe('C:\\AutoKit\\autokit-mcp.exe')
    expect(config.mcpServers.autokit.args).toEqual(['--data-root', 'C:\\AutoKitData'])
  })

  it('Android 配置带 loopback 地址与 Bearer token', () => {
    const config = JSON.parse(
      buildAndroidMcpConfig('http://127.0.0.1:43123/mcp', 'abcd1234efgh5678')
    )
    expect(config.mcpServers['autokit-android'].type).toBe('http')
    expect(config.mcpServers['autokit-android'].url).toBe('http://127.0.0.1:43123/mcp')
    expect(config.mcpServers['autokit-android'].headers.Authorization).toBe(
      'Bearer abcd1234efgh5678'
    )
  })

  it('HTTP 配置支持局域网地址与自定义客户端键名', () => {
    const config = JSON.parse(
      buildHttpMcpConfig('http://192.168.1.20:43123/mcp', 'abcd1234efgh5678', 'autokit-http')
    )
    expect(config.mcpServers['autokit-http'].type).toBe('http')
    expect(config.mcpServers['autokit-http'].url).toBe('http://192.168.1.20:43123/mcp')
    expect(config.mcpServers['autokit-http'].headers.Authorization).toBe(
      'Bearer abcd1234efgh5678'
    )
  })

  it('token 遮盖保留首尾且不暴露全文', () => {
    const masked = maskToken('abcdefghijklmnopqrstuvwx')
    expect(masked).toContain('abcd')
    expect(masked).toContain('uvwx')
    expect(masked).not.toContain('efghijklmnop')
    expect(maskToken('short')).toBe('••••••••')
    expect(maskToken('')).toBe('')
  })

  it('客户端模板与平台标签有稳定文案', () => {
    expect(MCP_CLIENT_TEMPLATES.map((item) => item.id)).toEqual(['generic', 'claude', 'cursor'])
    expect(templateDef('claude').label).toBe('Claude Desktop')
    expect(mcpPlatformLabel('android')).toBe('Android 平板端')
    expect(mcpPlatformLabel('windows')).toBe('Windows 桌面端')
  })

  it('诊断信息包含关键状态与自检项', () => {
    const text = buildMcpDiagnosis(
      status({ dbReady: false, dbMessage: '数据库尚未初始化' }),
      { ok: false, items: [{ id: 'database', label: '数据库只读状态', ok: false, detail: '数据库尚未初始化' }] },
      'line1\nline2'
    )
    expect(text).toContain('只读')
    expect(text).toContain('数据库尚未初始化')
    expect(text).toContain('[失败] 数据库只读状态')
    expect(text).toContain('line1')
  })
})


describe('MCP 接入页静态守卫', () => {
  const files = ['McpPane.vue', 'McpAccessCard.vue', 'McpHttpServiceRows.vue', 'McpDiagnosticsCard.vue'].map((name) =>
    resolve(__dirname, `../src/components/settings/${name}`)
  )
  const viewPath = resolve(__dirname, '../src/views/SettingsView.vue')

  it('不使用 Android 原生 select，模板选择走 AppSelect', () => {
    for (const file of files) {
      const text = readFileSync(file, 'utf8')
      const template = text.replace(/<script\b[\s\S]*?<\/script>/gi, '')
      expect(template, file).not.toMatch(/<select\b/i)
    }
    expect(readFileSync(files[1], 'utf8')).toContain('<AppSelect')
  })

  it('设置视图注册了 MCP 页签内容区', () => {
    const view = readFileSync(viewPath, 'utf8')
    expect(view).toContain("import McpPane from '../components/settings/McpPane.vue'")
    expect(view).toContain("<McpPane v-else-if=\"tab === 'mcp'\" />")
  })
})

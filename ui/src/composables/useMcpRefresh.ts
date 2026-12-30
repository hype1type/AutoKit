/**
 * 订阅后端广播的 MCP 写入通知（`carre:mcp-changed`）。
 *
 * MCP 的受控写入可能是 Windows 独立进程 / 应用内 HTTP 服务提交的，后端监听通知文件后
 * 统一向所有窗口发事件。页面拿到事件后自行决定「无草稿就重读 / 有草稿就保留并提示」——
 * 有草稿时不能直接 reload，否则用户正在填的内容会被静默覆盖。
 */
import { onMounted, onUnmounted } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'

export interface McpChangedEvent {
  changeSetId?: string
  action?: 'applied' | 'undone' | string
  atMs?: number
  tool?: string
  /** harness / device / power / codebook / symbol / connector_library */
  scope?: string
  projectId?: string
  harnessId?: string
  summary?: string
}

/** 变更是否落在当前项目（全局数据或事件没带项目时按全局处理）。 */
export function mcpEventMatchesProject(event: McpChangedEvent, projectId: string): boolean {
  return !event.projectId || event.projectId === projectId
}

/** 变更是否落在当前项目 / 当前线束（非线束范围由调用方自己过滤 scope）。 */
export function mcpEventMatchesHarness(
  event: McpChangedEvent,
  projectId: string,
  harnessId: string
): boolean {
  if (event.projectId && event.projectId !== projectId) return false
  return !event.harnessId || event.harnessId === harnessId
}

export function useMcpRefresh(handler: (event: McpChangedEvent) => void): void {
  let unlisten: UnlistenFn | null = null
  let disposed = false
  onMounted(async () => {
    try {
      const { listen } = await import('@tauri-apps/api/event')
      const off = await listen<McpChangedEvent>('carre:mcp-changed', (event) => {
        handler(event.payload ?? {})
      })
      if (disposed) off()
      else unlisten = off
    } catch {
      // 非 Tauri 环境（单测 / 纯浏览器）没有事件总线，忽略即可。
    }
  })
  onUnmounted(() => {
    disposed = true
    unlisten?.()
    unlisten = null
  })
}

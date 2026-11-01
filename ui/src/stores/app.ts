/**
 * 全局 UI 状态。
 *
 * 只放「界面自己的事」（当前在哪个工具页、状态栏说什么、侧栏折叠没）。
 * 业务数据一律在 core 里，这里不缓存任何真源（迁移文档 §5.6）。
 */

import { defineStore } from 'pinia'

import { appInfo, openDataDir, ping, type AppInfo } from '../api/system'
import { errorText } from '../api/ipc'

export const useAppStore = defineStore('app', {
  state: () => ({
    /** 启动时从后端取一次的应用信息（标题/版本/数据目录）。 */
    info: null as AppInfo | null,
    /** 当前工具 id，见 views/registry.ts。 */
    activeTool: 'catalog',
    /** 状态栏那句话（成功/失败都走这里，跟旧版一致）。 */
    status: '就绪',
    statusKind: 'info' as 'info' | 'ok' | 'error',
    /** 深色主题。 */
    dark: false,
    /** 侧栏折叠态。 */
    sidebarMini: false,
    /** 后端连通（ping 通且 app_info 拿到）。 */
    ready: false
  }),
  actions: {
    async boot() {
      try {
        const pong = await ping()
        this.info = await appInfo()
        this.ready = pong === 'pong'
        this.setStatus(`已连接后端 · v${this.info.version}`, 'ok')
      } catch (err) {
        this.ready = false
        this.setStatus(`后端未就绪：${errorText(err)}`, 'error')
      }
    },
    setStatus(text: string, kind: 'info' | 'ok' | 'error' = 'info') {
      this.status = text
      this.statusKind = kind
    },
    fail(err: unknown, what: string) {
      this.setStatus(`${what}：${errorText(err)}`, 'error')
    },
    setTool(id: string) {
      this.activeTool = id
    },
    toggleDark() {
      this.dark = !this.dark
      document.documentElement.dataset.theme = this.dark ? 'dark' : ''
    },
    toggleSidebar() {
      this.sidebarMini = !this.sidebarMini
    },
    async openDataDir() {
      try {
        await openDataDir()
        this.setStatus('已在资源管理器中打开数据目录', 'ok')
      } catch (err) {
        this.fail(err, '打开数据目录失败')
      }
    }
  }
})

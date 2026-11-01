/**
 * 全局 UI 状态。
 *
 * 只放「界面自己的事」（当前在哪个工具页、状态栏说什么、侧栏折叠没）。
 * 业务数据一律在 core 里，这里不缓存任何真源（迁移文档 §5.6）。
 *
 * 与旧版的关系：`activeTool` / `catalogSplit` / `parserInputWidth` / `themeDark`
 * 都存在 core 的 `UiState`（config.json 的 ui 段）里，重启后原样回来。
 */

import { defineStore } from 'pinia'

import { appInfo, openDataDir, ping, type AppInfo } from '../api/system'
import { saveUi, uiState } from '../api/settings'
import { errorText } from '../api/ipc'
import { findTool, setPageTools } from '../views/registry'
import { listPages } from '../api/pages'

/** 这个 id 在这版里有没有对应的工具页。 */
function resolveTool(id: string): boolean {
  return Boolean(findTool(id))
}

export const useAppStore = defineStore('app', {
  state: () => ({
    /** 启动时从后端取一次的应用信息（标题/版本/数据目录）。 */
    info: null as AppInfo | null,
    /** 当前工具 id，见 views/registry.ts。 */
    activeTool: 'parser',
    /** 状态栏那句话（成功/失败都走这里，跟旧版一致）。 */
    status: '就绪',
    statusKind: 'info' as 'info' | 'ok' | 'error',
    /** 深色主题。 */
    dark: false,
    /** 侧栏折叠态。 */
    sidebarMini: false,
    /** 后端连通（ping 通且 app_info 拿到）。 */
    ready: false,
    /** 目录工具两栏比例（左栏占比）。 */
    catalogSplit: 0.34,
    /** 解析工具输入栏宽度（像素）。 */
    parserInputWidth: 420,
    /** 窗口置顶。 */
    topmost: false
  }),
  actions: {
    async boot() {
      try {
        const pong = await ping()
        this.info = await appInfo()
        this.ready = pong === 'pong'
        // 界面状态来自 core（config.json 的 ui 段）
        const ui = await uiState()
        // 数据页是扫目录得到的：必须先注册，否则「上次停在某个数据页」会认不出来
        await this.loadPageTools()
        // 上次停在一个这一版还没实现的工具页上时，回到解析页而不是空白页
        this.activeTool = resolveTool(ui.activeTool) ? ui.activeTool : 'parser'
        this.dark = ui.themeDark
        this.catalogSplit = ui.catalogSplit
        this.parserInputWidth = ui.parserInputWidth
        this.topmost = ui.windowTopmost
        document.documentElement.dataset.theme = this.dark ? 'dark' : ''
        this.setStatus(`已连接后端 · v${this.info.version}`, 'ok')
      } catch (err) {
        this.ready = false
        this.setStatus(`后端未就绪：${errorText(err)}`, 'error')
      }
    },
    async loadPageTools() {
      try {
        const pages = await listPages()
        setPageTools(
          pages.map((page) => ({
            name: page.name,
            title: page.title || page.name,
            icon: page.icon
          }))
        )
      } catch (err) {
        this.fail(err, '读取数据页失败')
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
      if (this.activeTool === id) return
      this.activeTool = id
      // 记到 core 里（下次启动回到这一页）；失败不影响使用
      void saveUi({ activeTool: id }).catch(() => undefined)
    },
    toggleDark() {
      this.dark = !this.dark
      document.documentElement.dataset.theme = this.dark ? 'dark' : ''
      void saveUi({ themeDark: this.dark }).catch((err) => this.fail(err, '保存主题失败'))
    },
    toggleSidebar() {
      this.sidebarMini = !this.sidebarMini
    },
    async toggleTopmost() {
      this.topmost = !this.topmost
      try {
        await saveUi({ windowTopmost: this.topmost })
      } catch (err) {
        this.fail(err, '保存置顶设置失败')
      }
    },
    async persistSplit(value: number) {
      this.catalogSplit = value
      try {
        await saveUi({ catalogSplit: value })
      } catch {
        /* 拖分隔条时不要为了一次保存失败打断操作 */
      }
    },
    async persistInputWidth(value: number) {
      this.parserInputWidth = value
      try {
        await saveUi({ parserInputWidth: value })
      } catch {
        /* 同上 */
      }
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

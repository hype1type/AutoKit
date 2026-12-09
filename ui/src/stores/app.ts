/**
 * 全局 UI 状态。
 *
 * 只放「界面自己的事」（当前在哪个工具页、状态栏说什么、侧栏折叠没、待跳转的意图）。
 * 业务数据一律在 core 里，这里不缓存任何真源（迁移文档 §5.6）。
 *
 * 与旧版的关系：`activeTool` / `catalogSplit` / `parserInputWidth` / `themeDark`
 * 都存在 core 的 `UiState`（config.json 的 ui 段）里，重启后原样回来。
 */

import { defineStore } from 'pinia'

import { appInfo, openDataDir, ping, type AppInfo } from '../api/system'
import { saveUi, setTopmost, uiState } from '../api/settings'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { setRegexSearch } from '../ui/query'
import { listPages } from '../api/pages'
import { errorText } from '../api/ipc'
import { findTool, setPageTools } from '../views/registry'
import { askLeave } from '../ui/leaveGuard'
import { nextSidebarMode, restoreSidebarMode, type SidebarMode } from '../ui/sidebarLayout'

/** 这个 id 在这版里有没有对应的工具页。 */
function resolveTool(id: string): boolean {
  return Boolean(findTool(id))
}

/** 跨工具跳转意图（全库搜索 / 目录跳转用）。 */
export interface NavIntent {
  tool: string
  /** 目录命中：要选中的编号 */
  code?: string
  /** 数据页命中：页面名 + 条目 id */
  pageName?: string
  entryId?: string
  /** 模板命中：模板文件名主干（数据页点模板名 → 模板页选中它） */
  template?: string
  /** 线束命中：要打开的那条线束 */
  harnessId?: string
  /** 线束命中：要选中的接插件（空 = 只打开线束，选第一个） */
  connector?: string
  /**
   * 反查页命中：要预先填进搜索框的关键词。
   *
   * 跨库搜索里导线 / 图纸 / 器件这三类没有「单条详情」，跳过去只能筛 —— 把关键词
   * 带过去，人才知道自己跳到了什么，而不是面对一页全量数据。
   */
  search?: string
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
    /**
     * 侧栏宽度档位（`full` / `mini` / `hidden`）。
     *
     * 三档而不是「折叠 bool」：电气那几页（回路图 / 线束表 / 电器库表）最吃横向
     * 空间，`mini` 仍占 56px。全隐藏是给它们用的，但恢复得靠左边缘把手或 Ctrl+\。
     */
    sidebarMode: 'full' as SidebarMode,
    /**
     * 数据页「条目栏」收起来了（只留一条窄边）。全局放这儿是因为切页会重建
     * `EntryList`，状态留在组件里每换一页就弹回来。
     * 不落盘：重启回到展开 —— 条目栏是默认要看的东西。
     */
    entryListMini: false,
    /**
     * 各工具页左侧「目录栏」收起来了（按工具 id 记：`harness` / `electric` / `index` …）。
     *
     * 和 `entryListMini` 分开：那个是数据页的条目栏（一份），这里是每个工具自己的一块
     * 目录（线束清单 / 电器件 / 图纸）。三处共用同一个键、各自记各自的，
     * 分开记是因为「查线束时收起」不代表「查电器件时也想收起」。
     */
    paneFolded: {} as Record<string, boolean>,
    /** 后端连通（ping 通且 app_info 拿到）。 */
    ready: false,
    /** 目录工具两栏比例（左栏占比）。 */
    catalogSplit: 0.34,
    /** 解析工具输入栏宽度（像素）。 */
    parserInputWidth: 420,
    /** 窗口置顶。 */
    topmost: false,
    /** 解析页输入栏是否展开（旧版 Ctrl+I 切换，存 ui.input_pane_visible）。 */
    inputPaneVisible: true,
    /** 待处理的跳转意图（目标视图 onMounted 时消费）。 */
    pendingNav: null as NavIntent | null
  }),
  getters: {
    /** 只留图标那一档（`Sidebar.vue` 用它切 `.mini` 样式）。 */
    sidebarMini: (state) => state.sidebarMode === 'mini'
  },
  actions: {
    async boot() {
      try {
        const pong = await ping()
        this.info = await appInfo()
        this.ready = pong === 'pong'
        // 搜索正则开关是界面偏好，启动就读一次，免得进设置页才生效
        void uiExtraGet<boolean>('searchRegex')
          .then((on) => setRegexSearch(on === true))
          .catch(() => undefined)
        // 侧栏档位也在这里读：`hidden` 会在 `restoreSidebarMode` 里降级成 `mini`，
        // 而且**不写回** —— 磁盘上留的是用户真正的选择，下次启动照旧降级一次。
        void uiExtraGet<Record<string, boolean>>('paneFolded')
          .then((map) => {
            // 只收布尔值：手工改坏的配置不该把某个目录卡成「永久收起」
            if (map && typeof map === 'object') {
              this.paneFolded = Object.fromEntries(
                Object.entries(map).filter(([, on]) => typeof on === 'boolean')
              )
            }
          })
          .catch(() => undefined)
        void uiExtraGet<string>('sidebarMode')
          .then((mode) => {
            this.sidebarMode = restoreSidebarMode(mode)
          })
          .catch(() => undefined)
        // 界面状态来自 core（config.json 的 ui 段）
        const ui = await uiState()
        // 数据页是扫目录得到的：必须先注册，否则「上次停在某个数据页」会认不出来
        await this.loadPageTools()
        // 上次停在一个这一版还没实现的工具页上时，回到解析页而不是空白页
        this.activeTool = resolveTool(ui.activeTool) ? ui.activeTool : 'parser'
        this.applyTheme(ui.themeDark)
        this.catalogSplit = ui.catalogSplit
        this.parserInputWidth = ui.parserInputWidth
        this.topmost = ui.windowTopmost
        this.inputPaneVisible = ui.inputPaneVisible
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
    /** 主题：同时切 CarRe 的 data-theme 与 Element Plus 的 .dark。 */
    applyTheme(dark: boolean) {
      this.dark = dark
      document.documentElement.dataset.theme = dark ? 'dark' : ''
      document.documentElement.classList.toggle('dark', dark)
    },
    /**
     * 真正切过去（不做任何询问）。只给下面两个入口用。
     */
    goTool(id: string) {
      if (this.activeTool === id) return
      this.activeTool = id
      // 记到 core 里（下次启动回到这一页）；失败不影响使用
      void saveUi({ activeTool: id }).catch(() => undefined)
    },
    /**
     * 切工具页。**这是唯一的导航入口**，所以「当前视图还有没保存的改动」在这里问一次
     * （见 `ui/leaveGuard.ts`）：视图被卸载后草稿就没了，用户点一下侧栏就无声丢改动。
     * 返回是否真的切了 —— 调用方一般不用管，但 `requestNav` 需要知道好清掉意图。
     */
    async setTool(id: string): Promise<boolean> {
      if (this.activeTool === id) return true
      if (!(await askLeave())) return false
      this.goTool(id)
      return true
    },
    /** 跨工具跳转：切工具 + 留下意图给目标视图（被拦住时意图不能留着）。 */
    async requestNav(intent: NavIntent): Promise<boolean> {
      if (this.activeTool !== intent.tool && !(await askLeave())) return false
      // 先落意图再切：目标视图的 onMounted 会立刻来取，等 setTool 回来再写就晚了
      this.pendingNav = intent
      this.goTool(intent.tool)
      return true
    },
    /** 目标视图取走意图（取不到返回 null）。 */
    consumeNav(tool: string): NavIntent | null {
      if (!this.pendingNav || this.pendingNav.tool !== tool) return null
      const intent = this.pendingNav
      this.pendingNav = null
      return intent
    },
    toggleDark() {
      this.applyTheme(!this.dark)
      void saveUi({ themeDark: this.dark }).catch((err) => this.fail(err, '保存主题失败'))
    },
    /**
     * 侧栏循环一档：展开 → 图标 → 隐藏 → 展开（按钮与 Ctrl+\ 共用）。
     *
     * 全隐藏时侧栏整栏不占位（`v-show`），恢复靠左边缘那条把手。
     */
    toggleSidebar() {
      void this.setSidebarMode(nextSidebarMode(this.sidebarMode))
    },
    /** 落盘到 `ui_extra`（前端界面状态，不走 `saveUi`：core 的 `UiState` 没有这一项）。 */
    async setSidebarMode(mode: SidebarMode) {
      this.sidebarMode = mode
      try {
        await uiExtraSet('sidebarMode', mode)
      } catch {
        /* 存盘失败不该让侧栏卡在切换中途 —— 本次照常生效，下次启动回默认 */
      }
    },
    /**
     * 某个工具页的目录栏收 / 展（Ctrl+B，各页自己注册）。
     *
     * 收起这件事只跟「当下在看什么」有关，所以不写 core 的 `UiState`，
     * 存 `ui_extra.paneFolded` —— 和侧栏档位一样属于前端界面状态。
     */
    togglePane(tool: string) {
      void this.setPaneFolded(tool, !this.paneFolded[tool])
    },
    async setPaneFolded(tool: string, folded: boolean) {
      this.paneFolded = { ...this.paneFolded, [tool]: folded }
      try {
        await uiExtraSet('paneFolded', this.paneFolded)
      } catch {
        /* 存盘失败不该让目录卡在切换中途 */
      }
    },
    /** 条目栏展开/收起（Ctrl+B）。 */
    toggleEntryList() {
      this.entryListMini = !this.entryListMini
    },
    /** 解析页输入栏展开/收起（Ctrl+I）。 */
    async toggleInputPane() {
      this.inputPaneVisible = !this.inputPaneVisible
      try {
        await saveUi({ inputPaneVisible: this.inputPaneVisible })
      } catch {
        /* 保存失败不影响本次切换 */
      }
    },
    async toggleTopmost() {
      const next = !this.topmost
      try {
        // 必须走 `set_topmost`：它既调 Tauri 的 `set_always_on_top`，也把值写进 config。
        // 以前这里只调了 `saveUi`，设置存下来了、窗口却没真的置顶（看着就是「置顶失效」）。
        await setTopmost(next)
        this.topmost = next
        this.setStatus(next ? '窗口已置顶（Ctrl+T 取消）' : '已取消置顶', 'ok')
      } catch (err) {
        this.fail(err, '切换置顶失败')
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
    async persistPickRatio(value: number) {
      try {
        await saveUi({ pickRatio: value })
      } catch {
        /* 拖边界时不要为一次保存失败打断操作 */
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

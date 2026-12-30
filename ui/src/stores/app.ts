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

import { appInfo, appReady, openDataDir, ping, type AppInfo } from '../api/system'
import { saveUi, setTopmost, uiState } from '../api/settings'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { setRegexSearch } from '../ui/query'
import { listPages } from '../api/pages'
import { licenseStatus, type LicenseView } from '../api/maintenance'
import { errorText } from '../api/ipc'
import {
  createProject as createProjectApi,
  deleteProject as deleteProjectApi,
  listProjects,
  saveProject as saveProjectApi,
  type ProjectRow
} from '../api/projects'
import { setHarnessProject } from '../api/harness'
import { capabilitiesOf, isAndroidClient, toolAllowed, waitForBackendReady } from '../ui/platform'
import { findTool, setPageTools } from '../views/registry'
import { askLeave } from '../ui/leaveGuard'
import { migratePaneFolded, normalizeToolId } from '../ui/legacyToolIds'
import { nextSidebarMode, restoreSidebarMode, type SidebarMode } from '../ui/sidebarLayout'
import { normalizeColorScheme, type ColorSchemeId } from '../ui/colorSchemes'
import { loadDomainColors } from '../ui/domainColors'
import {
  defaultFontSettings,
  fontZoomOf,
  normalizeFontSettings,
  parseFontPx,
  toolFontZoom,
  type FontSettings
} from '../ui/fontSize'

/** 上次选的项目存在 `ui_extra` 的这个键里（纯界面状态，不进 core 的 config）。 */
const PROJECT_KEY = 'harnessProject'

/** 这个 id 在这版、这个平台上有没有对应的工具页。 */
function resolveTool(id: string, caps: ReturnType<typeof capabilitiesOf>): boolean {
  return Boolean(findTool(id, caps))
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
   * 目标页签：
   * - 线束清单：`pins` / `link` / `bom` / `progress` / `tree` 等；
   * - 节点模块：`topology`（拓扑节点）或 `splices`（并接点）；
   * - 导线模块：`logical`（显式逻辑导线）或 `wires` / `groups`（物理导线分区；旧 `splices` 会转发到节点模块）。
   */
  tab?: string
  /** 导线模块物理导线页命中：要定位的导线 id */
  wireId?: string
  /** 器件页命中：要选中的器件 id */
  deviceId?: string
  /** 电源分配页命中：要定位 / 过滤的配电盒 id */
  boxId?: string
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
    /**
     * 离线注册状态。`licenseLoaded` 为 false（启动读取中）时按「还不知道」处理，
     * 不闪只读条；读失败时 `license` 保持 null，按未注册只读。
     */
    license: null as LicenseView | null,
    licenseLoaded: false,
    /** 当前工具 id，见 views/registry.ts。 */
    activeTool: 'parser',
    /** 状态栏那句话（成功/失败都走这里，跟旧版一致）。 */
    status: '就绪',
    statusKind: 'info' as 'info' | 'ok' | 'error',
    /** 深色主题。 */
    dark: false,
    /** 配色方案（blue / teal / purple / amber / green / slate），与 core 的 ui.color_scheme 同步。 */
    colorScheme: 'blue' as ColorSchemeId,
    /**
     * 字体大小：全局默认字号 + 按页面覆盖（存 ui_extra.fontSizes）。
     * 各页面按换算后的缩放比展示，默认 13px 与当前界面完全一致。
     */
    fontSettings: defaultFontSettings() as FontSettings,
    /**
     * 侧栏宽度档位（`full` / `mini` / `hidden`）。
     *
     * 三档而不是「折叠 bool」：电气那几页（回路图 / 线束表 / 接插件库表）最吃横向
     * 空间，`mini` 仍占 56px。全隐藏是给它们用的，但恢复得靠左边缘把手或 Ctrl+\。
     */
    sidebarMode: 'full' as SidebarMode,
    /**
     * 右侧「数据工具台」是否展开（默认展开，收起后留 46px 竖条）。
     *
     * 数据模板、自建工具页和分组管理都从主侧栏搬到这里了，所以它不再是某个工具页
     * 的局部面板，而是全局外壳的一部分 —— 状态放在 store，切页不会弹回。
     * 落盘到 `ui_extra`，重启保留用户的选择。
     */
    dataBenchOpen: true,
    /**
     * 数据页「条目栏」收起来了（只留一条窄边）。全局放这儿是因为切页会重建
     * `EntryList`，状态留在组件里每换一页就弹回来。
     * 不落盘：重启回到展开 —— 条目栏是默认要看的东西。
     */
    entryListMini: false,
    /**
     * 画板全屏：把画布铺满整屏（平板端看原理图 / 线束图用）。
     * 为 true 时外壳隐藏侧栏、标题栏、状态栏，图纸页也收起自己的页头；只留画板工具栏上的「退出全屏」。
     * 不落盘：切页 / 退出页面时自动收起，避免下次进软件看不见导航。
     */
    boardFullscreen: false,
    /**
     * 各工具页左侧「目录栏」收起来了（按工具 id 记：`harness` / `connector_library` / `index` …）。
     *
     * 和 `entryListMini` 分开：那个是数据页的条目栏（一份），这里是每个工具自己的一块
     * 目录（线束清单 / 接插件物料 / 图纸）。三处共用同一个键、各自记各自的，
     * 分开记是因为「查线束时收起」不代表「查接插件物料时也想收起」。
     */
    paneFolded: {} as Record<string, boolean>,
    /** 后端连通（ping 通且 app_info 拿到）。 */
    ready: false,
    /** 启动流程（含等待 AppState 就绪）是否已经走完；false 时不挂载工具页，避免抢跑调命令。 */
    booted: false,
    /** 目录工具两栏比例（左栏占比）。 */
    catalogSplit: 0.34,
    /** 解析工具输入栏宽度（像素）。 */
    parserInputWidth: 420,
    /** 窗口置顶。 */
    topmost: false,
    /** 启动时窗口跟随鼠标所在的显示器（多屏用户：开在眼前那块屏）。 */
    followCursor: true,
    /** 解析页输入栏是否展开（旧版 Ctrl+I 切换，存 ui.input_pane_visible）。 */
    inputPaneVisible: true,
    /** 待处理的跳转意图（目标视图 onMounted 时消费）。 */
    pendingNav: null as NavIntent | null,
    /**
     * 电气数据的项目上下文。
     *
     * **一切电气数据都挂在项目下**（线束 / 器件 / 电源分配），项目之间物理隔离
     * （各占一个目录）。所以这里不是「筛选条件」，是「现在打开的是哪一套数据」：
     * 换项目等于换整个库，视图必须重挂（`App.vue` 的组件 key 里带 `projectId`）。
     *
     * 没有项目时这几个 id 是空串，电气页进不去 —— 空值分支不散在每处过滤里，
     * 只在「能不能进」这一处判断。
     */
    projects: [] as ProjectRow[],
    /** 启动检查出来的数据问题（线束 id 跨项目重复之类）。 */
    projectProblems: [] as string[],
    /** 当前项目 id（`p-0001`）。空 = 还没选。 */
    projectId: '',
    /** 项目清单读出来了没有（空清单也读完了 —— 空态要等这个才画）。 */
    projectsLoaded: false
  }),
  getters: {
    /** 当前平台能力（Android 无数据工具/多窗口、桌面专属能力关闭等）。 */
    capabilities(state) {
      return capabilitiesOf(state.info)
    },
    /** 当前页面内容区的字号缩放比（设置页固定 1，因为字就在这一页调）。 */
    contentZoom(state): number {
      return toolFontZoom(state.fontSettings, state.activeTool)
    },
    /** 右侧数据工具台的缩放比（按 `bench` 这一项配置）。 */
    benchZoom(state): number {
      return fontZoomOf(state.fontSettings, 'bench')
    },
    /** 数据页中间条目纸面的绝对缩放比。 */
    pageEntryZoom(state): number {
      return fontZoomOf(state.fontSettings, 'page-entry')
    },
    /** 已乘过页面 `page` 缩放后，中间条目纸面还要补乘的相对比例。 */
    pageEntryScale(state): number {
      const base = fontZoomOf(state.fontSettings, 'page')
      const target = fontZoomOf(state.fontSettings, 'page-entry')
      return base > 0 ? Math.round((target / base) * 10000) / 10000 : 1
    },
    /** 数据模板整体缩放比（顶栏 / 清单 / 画布外壳）。 */
    templateZoom(state): number {
      return fontZoomOf(state.fontSettings, 'template')
    },
    /** 数据模板中间字段纸面的绝对缩放比（弹窗预览也用它，弹窗 teleport 到 body 不继承页面缩放）。 */
    templatePreviewZoom(state): number {
      return fontZoomOf(state.fontSettings, 'template-preview')
    },
    /** 右栏字段属性检查器的绝对缩放比。 */
    templateInspectorZoom(state): number {
      return fontZoomOf(state.fontSettings, 'template-inspector')
    },
    /** 已乘过页面 `template` 缩放后，中间纸面还要补乘的相对比例。 */
    templatePreviewScale(state): number {
      const base = fontZoomOf(state.fontSettings, 'template')
      const target = fontZoomOf(state.fontSettings, 'template-preview')
      return base > 0 ? Math.round((target / base) * 10000) / 10000 : 1
    },
    /** 右栏字段属性还要补乘的相对比例。 */
    templateInspectorScale(state): number {
      const base = fontZoomOf(state.fontSettings, 'template')
      const target = fontZoomOf(state.fontSettings, 'template-inspector')
      return base > 0 ? Math.round((target / base) * 10000) / 10000 : 1
    },
    /** 只留图标那一档（`Sidebar.vue` 用它切 `.mini` 样式）。 */
    sidebarMini: (state) => state.sidebarMode === 'mini',
    /** 当前项目那一行（没有就是 undefined）。 */
    project: (state) => state.projects.find((item) => item.id === state.projectId),
    /** 注册码校验不通过：所有界面只读，不能修改数据。 */
    readOnly: (state) => state.licenseLoaded && !state.license?.ok
  },
  actions: {
    async boot() {
      try {
        // Android 冷启动时 WebView 可能早于 Rust setup 完成：先等 AppState 注册好，
        // 否则解析页一挂载就会调 parser_config 并拿到 “state not managed”。
        await waitForBackendReady(() => appReady())
        const pong = await ping()
        this.info = await appInfo()
        this.ready = pong === 'pong'
        await this.loadLicense()
        // 搜索正则开关是界面偏好，启动就读一次，免得进设置页才生效
        void uiExtraGet<boolean>('searchRegex')
          .then((on) => setRegexSearch(on === true))
          .catch(() => undefined)
        // 侧栏档位也在这里读：`hidden` 会在 `restoreSidebarMode` 里降级成 `mini`，
        // 而且**不写回** —— 磁盘上留的是用户真正的选择，下次启动照旧降级一次。
        void uiExtraGet<Record<string, boolean>>('paneFolded')
          .then((map) => {
            // 只收布尔值：手工改坏的配置不该把某个目录卡成「永久收起」
            const stored =
              map && typeof map === 'object'
                ? Object.fromEntries(
                    Object.entries(map).filter(([, on]) => typeof on === 'boolean')
                  )
                : {}
            // Android 平板：线束清单和接插件目录默认收成窄轨，把宽度让给孔位表。
            // 每次启动都从窄轨开始，用户点开后再临时展开，不把主屏挤成窄条。
            const androidDefault: Record<string, boolean> = isAndroidClient()
              ? { harness: true, 'harness.connector': true }
              : {}
            this.paneFolded = { ...migratePaneFolded(stored), ...androidDefault }
          })
          .catch(() => undefined)
        void uiExtraGet<string>('sidebarMode')
          .then((mode) => {
            // Android 平板默认只留图标窄轨：展开态是覆盖式抽屉，不能一启动就把
            // 主内容压成一条缝。桌面端仍按用户上次选择恢复。
            this.sidebarMode = isAndroidClient() ? 'mini' : restoreSidebarMode(mode)
          })
          .catch(() => undefined)
        const caps = this.capabilities
        if (!caps.dataTools) this.dataBenchOpen = false
        void uiExtraGet<boolean>('dataBenchOpen')
          .then((open) => {
            if (caps.dataTools && typeof open === 'boolean') this.dataBenchOpen = open
          })
          .catch(() => undefined)
        // 字体大小要在页面挂载前读回来，否则会先按 13px 画一帧再跳一下
        await this.loadFontSettings()
        // 线束领域颜色是全局图纸偏好：启动就读一次，打开线束表 / 图纸时直接生效
        void loadDomainColors().catch(() => undefined)
        // 界面状态来自 core（config.json 的 ui 段）
        const ui = await uiState()
        // 数据页是扫目录得到的：必须先注册，否则「上次停在某个数据页」会认不出来
        await this.loadPageTools()
        // 项目是电气模块的入口：读不到（后端还没就绪）时留空，之后由标题栏手动点一次
        await this.loadProjects()
        // 上次停在一个这一版还没实现的工具页上时，回到解析页而不是空白页
        const lastTool = normalizeToolId(ui.activeTool)
        this.activeTool = resolveTool(lastTool, this.capabilities) ? lastTool : 'parser'
        this.applyTheme(ui.themeDark)
        this.applyColorScheme(ui.colorScheme)
        this.catalogSplit = ui.catalogSplit
        this.parserInputWidth = ui.parserInputWidth
        this.topmost = ui.windowTopmost
        this.followCursor = ui.followCursor
        this.inputPaneVisible = ui.inputPaneVisible
        this.setStatus(`已连接后端 · v${this.info.version}`, 'ok')
      } catch (err) {
        this.ready = false
        this.setStatus(`后端未就绪：${errorText(err)}`, 'error')
      } finally {
        this.booted = true
      }
    },
    /**
     * 读一次注册状态。读不到按未注册处理（宁可按只读锁住，也不放开写）。
     * 不在这里改状态栏：启动流程后面有统一提示。
     */
    async loadLicense() {
      try {
        this.license = await licenseStatus()
      } catch {
        this.license = null
      } finally {
        this.licenseLoaded = true
      }
    },
    /** 设置页保存注册码后同步全局：成功的话整站立即解除只读。 */
    applyLicense(view: LicenseView) {
      this.license = view
      this.licenseLoaded = true
    },
    async loadPageTools() {
      if (!this.capabilities.dataTools) {
        setPageTools([])
        return
      }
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

    async loadFontSettings() {
      try {
        const raw = await uiExtraGet<FontSettings>('fontSizes')
        this.fontSettings = normalizeFontSettings(raw)
      } catch {
        this.fontSettings = defaultFontSettings()
      }
    },
    /** 统一落盘入口：失败回滚到改之前的字号，避免界面与磁盘不一致。 */
    async saveFontSettings(next: FontSettings) {
      const previous = this.fontSettings
      this.fontSettings = next
      try {
        await uiExtraSet('fontSizes', next)
      } catch (err) {
        this.fontSettings = previous
        this.fail(err, '保存字号设置失败')
      }
    },
    async setDefaultFontSize(px: number) {
      const value = parseFontPx(px)
      if (value === null || value === this.fontSettings.default) return
      await this.saveFontSettings({ ...this.fontSettings, default: value })
    },
    /** 传 null = 这一页恢复「跟随默认」。 */
    async setPageFontSize(pageKey: string, px: number | null) {
      const pages = { ...this.fontSettings.pages }
      if (px === null) {
        if (!(pageKey in pages)) return
        delete pages[pageKey]
      } else {
        const value = parseFontPx(px)
        if (value === null || pages[pageKey] === value) return
        pages[pageKey] = value
      }
      await this.saveFontSettings({ ...this.fontSettings, pages })
    },
    async resetFontSizes() {
      const next = defaultFontSettings()
      if (
        this.fontSettings.default === next.default &&
        Object.keys(this.fontSettings.pages).length === 0
      ) {
        return
      }
      await this.saveFontSettings(next)
    },

    // ---- 项目（电气模块的隔离单位） ----

    /**
     * 读项目清单，并恢复上次选的那个。
     *
     * 恢复规则：上次那个还在就用它；不在了（被删了 / 从别的机器拷来的配置）
     * 退回第一个；一个项目都没有就是空串 —— 电气页这时显示空态，而不是一页空表格。
     * 不自动建项目：`P01 是什么`只有人知道。
     */
    async loadProjects() {
      try {
        const doc = await listProjects()
        this.projects = doc.projects
        this.projectProblems = doc.problems
        const remembered = await uiExtraGet<string>(PROJECT_KEY).catch(() => '')
        const known =
          typeof remembered === 'string' && doc.projects.some((item) => item.id === remembered)
        this.applyProject(known ? (remembered as string) : (doc.projects[0]?.id ?? ''))
      } catch (err) {
        this.fail(err, '读取项目清单失败')
      } finally {
        this.projectsLoaded = true
      }
    },

    /**
     * 落一个项目上下文（不询问、不写盘）。
     *
     * `setHarnessProject` 必须跟着一起改：它是 `api/harness.ts` 注入 `project`
     * 参数的唯一来源，漏掉就会出现「界面显示 B、请求写进 A」。
     */
    applyProject(id: string) {
      this.projectId = id
      setHarnessProject(id)
    },

    /**
     * 切项目。**先问当前视图能不能走** —— 和切工具页同一套守卫
     * （`ui/leaveGuard.ts`）：草稿没存时切项目，等于把 A 的改动丢掉再换成 B 的数据。
     *
     * 返回是否真的切了。
     */
    async pickProject(id: string): Promise<boolean> {
      if (id === this.projectId) return true
      if (!(await askLeave())) return false
      this.applyProject(id)
      void uiExtraSet(PROJECT_KEY, id).catch(() => undefined)
      return true
    },

    /**
     * 建项目（`from` 非空 = 派生），建完自动切过去。
     *
     * 失败时抛出去让调用方提示：这是「用户点了一个按钮」的动作，
     * 只写状态栏太轻，人根本不会去看。
     */
    async createProject(code: string, name: string, note = '', from = ''): Promise<ProjectRow | null> {
      // 建完会自动切过去；先过离开守卫，避免项目已经建好却又因未保存草稿被留在原项目
      if (!(await askLeave())) return null
      const before = new Set(this.projects.map((item) => item.id))
      const doc = await createProjectApi(code, name, note, from)
      this.projects = doc.projects
      this.projectProblems = doc.problems
      const created = doc.projects.find((item) => !before.has(item.id)) ?? null
      if (created) {
        this.applyProject(created.id)
        void uiExtraSet(PROJECT_KEY, created.id).catch(() => undefined)
      }
      return created
    },

    /** 改代号 / 名称 / 备注。 */
    async saveProject(row: ProjectRow): Promise<void> {
      const doc = await saveProjectApi(row)
      this.projects = doc.projects
      this.projectProblems = doc.problems
    },

    /**
     * 删项目（目录进回收站）。删的是当前项目时，切到剩下的第一个；
     * 一个都不剩就回到空态。
     */
    async deleteProject(id: string): Promise<boolean> {
      if (id === this.projectId && !(await askLeave())) return false
      const index = this.projects.findIndex((item) => item.id === id)
      const doc = await deleteProjectApi(id)
      this.projects = doc.projects
      this.projectProblems = doc.problems
      if (id === this.projectId) {
        // 删当前项目时停在原位置（删末尾则退到前一个），不要每次都跳回清单第一项
        const nextIndex = index >= 0 ? Math.min(index, doc.projects.length - 1) : 0
        const next = doc.projects[nextIndex]?.id ?? ''
        this.applyProject(next)
        void uiExtraSet(PROJECT_KEY, next).catch(() => undefined)
      }
      return true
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
    /** 配色方案：根上写 `data-scheme`，令牌表按它切整套强调色（见 styles/tokens.css）。 */
    applyColorScheme(id: string) {
      this.colorScheme = normalizeColorScheme(id)
      document.documentElement.dataset.scheme = this.colorScheme
    },
    /**
     * 真正切过去（不做任何询问）。只给下面两个入口用。
     */
    goTool(id: string) {
      if (this.activeTool === id || !toolAllowed(id, this.capabilities)) return
      // 切页一定先退出画板全屏：别的页面没有「退出全屏」按钮，留着就找不到导航了
      this.boardFullscreen = false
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
    /** 右侧数据工具台展开 / 收起：落盘到 `ui_extra`，失败不拦住本次切换。 */
    toggleDataBench() {
      void this.setDataBenchOpen(!this.dataBenchOpen)
    },
    async setDataBenchOpen(open: boolean) {
      this.dataBenchOpen = open
      try {
        await uiExtraSet('dataBenchOpen', open)
      } catch {
        /* 存盘失败本次照常生效，下次启动回默认展开 */
      }
    },
    /** 条目栏展开/收起（Ctrl+B）。 */
    toggleEntryList() {
      this.entryListMini = !this.entryListMini
    },
    /** 画板全屏开关（外壳据此隐藏侧栏 / 标题栏 / 状态栏）。 */
    setBoardFullscreen(value: boolean) {
      if (this.boardFullscreen === value) return
      this.boardFullscreen = value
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
    /**
     * 跟着鼠标屏幕走：只改下一次启动的行为，当前窗口不动。
     *
     * 当场把窗口搬走反而是错的 —— 用户点这个开关时正在看设置页，
     * 窗口突然跳到另一块屏上，等于把人正在看的界面抽走。
     */
    async toggleFollowCursor() {
      const next = !this.followCursor
      this.followCursor = next
      try {
        await saveUi({ followCursor: next })
        this.setStatus(next ? '下次启动会开在鼠标所在那块屏' : '下次启动记住上次位置', 'ok')
      } catch (err) {
        this.followCursor = !next
        this.fail(err, '保存窗口跟随设置失败')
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


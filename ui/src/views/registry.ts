/**
 * 工具页注册表。
 *
 * 与旧 gpui 版侧栏一一对应：
 *  - 汽车标准件：标准件解析 / 编号查询 / 标准件目录 / 资料进度 / 接插件解析
 *  - 数据工具：数据模板 + 用户自建的「工具页」（扫 carre/data/pages/*.json 得到，
 *    加一页不用改代码 —— 这就是为什么工具页是运行时注册的 `pageTools`）
 *
 * 路由是「纯状态切换」，不引 vue-router（少一个依赖）。
 */

import { defineAsyncComponent, ref, type Component } from 'vue'

import type { PlatformCapabilities } from '../api/system'
import { desktopCapabilities, toolAllowed } from '../ui/platform'
import { GROUP_ELEC_ID, GROUP_PARTS_ID } from '../ui/sidebarLayout'

export interface ToolDef {
  /** 与 core 里 tools::TOOL_* 一致的 id（数据页是 `page:<名字>`）。 */
  id: string
  title: string
  /** 折叠侧栏时显示的单字图标。 */
  icon: string
  /** 所属一级目录。 */
  group: string
  component: Component
  /** 传给组件的额外 props（数据页要告诉 PageView 是哪一页）。 */
  props?: Record<string, unknown>
  /** 放侧栏最下面（设置 / 回收站这类全局入口），不混在工具分组里。 */
  bottom?: boolean
  /**
   * 这一页要有项目才能进（线束 / 图纸 / 反查 / 电源接地）。
   *
   * 电气数据挂在项目下、项目之间物理隔离，所以「没有项目」不是空表格，
   * 而是「还没打开任何一套数据」—— 这时侧栏灰掉、主区显示引导。
   * 接插件库 / 接插件解析不标：它们查的是采购件（护套、端子），跨项目共用。
   */
  needsProject?: boolean
}

/** 内置组的成员（顺序固定，不参与拖动 —— 它们是程序本体）。 */
export interface BuiltinGroup {
  id: string
  title: string
  tools: ToolDef[]
}

export const GROUP_PARTS = '汽车标准件'
export const GROUP_ELEC = '电气'
export const GROUP_DATA = '数据工具'

const PageView = defineAsyncComponent(() => import('./PageView.vue'))

/** 内置的「汽车标准件」工具（写死在这里是对的 —— 它们是程序本体）。 */
const builtinTools: ToolDef[] = [
  {
    id: 'parser',
    title: '标准件解析',
    icon: '析',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('./ParserView.vue'))
  },
  {
    id: 'quicklook',
    title: '编号查询',
    icon: '查',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('./QuickLookView.vue'))
  },
  {
    id: 'catalog',
    title: '标准件目录',
    icon: '目',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('./CatalogView.vue'))
  },
  {
    id: 'coverage',
    // 这个页面现在不只挂图进度：还有「校核文件」的管理入口，所以叫资料进度
    title: '资料进度',
    icon: '料',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('./CoverageView.vue'))
  },
  {
    // 接插件不属于「标准件」目录体系（它是厂商件 + 行业编号），所以单独一页：
    // 规则现在只有 DJ 一套，AMP / 其他在界面上占位、结果里明说没做。
    id: 'connector',
    title: '接插件解析',
    icon: '接',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('./ConnectorView.vue'))
  },

  {
    // 端子代号查询：按公司（代号表）检索代号 → 功能名。**不挂在线束页里** ——
    // 它是「画图时随手查一下」的工具，不该先打开一条线束才能查（和接插件解析同理）。
    id: 'terminal',
    title: '端子查询',
    icon: '端',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('./TerminalView.vue'))
  },

  {
    // 线束是「数据域」不是「工具」：接插件/孔位 / 连接 / 物料 / 完成度 / 走向都围绕同一条线束，
    // 仍做成同一个主入口里的分区；并接点迁到「节点」模块，导线 / 线组与显式逻辑导线放到「导线」模块。
    id: 'harness',
    // 数据挂在项目下：没有项目时这页进不去（`needsProject`）
    needsProject: true,
    title: '线束清单',
    icon: '束',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./HarnessView.vue'))
  },
  {
    // 节点：统一入口、不合并存储 ——
    // 拓扑节点（分支点 / 过孔 / 固定点）走走向树；并接点走导线文档的 splices；
    // 接插件节点留在「线束清单」，搭铁点留在「电源接地」，图纸出线口不进入节点表。
    id: 'nodes',
    needsProject: true,
    title: '节点',
    icon: '点',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./NodeView.vue'))
  },
  {
    // 导线：统一出入口，两个页签分属两套模型 ——
    // 物理导线挂单条线束（原线束清单里的导线 / 线组；并接点已迁到节点模块），
    // 显式逻辑导线是项目级器件端口连接；只统一入口，不合并存储。
    id: 'wires',
    // 数据挂在项目下：没有项目时这页进不去（`needsProject`）
    needsProject: true,
    title: '导线',
    icon: '线',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./WireView.vue'))
  },
  {
    // 图纸（原回路图）：原理图 / 线束图 / 出图 三块工作台，**只读**。
    // 放在线束清单 / 导线后面：线束清单管接插件、孔位、连接与物料，节点模块管走向与并接点，导线模块管导线数据，
    // 图从这里统一看、统一导出；画一张图要占满整屏，不放线束详情里挤。
    id: 'schematic',
    // 数据挂在项目下：没有项目时这页进不去（`needsProject`）
    needsProject: true,
    title: '图纸',
    icon: '纸',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./SchematicView.vue'))
  },
  {
    // 器件是项目级、跨线束的实体：一个 ECU 的多个插头可能分属几条线束，
    // 所以不挂在线束详情里，单独一页管理。
    id: 'devices',
    needsProject: true,
    title: '器件',
    icon: '器',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./DeviceView.vue'))
  },
  {
    // 端子 / 护套 / 防水栓 / 盲堵。**独立于标准件目录**：边界是「厂家件」vs「国标件」，
    // 混在一起会出现两边都建同一条的情况。
    id: 'connector_library',
    title: '接插件库',
    icon: '电',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./ConnectorLibraryView.vue'))
  },
  {
    // 原理图符号库：内置 GB/T 4728 摘编 + 用户绘制的自定义符号（存 data/symbol_library.json）。
    // 跨项目共用（和接插件库一样），不标 needsProject。
    id: 'symbols',
    title: '符号库',
    icon: '符',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./SymbolLibraryView.vue'))
  },
  {
    // 反查：图号 → 谁画的、编号 → 哪张图第几页。**唯一一页要一次看全部线束** ——
    // 放线束详情里做不成，它的每个分区都只围着一束。
    id: 'index',
    // 数据挂在项目下：没有项目时这页进不去（`needsProject`）
    needsProject: true,
    title: '反查',
    icon: '图',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./IndexView.vue'))
  },

  {
    // 电源分配 / 接地：**唯一一页要一次看全部线束的另一半**（保险丝是整车的，
    // 搭铁螺柱被几条线束共用）。放线束详情里做不成 —— 详情每个分区只围着一束。
    id: 'power',
    // 数据挂在项目下：没有项目时这页进不去（`needsProject`）
    needsProject: true,
    title: '电源接地',
    icon: '电',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./PowerView.vue'))
  },

  {
    // 规则中心：编号规则预览 + 跨线束 ERC 问题中心。只读当前项目全部线束。
    id: 'rules',
    needsProject: true,
    title: '规则中心',
    icon: '规',
    group: GROUP_ELEC,
    component: defineAsyncComponent(() => import('./RuleCenterView.vue'))
  },
  {
    id: 'template',
    title: '数据模板',
    icon: '模',
    group: GROUP_DATA,
    component: defineAsyncComponent(() => import('./TemplateView.vue'))
  },
  {
    id: 'settings',
    title: '设置',
    icon: '设',
    group: GROUP_DATA,
    bottom: true,
    component: defineAsyncComponent(() => import('./SettingsView.vue'))
  },
  {
    // 全局回收站（图片 / 页面 / 模板 / 条目）—— 以前塞在标准件目录的弹窗里，
    // 但它是全库的东西，放侧栏当独立工具页更好找。
    id: 'recycle',
    title: '回收站',
    icon: '收',
    group: GROUP_DATA,
    bottom: true,
    component: defineAsyncComponent(() => import('./RecycleView.vue'))
  }
]

/** 运行时注册的数据页（扫 `carre/data/pages/*.json`），由右侧数据工具台展示。 */
export const pageTools = ref<ToolDef[]>([])

export const PAGE_PREFIX = 'page:'

export function setPageTools(
  pages: { name: string; title: string; icon: string }[]
): void {
  pageTools.value = pages.map((page) => ({
    id: `${PAGE_PREFIX}${page.name}`,
    title: page.title,
    icon: page.icon?.trim() || page.title.slice(0, 1) || '页',
    group: GROUP_DATA,
    component: PageView,
    props: { pageName: page.name }
  }))
}

/**
 * 主侧栏的两个内置组（汽车标准件 / 电气）。
 *
 * 数据工具（数据模板、自建工具页、分组）已经整体搬到右侧停靠的「数据工具台」，
 * 不再出现在主侧栏；它们的分组与折叠由 `ui/sidebarLayout.ts` 管。
 */
export function builtinGroups(): BuiltinGroup[] {
  return [
    {
      id: GROUP_PARTS_ID,
      title: GROUP_PARTS,
      tools: builtinTools.filter((tool) => tool.group === GROUP_PARTS && !tool.bottom)
    },
    {
      id: GROUP_ELEC_ID,
      title: GROUP_ELEC,
      tools: builtinTools.filter((tool) => tool.group === GROUP_ELEC && !tool.bottom)
    }
  ]
}

/** 当前所有数据页的 id（`sidebarLayout.normalizeLayout` 用它剔掉已删的页）。 */
export function pageToolIds(): string[] {
  return pageTools.value.map((tool) => tool.id)
}

/** 侧栏最下面那几个全局入口（设置 / 回收站）；回收站双端都保留。 */
export function bottomTools(caps: PlatformCapabilities = desktopCapabilities): ToolDef[] {
  return builtinTools.filter((tool) => tool.bottom && toolAllowed(tool.id, caps))
}

export function findTool(
  id: string,
  caps: PlatformCapabilities = desktopCapabilities
): ToolDef | undefined {
  if (!toolAllowed(id, caps)) return undefined
  return builtinTools.find((tool) => tool.id === id) ?? pageTools.value.find((tool) => tool.id === id)
}

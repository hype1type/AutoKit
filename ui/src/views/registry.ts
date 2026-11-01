/**
 * 工具页注册表。
 *
 * 与旧 gpui 版侧栏一一对应：
 *  - 汽车标准件：标准件解析 / 编号查询 / 标准件目录 / 挂图进度
 *  - 数据工具：数据模板 + 用户自建的「工具页」（扫 carre/data/pages/*.json 得到，
 *    加一页不用改代码）
 *
 * 每阶段只往这里加一项；路由是「纯状态切换」，不引 vue-router（少一个依赖）。
 */

import { defineAsyncComponent, type Component } from 'vue'

export interface ToolDef {
  /** 与 core 里 tools::TOOL_* 一致的 id（数据页是 `page:<名字>`）。 */
  id: string
  title: string
  /** 折叠侧栏时显示的单字图标。 */
  icon: string
  /** 所属一级目录。 */
  group: string
  component: Component
}

export interface ToolGroup {
  title: string
  tools: ToolDef[]
}

export const GROUP_PARTS = '汽车标准件'
export const GROUP_DATA = '数据工具'

/** 内置的「汽车标准件」工具（写死在这里是对的 —— 它们是程序本体）。 */
const builtinTools: ToolDef[] = [
  {
    id: 'parser',
    title: '标准件解析',
    icon: '析',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('../views/ParserView.vue'))
  },
  {
    id: 'quicklook',
    title: '编号查询',
    icon: '查',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('../views/QuickLookView.vue'))
  },
  {
    id: 'catalog',
    title: '标准件目录',
    icon: '目',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('../views/CatalogView.vue'))
  },
  {
    id: 'coverage',
    title: '挂图进度',
    icon: '图',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('../views/CoverageView.vue'))
  },
  {
    id: 'system',
    title: '自检 / 关于',
    icon: '检',
    group: GROUP_PARTS,
    component: defineAsyncComponent(() => import('../views/SystemView.vue'))
  }
]

export function toolGroups(): ToolGroup[] {
  return [
    { title: GROUP_PARTS, tools: builtinTools.filter((t) => t.group === GROUP_PARTS) },
    { title: GROUP_DATA, tools: builtinTools.filter((t) => t.group === GROUP_DATA) }
  ]
}

export function findTool(id: string): ToolDef | undefined {
  return builtinTools.find((t) => t.id === id)
}

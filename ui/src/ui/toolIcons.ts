/**
 * 工具图标。
 *
 * 内置工具用 Element Plus 图标，数据页一律用「页」图标 —— 页标题里的单字
 * （`ToolDef.icon`）在侧栏折叠成 18px 时糊成一团，当 tooltip 的补充还行，
 * 当图标不行。
 *
 * 单独一个文件是因为图标表现在有两处用：`Sidebar` 的底部入口
 * （设置 / 回收站）和 `SidebarGroup` 的组内项。
 *
 * **电气的五个页必须各给一个图标**：以前它们全都落到兜底的 `Files`，
 * 五项长得一模一样，而标题又都是「X单 / X库 / X图」，只能逐行读字才分得清。
 */

import {
  Box,
  Collection,
  Connection,
  Cpu,
  Delete,
  Files,
  Grid,
  Lightning,
  Monitor,
  Operation,
  Picture,
  Reading,
  Search,
  Setting,
  Share,
  Tickets,
  ZoomIn
} from '@element-plus/icons-vue'

import type { ToolDef } from '../views/registry'

const ICONS: Record<string, unknown> = {
  parser: Reading,
  quicklook: Search,
  catalog: Collection,
  coverage: Picture,
  connector: Cpu,
  terminal: Tickets,
  template: Grid,
  settings: Setting,
  recycle: Delete,
  // 电气：束线 / 节点 / 设备 / 库房 / 文档+放大镜 / 节点连线 / 闪电
  harness: Connection,
  nodes: Operation,
  devices: Monitor,
  connector_library: Box,
  index: ZoomIn,
  schematic: Share,
  power: Lightning
}

/** 这个工具该画哪个图标（认不出来的当数据页）。 */
export function iconOf(tool: ToolDef): unknown {
  return ICONS[tool.id] ?? Files
}

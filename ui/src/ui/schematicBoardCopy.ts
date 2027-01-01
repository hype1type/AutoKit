/**
 * 原理图工作台的静态文案与导出文件名（从 `SchematicBoardWorkbench.vue` 抽出的纯函数，
 * 避免组件在超过 600 行上限后继续变长）。
 */
import type { BoardView } from './schematicBoard'

export function boardViewTitle(
  view: BoardView,
  lanesMode: 'lanes' | 'nets'
): { strong: string; text: string } {
  if (view === 'sheet') {
    return { strong: '图纸工作台', text: 'A3 横向 · 传统电气原理图 · 默认只显示线号标签 · 点线号展开整条通路' }
  }
  if (view === 'blocks') {
    return { strong: 'A3 图纸 · 四区模块', text: 'A3 布局预设 · 电源保护 / 主接插件 / 并接分配 / 负载 · 点孔位线号追踪通路' }
  }
  if (lanesMode === 'nets') {
    return { strong: '网络优先 · 轨道图', text: '主干在左、分支在右 · 线号挂在线路上 · 点网络定位卡片，点导线 / 端点看详情' }
  }
  return { strong: '网络泳道', text: '按系统分层 · 默认显示线号标签 · 点线号沿并接点追踪到最终孔位' }
}

/** 版面模板里给「来源视图」用的短名（弹窗列表要一眼看出模板存自哪个视图）。 */
export function boardViewLabel(view: BoardView): string {
  if (view === 'sheet') return '标准横向'
  if (view === 'blocks') return '四区模块'
  return '泳道'
}

export function boardExportStem(
  code: string,
  view: BoardView,
  lanesMode: 'lanes' | 'nets'
): string {
  const head = code || '线束'
  if (view === 'sheet') return `${head}-原理图-图纸`
  if (view === 'blocks') return `${head}-原理图-模块`
  return `${head}-原理图-${lanesMode === 'nets' ? '网络' : '泳道'}`
}

/** 范围声明（2.6）：图种的边界写清楚，避免把接线图当原理图出图。 */
export const VIEW_SCOPE_NOTES: Record<'schematic' | 'wire' | 'harness' | 'export', string> = {
  schematic:
    '原理图 = 整束电气逻辑连接（线号 / 端子代号 / 供电与搭铁），不含物理走向与线长；物理分支看「线束图」，单插头孔位接线看「接线图」',
  wire: '接线图 = 单只接插件的孔位接线视图（孔位 / 线号 / 去向），不是整束原理图；物理分支与段长看「线束图」',
  harness: '线束图 = 物理走向（分支点 / 段长 / 固定点 / 包覆），不含孔位内部接线',
  export: '出图 = 图纸文档汇总（图框 / 图例 / 孔位 / 物料），以已保存数据为准'
}
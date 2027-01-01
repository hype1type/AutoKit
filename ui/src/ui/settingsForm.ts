/**
 * 设置页的展示规则：数值怎么念、路径状态怎么说、标签页有哪几个。
 *
 * 这些东西「一改全页跟着变」，写在组件里只能靠肉眼看；提成纯函数是为了能被单测钉住
 * （§5.4）。组件那边只负责把它摆出来。
 */

import type { PlatformCapabilities } from '../api/system'

export type SettingsTab = 'look' | 'terminal' | 'harness-code' | 'connector-code' | 'harness-colors' | 'paths' | 'data' | 'sync' | 'mcp' | 'clean' | 'updates' | 'about'

export interface TabDef {
  value: SettingsTab
  label: string
  /** 左栏那一行小字：告诉人这一页在管什么。 */
  navDesc: string
  /** 右栏标题下面那句说明：这一页改的东西动不动数据。 */
  pageDesc: string
}

/**
 * 标签页的顺序就是用户找东西的顺序：先调外观，再配代号表与外部程序，
 * 备份 / 清理 / 关于放在后面（低频）。
 *
 * 文案跟着条目走（不再在 `SettingsView.vue` 里另写两张 `Record`）：
 * 加一页只改这里一处，漏写会被类型检查当场拦住。
 */
export function visibleTabs(caps: PlatformCapabilities | null | undefined): readonly TabDef[] {
  if (caps?.platform !== 'android') return TABS
  // Android 与桌面共用同一套端子 / 线束 / 接插件代号册（都在数据目录里，
  // 平板端也要能查、能改）；局域网同步双端都有，备份清理仍属桌面工具链。
  const allowed = new Set<SettingsTab>([
    'look',
    'terminal',
    'harness-code',
    'connector-code',
    'harness-colors',
    'sync',
    'mcp',
    'updates',
    'about'
  ])
  return TABS.filter((tab) => allowed.has(tab.value))
}

export const TABS: readonly TabDef[] = [
  {
    value: 'look',
    label: '外观与布局',
    navDesc: '主题、窗口、比例',
    pageDesc: '配色和窗口行为只改界面，不动数据；布局比例会实时反映在下方预览里。'
  },
  {
    value: 'terminal',
    label: '端子代号',
    navDesc: '公司代号表、切换与编辑',
    pageDesc:
      '孔位表里「端子代号」认哪一套写法，由这里切换。一册一个文件（carre/data/terminal-codes/），可直接用记事本改，也能导入导出。'
  },
  {
    value: 'harness-code',
    label: '线束代号',
    navDesc: '按公司维护线束代号册',
    pageDesc:
      '新建线束时按当前册选线束代号。一册一个文件（carre/data/harness-codes/），线束号可重复，内置 id 区分唯一。接插件编号请在「接插件代号」中单独维护。'
  },
  {
    value: 'connector-code',
    label: '接插件代号',
    navDesc: '按公司维护接插件代号册',
    pageDesc:
      '按线束代号前缀维护接插件代号与用途（如 CA01、EN35），一册一家公司。接插件属性弹窗里可直接从当前册选编号并带出名称。'
  },
  {
    value: 'harness-colors',
    label: '线束颜色',
    navDesc: '导线、图纸、图框与回路图配色',
    pageDesc:
      '线束领域颜色统一在这里管理：导线颜色、线束图纸浅 / 深两套色板、图框标题栏与回路图配色。只影响图纸绘制与导出，不改界面主题。'
  },
  {
    value: 'paths',
    label: '外部程序',
    navDesc: 'Python、脚本、CATIA 宏',
    pageDesc: '配置 Python 解释器、脚本文件夹和 CATIA 宏目录；路径状态会在这里直接标出来。'
  },
  {
    value: 'data',
    label: '备份与还原',
    navDesc: '整库快照与恢复',
    pageDesc: '备份是整个数据目录的副本；还原会用备份内容覆盖当前数据。'
  },
  {
    value: 'sync',
    label: '双端同步',
    navDesc: '局域网共享与覆盖 / 增量同步',
    pageDesc:
      '同一局域网内的 Windows 与 Android 可以互相同步内容数据：一端开启共享，另一端选择增量或覆盖同步；每次同步前自动备份，可随时还原。'
  },
  {
    value: 'mcp',
    label: 'MCP 接入',
    navDesc: 'MCP Server、受控写入与自检',
    pageDesc:
      '让外部 AI 客户端查询线束、器件、电源、节点与资料库；默认只读，可在页内开启受控写入（先预览计划、再提交，可撤销）。Windows 支持独立 stdio 程序及应用内局域网 HTTP 服务；Android 使用应用内 HTTP 服务（支持本机与局域网）。'
  },
  {
    value: 'clean',
    label: '清理',
    navDesc: '孤儿图片与回收站',
    pageDesc: '扫描孤儿图片、管理图片回收站；清理前不会改动现有页面数据。'
  },
  {
    value: 'updates',
    label: '更新说明',
    navDesc: '每个版本的新增、优化与修复',
    pageDesc: '按版本浏览完整更新记录；左侧选择版本，右侧查看这一版的全部更新说明。'
  },
  {
    value: 'about',
    label: '关于',
    navDesc: '版本、目录、注册',
    pageDesc: '当前版本、各类目录位置以及本机注册信息。'
  }
]

/** 数字兜底：设置还没读回来时是 `undefined`，别让界面闪出 `NaN%`。 */
function num(value: number | null | undefined): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : 0
}

/** 0.42 → `42%`。比例类（栏宽、分割）都走这个。 */
export function pct(value: number | null | undefined): string {
  return `${Math.round(num(value) * 100)}%`
}

/** 320 → `320 px`。像素类（输入栏宽度）走这个。 */
export function px(value: number | null | undefined): string {
  return `${Math.round(num(value))} px`
}

/**
 * 路径配没配好 → 标签文字 + 标签颜色。
 *
 * 三态：`true` 已就位 / `false` 找不到 / 没读到（设置还没回来）说「未检查」，
 * 不要说「找不到」—— 那会让用户以为刚配的路径被吞了。
 *
 * `subject` 是给标签加个主语用的：「已就位」挂在「脚本文件夹」这个标签旁边，
 * 读起来像是说文件夹；带上主语变成「脚本已就位」，指的是文件夹里那个脚本。
 */
export function placeTag(
  exists: boolean | null | undefined,
  subject = ''
): {
  text: string
  type: 'success' | 'danger' | 'info'
} {
  const state =
    exists === null || exists === undefined
      ? { text: '未检查', type: 'info' as const }
      : exists
        ? { text: '已就位', type: 'success' as const }
        : { text: '找不到', type: 'danger' as const }
  return { text: `${subject}${state.text}`, type: state.type }
}

/**
 * 宏目录留空不是「没配」，是「跟脚本文件夹走」（和后端约定一致）。
 * 界面上必须把这个回退值显出来，否则用户看到空框会以为要重填。
 */
export function macroDirText(dir: string, scriptDir: string): string {
  const own = dir.trim()
  if (own) return own
  const fallback = scriptDir.trim()
  return fallback ? `${fallback}（跟脚本文件夹）` : '还没配，先设脚本文件夹'
}

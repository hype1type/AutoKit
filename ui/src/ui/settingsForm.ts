/**
 * 设置页的展示规则：数值怎么念、路径状态怎么说、标签页有哪几个。
 *
 * 这些东西「一改全页跟着变」，写在组件里只能靠肉眼看；提成纯函数是为了能被单测钉住
 * （§5.4）。组件那边只负责把它摆出来。
 */

export type SettingsTab = 'look' | 'paths' | 'ai' | 'data' | 'clean' | 'about'

export interface TabDef {
  value: SettingsTab
  label: string
}

/**
 * 标签页的顺序就是用户找东西的顺序：先调外观，再配外部程序，
 * 备份 / 清理 / 关于放在后面（低频）。
 */
export const TABS: readonly TabDef[] = [
  { value: 'look', label: '外观与布局' },
  { value: 'paths', label: '外部程序' },
  { value: 'ai', label: 'AI 识别' },
  { value: 'data', label: '备份与还原' },
  { value: 'clean', label: '清理' },
  { value: 'about', label: '关于' }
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

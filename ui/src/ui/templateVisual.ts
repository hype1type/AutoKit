/**
 * 数据模板页「预览 + 检查器」布局的显示换算（纯函数）。
 *
 * 只负责把块的占宽 / 对齐翻成界面上的短词，不碰数据：
 * 和 Demo `docs/template-redesign-ui.html` 里的 `spanOf` / 对齐文案保持一致。
 */
import type { BlockDef } from '../api/pages'

const ALIGN_TEXT: Record<string, string> = { 左: '居左', 中: '居中', 右: '居右' }

/** 占宽的短标签：整 / 半 / 2/3 / 4/12；其余写「n/12」。 */
export function widthLabel(cols: number): string {
  if (cols >= 12) return '整'
  if (cols === 8) return '2/3'
  if (cols === 6) return '半'
  return `${cols}/12`
}

/** 检查器「分组 / 对齐」那一行：和 Demo 一样，分组缺省显示「不分组」。 */
export function alignSummary(block: BlockDef): string {
  const align = ALIGN_TEXT[block.对齐] ?? block.对齐 ?? '居左'
  return `${block.分组 || '不分组'} · ${align}`
}

/** 两位序号（01 / 02 …）。 */
export function padIndex(index: number): string {
  return String(index + 1).padStart(2, '0')
}
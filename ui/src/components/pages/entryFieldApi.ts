/**
 * 一个块的渲染需要父组件提供的「取用 + 写回」能力。
 *
 * 从 `EntryForm.vue` 里拆出来单独放，是因为渲染块的那个组件（`EntryField.vue`）
 * 得认识这套签名，而 SFC 的 `<script setup>` 不导出类型 —— 放在这里两边都能 import。
 */
import type { BlockDef } from '../../api/pages'

export interface EntryFieldApi {
  /** 读一个块的文本值（数组按行拼、对象给空串）。 */
  textOf(key: string): string
  /** 读一个块的列表值（图片块、标准件块用）。 */
  listOf(key: string): string[]
  setText(key: string, text: string): void
  setNumber(key: string, text: string): void
  addImage(block: BlockDef): void
  pasteImageInto(block: BlockDef): void
  removeImage(block: BlockDef, stored: string): void
  /** 专用控件的属性（注册表里配的那些）。 */
  specialProps(block: BlockDef): Record<string, unknown>
}

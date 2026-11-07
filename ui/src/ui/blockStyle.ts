/**
 * 块的排版（对齐 / 字号 / 加粗）→ 一组 CSS 变量。
 *
 * 这三项在模板编辑器里一直能配、也一直存在数据里，但**没有任何地方读它们**：
 * 以前唯一的消费者是模板块列表里「排版」那一列的文字，录入和查看界面完全不看
 * （改完看不到任何变化，人会以为是自己没找对地方）。
 *
 * 这里生成的是 CSS 变量而不是行内样式：一个块下面可能有输入框、textarea、
 * 下拉、只读值、小标题好几种元素，行内样式只能挨个绑一遍；变量挂在块的容器上，
 * `EntryForm.vue` 的 scoped CSS 里统一用 `var(--block-*)` 取。
 *
 * 数值和 core 的 `FontScale`（`block.rs` 的 `px` / `label_px`）必须一致：
 * 字号档位是「小 / 正常 / 大」，两边换算成像素的分支只有这一份。
 */
import type { BlockDef } from '../api/pages'

/** 正文 / 输入框字号（= `FontScale::px`）。 */
const SIZE_PX: Record<string, string> = { 小: '12px', 正常: '13.5px', 大: '17px' }

/** 标签字号，比正文小一档（= `FontScale::label_px`）。 */
const LABEL_PX: Record<string, string> = { 小: '11px', 正常: '12px', 大: '14.5px' }

/**
 * 对齐：两种写法都认（core 存"左/中/右"，模板编辑器里是"居左/居中/居右"）。
 * 认不出就左对齐 —— 和 `Align::parse` 的兜底一致。
 */
const ALIGN: Record<string, string> = {
  居左: 'left',
  左: 'left',
  左对齐: 'left',
  居中: 'center',
  中: 'center',
  中对齐: 'center',
  居右: 'right',
  右: 'right',
  右对齐: 'right'
}

/**
 * 挂在块容器上的 CSS 变量。
 *
 * 用模板字面量键（`--block-*`）而不是四个具名字段：Vue 的 `:style` 只认
 * 「索引签名对得上的对象」，具名 interface 不带索引签名会被类型检查挡下来。
 */
export type BlockStyleVars = Record<`--${string}`, string>

/**
 * 这个块该多大、多粗、怎么对齐。
 *
 * 小标题的粗体：core 的 `with_layout_defaults` 会给小标题置 `加粗 = true`，
 * 但向导建出来的块只写了 `字号 = 大`、没写 `加粗`。所以「没表态」的小标题按
 * 粗体处理，否则这些老数据会从粗变细，看着像是样式坏了。
 */
export function blockStyleVars(block: BlockDef): BlockStyleVars {
  const size = (block.字号 ?? '').trim()
  const align = (block.对齐 ?? '').trim()
  const bold = block.加粗 ?? block.类型 === '小标题'
  return {
    '--block-align': ALIGN[align] ?? 'left',
    '--block-size': SIZE_PX[size] ?? SIZE_PX['正常'],
    '--block-label-size': LABEL_PX[size] ?? LABEL_PX['正常'],
    '--block-weight': bold ? '600' : '400'
  }
}

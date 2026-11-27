/**
 * 组块里那些「子字段」的编辑规则（从 `BlockEditDialog.vue` 抽出来的纯函数 + 常量）。
 *
 * 抽出来有两个原因：弹窗已经顶到 600 行上限；更重要的是这几条规则各自踩过坑，
 * 值得单独放、单独测：
 *
 * - 子键只在组内唯一（与顶层块键是两个命名空间），所以「加字段」只按组内查重；
 * - 用户改**显示名**不该偷偷搬**键**（键是数据落点）—— 只有还叫「字段N」的自动名才跟着改；
 * - 下拉候选值 / 表格初始列在弹窗里都是「一行顿号分隔」，存回去要拆成数组。
 */
import type { BlockDef } from '../api/pages'
import type { BlockForm } from './templateForms'

/** 能进组的类型（和 core 的 `BlockKind::is_group_child` 一致）。 */
export const SUB_KINDS = ['文字', '长文本', '数值', '日期', '下拉', '链接', '标签', '附件']

/** 「字段」「字段2」…里第一个没被占用的。 */
export function subKey(list: readonly { 键: string }[]): string {
  const taken = new Set(list.map((sub) => sub.键))
  let index = 1
  let key = '字段'
  while (taken.has(key)) {
    index += 1
    key = `字段${index}`
  }
  return key
}

/** 往组里加一个空子字段（键自动起，类型默认文字）。 */
export function addSubField(form: BlockForm): void {
  const list = form.子块 ?? (form.子块 = [])
  const sub: BlockDef = {
    键: subKey(list),
    显示名: '',
    类型: '文字',
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常',
    加粗: false
  }
  list.push(sub)
}

/** 「一行顿号/逗号分隔」→ 数组（下拉候选值、表格初始列共用）。 */
export function setOptionsText(target: { 选项?: string[] }, text: string): void {
  target.选项 = text
    .split(/[、,，]/)
    .map((item) => item.trim())
    .filter(Boolean)
}

/**
 * 确定前：还叫「字段 / 字段2」的子键，用显示名重算。
 *
 * 只在键还是自动名时改 —— 用户改显示名不该偷偷搬数据落点（键定了就不改，见 `AGENTS.md`）。
 * 自动名是「刚加还没起名」的状态，这时候改名最安全；重名就放弃，留给查重去报。
 */
export function settleSubKeys(form: BlockForm | null): void {
  const list = form?.子块 ?? []
  for (const sub of list) {
    if (!/^字段\d*$/.test(sub.键)) continue
    const name = sub.显示名.trim().replace(/[\\/:.*?"<>|\s]/g, '')
    if (!name) continue
    if (!list.some((other) => other !== sub && other.键 === name)) sub.键 = name
  }
}

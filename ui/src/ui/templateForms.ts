/**
 * 模板编辑器两个弹窗的「表单 ↔ core 数据」转换。
 *
 * 从 `BlockEditDialog.vue` / `ColumnEditDialog.vue` 里抽出来的纯函数：
 * 弹窗里多一个中间态（下拉候选值写成一行、表头多段写成一行），确定时要拆回去，
 * 而且每种块类型的 `选项` 语义都不一样。这些规则以前埋在组件的 `confirm()` 里，
 * 只能靠手点验证；抽成纯函数之后由 `tests/templateForms.test.ts` 钉住。
 *
 * 注意 `选项` 是 `string[]`（core 不解释它的内容），所以「脚本 / 判断 / CATIA宏」
 * 的选项**必须保留空位**、且要过滤掉空串 —— 两种处理各错一次都出过问题：
 *  - 一律清空 → 脚本块选的脚本保存后就没了；
 *  - 不过滤空串 → 「复制」块里混进一个空块名，界面上多一个空条目。
 */
import type { BlockDef, ColumnDef } from '../api/pages'
import { nextKey } from './blockKeys'

/** 块弹窗里的表单：比 `BlockDef` 多一个「候选值写成一行」的中间态。 */
export interface BlockForm extends BlockDef {
  /** 下拉候选值在弹窗里用一个输入框编辑，`、` 分隔。 */
  选项文本: string
}

/** 列弹窗里的表单：表头多一个「写成一行」的中间态。 */
export interface ColumnForm extends ColumnDef {
  /** 表头在弹窗里写一行，多段用 `/` 分隔。 */
  表头文本: string
}

/** 纯 JSON 克隆：`structuredClone` 不能克隆 Vue 的响应式代理（会抛 DataCloneError）。 */
export function cloneJson<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

/** `base`、`base2`、`base3`… 里第一个没被占用的名字。 */
export function uniqueName(base: string, taken: readonly string[]): string {
  if (!taken.includes(base)) return base
  let index = 2
  while (taken.includes(`${base}${index}`)) index += 1
  return `${base}${index}`
}

// ---------------------------------------------------------------------------
// 块
// ---------------------------------------------------------------------------

export function blankBlockForm(
  takenKeys: readonly string[],
  /** 模板里已有的显示名（新块的显示名要避开它们，否则表单上两行一个名字）。 */
  takenTitles: readonly string[] = []
): BlockForm {
  const 类型 = '文字'
  return {
    // 键按类型编码起（txt01…），显示名按类型填（文字）。两者互不跟随，见 blockKeys.ts
    键: nextKey(类型, takenKeys),
    // 显示名先按类型填上：用户要改就改，不改也不会在表单上出现「新块」这种话
    显示名: uniqueName(类型, takenTitles),
    类型,
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '居左',
    字号: '正常',
    加粗: false,
    选项文本: ''
  }
}

/** 打开弹窗时：从 core 的块造一份可编辑的表单。 */
export function blockFormOf(block: BlockDef): BlockForm {
  const raw = block.选项 ?? []
  return {
    ...cloneJson(block),
    // BOM 清单的选项是 [列标题, 候选值...]，弹窗里只把候选值拼成一行
    选项文本: (block.类型 === 'BOM清单' ? raw.slice(1) : raw).join('、')
  }
}

/** 确定时：把表单拼回 `BlockDef`（`选项` 按类型分别处理）。 */
export function blockFromForm(form: BlockForm): BlockDef {
  return {
    键: form.键.trim(),
    显示名: form.显示名.trim(),
    类型: form.类型,
    分组: form.分组.trim(),
    占宽: form.占宽,
    必填: form.必填,
    单位: form.单位.trim(),
    选项: optionsFromForm(form),
    说明: form.说明.trim(),
    对齐: form.对齐,
    字号: form.字号,
    加粗: form.加粗,
    // 组块的子字段必须原样带回去：漏了这一项，编辑一次组就把整套字段清空了
    子块: form.子块
  }
}

function optionsFromForm(form: BlockForm): string[] {
  const raw = form.选项 ?? []
  switch (form.类型) {
    case '下拉':
      return form.选项文本
        .split(/[、,，]/)
        .map((item) => item.trim())
        .filter(Boolean)
    case 'CATIA宏':
      // 位置参数：[宏, 目标值块, 状态写回块]。空位必须留着，
      // 否则「只填了宏和写回块」时写回块会顶到目标位上
      return [raw[0] ?? '', raw[1] ?? '', raw[2] ?? '']
    case '复制':
    case '脚本':
    case '判断':
      return raw.filter(Boolean)
    case 'BOM清单': {
      // 位置参数：[列标题, 候选值1, 候选值2...]。没有候选值就不显示这一列，
      // 整份清空（老模板的 [] 也走这里）；候选值去空、去重，标题留空给默认名
      const options = [
        ...new Set(
          form.选项文本
            .split(/[、,，]/)
            .map((item) => item.trim())
            .filter(Boolean)
        )
      ]
      if (options.length === 0) return []
      return [(raw[0] ?? '').trim(), ...options]
    }
    case '表格':
      // 表格块的「选项」是列名：新建条目时拿它预填一张表的列
      return raw.map((item) => item.trim()).filter(Boolean)
    case '附件':
      // 只留模式这一位：`['链接']` / `['复制']`。写死成两位会把「没配」变成空串，
      // 而 core 那边的约定是「读不到就当链接」，空串和缺省语义一样，索性归一。
      return [raw[0] === '复制' ? '复制' : '链接']
    default:
      return []
  }
}

/** 能不能确定；返回错误文案（`null` = 可以）。 */
export function blockFormError(block: BlockDef, takenKeys: readonly string[]): string | null {
  if (!block.键) return '块的「键」不能空（数据的落点）'
  if (takenKeys.includes(block.键)) return `键「${block.键}」已经有一个块用了`
  return null
}

// ---------------------------------------------------------------------------
// 列
// ---------------------------------------------------------------------------

export function blankColumnForm(takenKeys: readonly string[]): ColumnForm {
  const key = uniqueName('新列', takenKeys)
  return { 键: key, 表头: [key], 表头文本: key, 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
}

export function columnFormOf(column: ColumnDef): ColumnForm {
  return { ...cloneJson(column), 表头文本: (column.表头 ?? []).join(' / ') }
}

export function columnFromForm(form: ColumnForm): ColumnDef {
  const 表头 = form.表头文本
    .split('/')
    .map((part) => part.trim())
    .filter(Boolean)
  return {
    键: form.键.trim(),
    // 表头留空时退回键名：表头是给人看的，空着一列会看不出是什么
    表头: 表头.length > 0 ? 表头 : [form.键.trim()],
    单位: form.单位.trim(),
    类型: form.类型,
    对齐: form.对齐,
    宽度: Number(form.宽度) || 0
  }
}

export function columnFormError(column: ColumnDef, takenKeys: readonly string[]): string | null {
  if (!column.键) return '列的「键」不能空'
  if (takenKeys.includes(column.键)) return `列键「${column.键}」已经有一个列用了`
  return null
}

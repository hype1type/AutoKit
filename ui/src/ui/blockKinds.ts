/**
 * 块类型注册表（前端唯一一份）。
 *
 * 加一种块类型，以前要改 6 处：core 的常量、命令层的两处白名单、`EntryForm.vue`
 * 的查看态分支、编辑态分支，还有模板编辑器与页面视图。现在后端只剩 core 那一份
 * 权威清单（`carre_core::block::BLOCK_KINDS`），前端只剩这张表：
 *
 * 1. `SPECIAL_FIELDS` 里加一条（要用专用控件的块）；
 * 2. 模板编辑器的配置表单（`TemplateView.vue`）该加输入项时再加。
 *
 * `EntryForm.vue` 的查看态与编辑态**共用**这张表 —— 它只负责把 `readonly` 传下去。
 * 历史事故：脚本块、CATIA宏块都出现过「查看视图里没有执行按钮」，就是因为两段
 * `v-if` 链是并列的、只改了一处。共用之后这种漏改在结构上不可能再发生。
 */
import type { Component } from 'vue'

import type { BlockDef } from '../api/pages'
import { bomStateKey } from './bomViewState'
import AttachField from '../components/pages/AttachField.vue'
import BomField from '../components/pages/BomField.vue'
import Harness3DField from '../components/pages/Harness3DField.vue'
import CatiaField from '../components/pages/CatiaField.vue'
import CopyField from '../components/pages/CopyField.vue'
import GroupField from '../components/pages/GroupField.vue'
import JudgeField from '../components/pages/JudgeField.vue'
import KbField from '../components/pages/KbField.vue'
import PartsField from '../components/pages/PartsField.vue'
import RefField from '../components/pages/RefField.vue'
import ScriptField from '../components/pages/ScriptField.vue'
import TableBlockField from '../components/pages/TableBlockField.vue'
import TagsField from '../components/pages/TagsField.vue'

/**
 * 专用块组件能用的外部能力，由 `EntryForm.vue` 提供。
 *
 * 这些组件自己不读条目、不读模板：拿到的都是「键 → 值」的取用函数，
 * 写回也交给外面（这样同一套组件能在查看态用，查看态不落盘）。
 */
export interface BlockFieldContext {
  /** 查看视图：只读，不写回条目。 */
  readonly: boolean
  /** 正在生成打印纸面 / 导出 PDF：BOM 等块不打印警告。 */
  printing: boolean
  /** 当前工具页名（附件块复制文件时要落到 `media/<页名>/` 下）。 */
  pageName: string
  /** 当前条目 id（BOM 的界面状态按条目隔离，导出纸面按它读回当前看法）。 */
  entryId: string
  /** 当前平台能不能开独立窗口 / 大图窗口（Android 为 false）。 */
  allowWindow?: boolean
  /** 当前平台能不能拉起本机文件或定位文件夹（Android 为 false）。 */
  allowLocalOpen?: boolean
  /** 取块的值，读成一行文字。 */
  textOf: (key: string) => string
  /** 取块的列表值（图片 / 标准件那种）。 */
  listOf: (key: string) => string[]
  /** 取块的原值（对象型块，如知识工程）。 */
  blockOf: (key: string) => unknown
  /**
   * 同一条目里所有「标准件」块的值（`型号` 或 `型号<Tab>名称`）。
   *
   * 知识工程块拿它做交叉校验：两块是同一件东西的两份录入，对不上就是有人只改了一边。
   */
  standardPartLines: string[]
  /** 块键 → 显示名。 */
  labelOf: (key: string) => string
  /** 写回一段文字。 */
  setText: (key: string, text: string) => void
  /** 写回一个列表值。 */
  setList: (key: string, list: string[]) => void
  /** 写回一个任意值（对象型块）；传 null 表示清掉这条覆盖。 */
  setBlock: (key: string, value: unknown) => void
  /** 「复制」块能选哪些块。 */
  copyCandidates: (selfKey: string) => string[]
  /** 「CATIA宏」一次回写多个键（按同名块）。 */
  writeOutputs: (map: Record<string, string>) => void
  /** 脚本目录里的 .py。 */
  scripts: string[]
  /** 正在重读脚本目录。 */
  scriptsLoading: boolean
  /** 重读脚本目录。 */
  reloadScripts: () => void
  /** 宏目录里的 .catvbs。 */
  macros: string[]
  /** 正在重读宏目录。 */
  macrosLoading: boolean
  /** 重读宏目录。 */
  reloadMacros: () => void
  /** 能承接宏输出的块键（也是宏参数下拉的候选）。 */
  outputBlockKeys: string[]
  /**
   * 「这一条被改过了」。
   *
   * 给那些**直接在值上原地改**的块用（表格块：单元格改动由 `EntryTable` 写进
   * 对象，不经过 `setBlock`），否则父组件不知道要标脏，改动会在切条目时静默丢掉。
   */
  touch: () => void
}

/** 一种「有专用录入控件」的块。 */
export interface SpecialField {
  /** 录入 / 查看都用它。 */
  component: Component
  /** 传给组件的那套属性；查看态与编辑态只差一个 `readonly`。 */
  props: (block: BlockDef, ctx: BlockFieldContext) => Record<string, unknown>
}

/**
 * 类型 → 专用组件。
 *
 * 没在这张表里的类型走 `EntryForm.vue` 的通用分支（输入框 / 只读文本）。
 * 键名必须和 core 里 `BlockKind::as_str()` 一致。
 */
export const SPECIAL_FIELDS: Record<string, SpecialField> = {
  判断: {
    component: JudgeField,
    props: (block, ctx) => ({
      options: block.选项,
      valueOf: ctx.textOf,
      labelOf: ctx.labelOf
    })
  },

  复制: {
    component: CopyField,
    props: (block, ctx) => ({
      keys: block.选项,
      override: ctx.blockOf(block.键),
      candidates: ctx.copyCandidates(block.键),
      onOverride: (value: unknown) => ctx.setBlock(block.键, value),
      valueOf: ctx.textOf,
      labelOf: ctx.labelOf,
      readonly: ctx.readonly || undefined
    })
  },

  脚本: {
    component: ScriptField,
    props: (block, ctx) => ({
      options: block.选项,
      override: ctx.blockOf(block.键),
      scripts: ctx.scripts,
      reloading: ctx.scriptsLoading,
      onOverride: (value: unknown) => ctx.setBlock(block.键, value),
      valueOf: ctx.textOf,
      readonly: ctx.readonly || undefined,
      onWrite: (key: string, text: string) => ctx.setText(key, text),
      onReload: () => ctx.reloadScripts()
    })
  },

  CATIA宏: {
    component: CatiaField,
    props: (block, ctx) => ({
      options: block.选项,
      override: ctx.blockOf(block.键),
      macros: ctx.macros,
      reloading: ctx.macrosLoading,
      onOverride: (value: unknown) => ctx.setBlock(block.键, value),
      valueOf: ctx.textOf,
      blockKeys: ctx.outputBlockKeys,
      readonly: ctx.readonly || undefined,
      onWrite: (key: string, text: string) => ctx.setText(key, text),
      onOutputs: (map: Record<string, string>) => ctx.writeOutputs(map),
      onReload: () => ctx.reloadMacros()
    })
  },

  知识工程: {
    component: KbField,
    props: (block, ctx) => ({
      modelValue: ctx.blockOf(block.键),
      readonly: ctx.readonly || undefined,
      standardParts: ctx.standardPartLines,
      allowProductWindow: ctx.allowWindow !== false,
      'onUpdate:modelValue': (value: unknown) => ctx.setBlock(block.键, value)
    })
  },

  /**
   * BOM 清单：读 CATIA 产品顶层的一层件，按零件号合并数量。
   *
   * 和知识工程块同构（值是一份快照、靠按钮刷新），所以只把值和只读传下去。
   */
  BOM清单: {
    component: BomField,
    props: (block, ctx) => ({
      modelValue: ctx.blockOf(block.键),
      readonly: ctx.readonly || undefined,
      print: ctx.printing || undefined,
      stateKey: bomStateKey(ctx.pageName, ctx.entryId, block.键),
      options: block.选项 ?? [],
      'onUpdate:modelValue': (value: unknown) => ctx.setBlock(block.键, value)
    })
  },

  三维线束: {
    component: Harness3DField,
    props: (block, ctx) => ({
      modelValue: ctx.blockOf(block.键),
      readonly: ctx.readonly || undefined,
      print: ctx.printing || undefined,
      'onUpdate:modelValue': (value: unknown) => ctx.setBlock(block.键, value)
    })
  },
  标准件: {
    component: PartsField,
    props: (block, ctx) => ({
      blockKey: block.键,
      modelValue: ctx.listOf(block.键),
      readonly: ctx.readonly || undefined,
      'onUpdate:modelValue': (list: string[]) => ctx.setList(block.键, list)
    })
  },

  /**
   * 附件：一行一个文件，点一下用系统程序打开。
   *
   * 「链接 / 复制」由模板配（块的第 0 个选项），值都是路径数组，所以这里只把
   * 模式和页名递下去 —— 选文件、复制落盘、存在性检查都在组件里做。
   */
  附件: {
    component: AttachField,
    props: (block, ctx) => ({
      paths: ctx.listOf(block.键),
      mode: (block.选项 ?? [])[0] || '链接',
      readonly: ctx.readonly || undefined,
      pageName: ctx.pageName,
      allowOpen: ctx.allowLocalOpen !== false,
      onChange: (list: string[]) => ctx.setList(block.键, list)
    })
  },

  /**
   * 标签：一段文字按空格拆成按钮，点一下复制那一个。
   *
   * 查看态也要能点（复制是只读动作），所以 `readonly` 只用来决定「有没有那双输入框」。
   */
  标签: {
    component: TagsField,
    props: (block, ctx) => ({
      value: ctx.textOf(block.键),
      readonly: ctx.readonly || undefined,
      onChange: (text: string) => ctx.setText(block.键, text)
    })
  },

  /**
   * 组合块：若干可自定义的子字段，同一套渲染。
   *
   * 子字段内容来自模板里的 `子块`（那是数据，不是代码），所以只注册这一项即可。
   */
  组合块: groupField(),

  /** 表格块：值自带列与行，复用数据页那张表的全部能力。 */
  表格: {
    component: TableBlockField,
    props: (block, ctx) => ({
      block,
      modelValue: ctx.blockOf(block.键),
      readonly: ctx.readonly,
      pageName: ctx.pageName,
      onChange: (value: unknown) => ctx.setBlock(block.键, value),
      onDirty: () => ctx.touch()
    })
  },

  /** 交叉引用：指向另一页某条目的某个块，读时取当前值。 */
  交叉引用: {
    component: RefField,
    props: (block, ctx) => ({
      block,
      modelValue: ctx.blockOf(block.键),
      readonly: ctx.readonly,
      onChange: (value: unknown) => ctx.setBlock(block.键, value)
    })
  }
}

/** 组合块的属性映射。 */
function groupField(): SpecialField {
  return {
    component: GroupField,
    props: (block, ctx) => ({
      block,
      modelValue: ctx.blockOf(block.键) as Record<string, unknown> | null,
      readonly: ctx.readonly,
      pageName: ctx.pageName,
      onChange: (value: Record<string, unknown>) => ctx.setBlock(block.键, value)
    })
  }
}

/** 这种块有没有专用控件（没有就走通用输入框）。 */
export function specialField(kind: string): SpecialField | undefined {
  return SPECIAL_FIELDS[kind]
}

/**
 * 值是纯文本的块类型：能当条目标题、能被「复制」块拷走。
 *
 * **定义在 `textKinds.ts`**，这里只转出去保持老的 import 路径能用 ——
 * 那几张表不能留在本文件：块组件（交叉引用）要用它们，而本文件要 import
 * 块组件，放在一起就成环。
 */
export { COPY_EXCLUDED, TEXT_KINDS, TITLE_EXCLUDED } from './textKinds'


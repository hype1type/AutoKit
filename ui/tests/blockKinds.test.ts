/**
 * 块类型注册表（`ui/src/ui/blockKinds.ts`）。
 *
 * 这里守的是一件纯字符串约定的事：注册表的键必须和 core 的 `BLOCK_KINDS`
 * **逐字一致**。写错一个字（比如「CATIA 宏」多一个空格、「知识工程」写成「知识库」）
 * 不会有任何报错 —— 那个块只是默默走回通用输入框，或者干脆不出特殊控件，
 * 上线之后靠人肉发现。所以直接读 core 的源文件比对。
 *
 * 读源文件而不是 import：Rust 没法 import，而 `BLOCK_KINDS` 又是唯一权威清单
 * （`AGENTS.md` §2）。解析方式很土（找常量块里的字符串字面量），
 * 但它只依赖那个常量的书写形状，真要改形状了这条测试会先红，正好提醒改这里。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

import {
  COPY_EXCLUDED,
  SPECIAL_FIELDS,
  TEXT_KINDS,
  TITLE_EXCLUDED,
  specialField
} from '../src/ui/blockKinds'

// vitest 的 root 是 ui/（配置文件所在目录），core 在它的上一级
const BLOCK_RS = resolve(process.cwd(), '../crates/carre-core/src/block.rs')

/** 从 core 源码里抽出 `BLOCK_KINDS` 的内容（保持声明顺序）。 */
function coreBlockKinds(): string[] {
  const source = readFileSync(BLOCK_RS, 'utf8')
  const block = /pub const BLOCK_KINDS: &\[&str\] = &\[([\s\S]*?)\];/.exec(source)
  if (!block) throw new Error('block.rs 里找不到 BLOCK_KINDS，常量形状变了？')
  return [...(block[1] ?? '').matchAll(/"([^"]+)"/g)].map((match) => match[1] as string)
}

describe('与 core 的 BLOCK_KINDS 对齐', () => {
  const kinds = coreBlockKinds()

  it('core 清单没被抽空（抽空了下面的子集断言会假绿）', () => {
    expect(kinds.length).toBeGreaterThanOrEqual(15)
    expect(kinds).toContain('文字')
    expect(kinds).toContain('标准件')
  })

  it('每个专用控件的类型名都在 core 清单里', () => {
    for (const kind of Object.keys(SPECIAL_FIELDS)) {
      expect(kinds, `「${kind}」不在 core 的 BLOCK_KINDS 里（拼错了？）`).toContain(kind)
    }
  })

  it('TEXT_KINDS / TITLE_EXCLUDED / COPY_EXCLUDED 里的名字都在 core 清单里', () => {
    for (const kind of [...TEXT_KINDS, ...TITLE_EXCLUDED, ...COPY_EXCLUDED]) {
      expect(kinds, `「${kind}」不在 core 的 BLOCK_KINDS 里（拼错了？）`).toContain(kind)
    }
  })

  it('不能当标题的类型不能同时是纯文本类型（自相矛盾）', () => {
    for (const kind of TITLE_EXCLUDED) {
      expect(TEXT_KINDS).not.toContain(kind)
    }
  })
})

describe('注册表本身', () => {
  it('每条都有组件和 props 构造器', () => {
    for (const [kind, field] of Object.entries(SPECIAL_FIELDS)) {
      expect(field.component, `「${kind}」没挂组件`).toBeTruthy()
      expect(typeof field.props, `「${kind}」的 props 不是函数`).toBe('function')
    }
  })

  it('查不到的类型返回 undefined（走通用输入框，不报错）', () => {
    expect(specialField('不存在的类型')).toBeUndefined()
    expect(specialField('文字')).toBeUndefined()
  })

  it('图片 / 分隔线这种没有专用控件', () => {
    expect(specialField('图片')).toBeUndefined()
    expect(specialField('分隔线')).toBeUndefined()
  })

  /**
   * 复合块必须注册（组 / 表格 / 交叉引用）。
   *
   * 上一条只保证「注册了的都在 core 清单里」，反过来漏注册是静默的：
   * 块会掉进通用输入框，界面上出现一个「文字框里塞着 {…}」的字段，
   * 而且不会报错。所以这里逐个点名。
   */
  it('组 / 表格 / 交叉引用都有专用控件（漏注册会静默掉回文字框）', () => {
    for (const kind of ['选型', '原理图', '线束', '分组', '表格', '交叉引用']) {
      expect(specialField(kind), `「${kind}」没有注册专用控件`).toBeTruthy()
    }
  })

  /** 四个组类型共用一个组件（选型/原理图/线束/分组 只是子块不同）。 */
  it('四种组的控件是同一个（差别在数据，不在代码）', () => {
    const components = ['选型', '原理图', '线束', '分组'].map((kind) => specialField(kind)?.component)
    expect(new Set(components).size).toBe(1)
  })
})

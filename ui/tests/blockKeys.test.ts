/**
 * 新块的键怎么起（`ui/blockKeys.ts`）。
 *
 * 键是数据落点，**改键等于迁移存量数据**，所以这套规则要多死有多死：
 * 同类型递增、不复用空号、切类型只换前缀不换序号。三条都出过事或被讨论过。
 */
import { describe, expect, it } from 'vitest'

import { KEY_PREFIX, isAutoKey, nextKey, prefixOf } from '../src/ui/blockKeys'

describe('nextKey', () => {
  it('第一块是 01', () => {
    expect(nextKey('文字', [])).toBe('txt01')
    expect(nextKey('表格', [])).toBe('tbl01')
    expect(nextKey('组合块', [])).toBe('grp01')
    expect(nextKey('交叉引用', [])).toBe('ref01')
  })

  it('同类型递增，跨类型互不干扰', () => {
    expect(nextKey('文字', ['txt01'])).toBe('txt02')
    expect(nextKey('文字', ['txt01', 'txt03'])).toBe('txt04')
    expect(nextKey('文字', ['sel09'])).toBe('txt01')
  })

  it('不复用空号：删掉 02 之后下一个还是 04', () => {
    // 复用会让「指向已删块的引用」悄悄指到新块上
    expect(nextKey('文字', ['txt01', 'txt04'])).toBe('txt05')
  })

  it('超过 99 不截断（截断会撞号）', () => {
    expect(nextKey('文字', ['txt099'])).toBe('txt100')
  })

  it('认不出的类型也有键可用', () => {
    expect(prefixOf('未来类型')).toBe('blk')
    expect(nextKey('未来类型', [])).toBe('blk01')
  })

  it('前缀表覆盖了模板里的每一种块（≤4 字符、全 ASCII）', () => {
    // 类型列表由 core 下发，这里按 README 的顺序钉住：漏一种就会落到 blk
    const kinds = [
      '文字', '长文本', '数值', '日期', '下拉', '链接', '图片', '附件', '标准件', '标签',
      '组合块', '表格', '判断', '复制', '脚本', 'CATIA宏',
      '知识工程', 'BOM清单', '三维线束', '交叉引用', '小标题', '分隔线'
    ]
    for (const kind of kinds) {
      const prefix = KEY_PREFIX[kind]
      expect(prefix, `${kind} 没有前缀`).toBeTruthy()
      expect(/^[a-z0-9]{2,4}$/.test(prefix), `${kind} → ${prefix} 不是短 ASCII`).toBe(true)
    }
    // 前缀不能重复，否则两种块会抢同一个号段
    expect(new Set(Object.values(KEY_PREFIX)).size).toBe(kinds.length)
  })
})

describe('isAutoKey', () => {
  it('老版本的「新块」「新块2」也算自动键（换成新规则时要能自动升级）', () => {
    expect(isAutoKey('新块')).toBe(true)
    expect(isAutoKey('新块12')).toBe(true)
    expect(isAutoKey('')).toBe(true)
  })

  it('自己起的键不算自动键（切类型时不能动它）', () => {
    expect(isAutoKey('件号', '文字')).toBe(false)
    expect(isAutoKey('txt01', '文字')).toBe(true)
    expect(isAutoKey('sel01', '文字')).toBe(false)
  })
})

/**
 * 两个「看起来有、实际用不了」的块：表格块与交叉引用块。
 *
 * 这两个文件里有几处是**看得见的行为，但测不到逻辑**（建表时机、跳转入口），
 * 所以用源码护栏钉住 —— 它们都出过一次错：
 *
 * - 表格块只在 `onMounted` 里建表。`EntryForm` 在查看 ↔ 编辑之间切换时**不重新挂载**，
 *   于是从查看态进来的表永远是空的，界面上只剩一句提示，怎么点都没反应。
 * - 交叉引用只有「刷新 / 改 / 断开」，没有「定位」：引用得再准，人也走不到原文。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

const read = (name: string) =>
  readFileSync(resolve(__dirname, `../src/components/pages/${name}`), 'utf8')

describe('表格块', () => {
  const source = read('TableBlockField.vue')

  it('切到编辑态要建表 —— 不能只靠 onMounted（不会重挂）', () => {
    expect(source).toMatch(/watch\(\s*\(\)\s*=>\s*props\.readonly/)
    expect(source).toMatch(/onMounted\(ensureTable\)/)
  })

  it('没有列时给一个「建表」按钮，不是一句死提示', () => {
    expect(source).toContain('建表')
  })

  it('能导出 CSV（表交给 WPS 就要能拿回去）', () => {
    expect(source).toContain('writeTextFile')
    expect(source).toContain('toCsv')
    expect(source).toContain('导出 CSV')
  })

  it('只是看一眼（没动表）不该把条目标脏', () => {
    // 本地先建（local），只有 dirty 真正发生时才 onChange 写回条目
    expect(source).toContain('const local = ref<BlockTableValue | null>(null)')
    expect(source).toMatch(/function onTableDirty\(\)[\s\S]{0,120}props\.onChange/)
  })
})

describe('交叉引用块', () => {
  const source = read('RefField.vue')

  it('能跳到原文：走唯一的导航入口（会先处理未保存的草稿）', () => {
    expect(source).toContain('requestNav')
    expect(source).toContain('PAGE_PREFIX')
    expect(source).toContain('定位')
  })

  it('跳转要带上条目 id（落到被引用的那一条，不是页首）', () => {
    expect(source).toMatch(/entryId:\s*ref_?\.条目/)
  })
})

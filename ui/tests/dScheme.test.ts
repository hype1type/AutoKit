/**
 * 方案 D「技术数据单」落地守卫。
 *
 * 页面渲染和 PDF 纸面共用同一套 D 样式：`data-sheet-d.css` 挂在 `main.ts`，
 * `PageView` 与 `PrintSheet` 都标 `data-scheme="D"`；专用块组件保留纸面可见的文字内容。
 * 这里用源码断言钉住这些接线，渲染细节由共享 CSS 与各样张 Demo 对齐。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

import { blockIcon } from '../src/ui/blockIcons'

const root = resolve(__dirname, '..')
const read = (relative: string) => readFileSync(resolve(root, relative), 'utf8')

const KINDS = [
  '文字', '长文本', '数值', '日期', '下拉', '链接', '标签', '标准件', '组合块', '表格',
  '图片', '附件', '知识工程', 'BOM清单', '三维线束', '交叉引用', '判断', '复制', '脚本', 'CATIA宏',
  '小标题', '分隔线'
]

describe('方案 D · 块图标', () => {
  it('22 种块都有图标，且各不相同', () => {
    const icons = KINDS.map((kind) => blockIcon(kind))
    expect(icons.every((icon) => icon.length > 0)).toBe(true)
    expect(new Set(icons).size).toBe(KINDS.length)
  })

  it('认不出的类型退回兜底点号，不抛错', () => {
    expect(blockIcon('未知类型')).toBe('·')
  })
})

describe('方案 D · 页面与 PDF 共享同一套样式', () => {
  it('main.ts 引入了 data-sheet-d.css', () => {
    expect(read('src/main.ts')).toContain("styles/data-sheet-d.css")
  })

  it('PageView 纸面根节点与 PrintSheet 根节点都带 data-scheme="D"', () => {
    expect(read('src/views/PageView.vue')).toMatch(/dw-paper[^"]*sheet[^"]*"[^>]*data-scheme="D"/)
    expect(read('src/components/pages/PrintSheet.vue')).toMatch(/class="sheet"\s+data-scheme="D"/)
  })

  it('共享 CSS：页面跟随 --dw-* 主题，PDF 纸面强制浅色', () => {
    const css = read('src/styles/data-sheet-d.css')
    expect(css).toContain('.dw-page .sheet[data-scheme="D"]')
    expect(css).toContain('.print-overlay .sheet[data-scheme="D"]')
    expect(css).toContain('background: #fff;')
    // 块规则不能只挂在 .sheet-body 下面，否则 PrintSheet（.entry 直接包 EntryForm）用不上
    expect(css).not.toContain('.sheet-body .field')
    expect(css).toContain('.sheet[data-scheme="D"].sheet .field .label')
  })

  it('纸面隐藏按钮/下拉，但保留标签与附件文件名', () => {
    const css = read('src/styles/data-sheet-d.css')
    expect(css).toMatch(/\.print-overlay[^{]*button/)
    expect(css).toMatch(/\.print-overlay[^{]*\.el-select/)
    expect(css).toContain('button.name')
    expect(css).toContain('.tags button.tag')
  })

  it('真正打印时清掉纸面边框 / 阴影 / 底补白（同优先级压过屏幕纸面规则）', () => {
    const css = read('src/styles/data-sheet-d.css')
    const printBlock = css.slice(css.lastIndexOf('@media print'))
    expect(printBlock).toContain('.print-overlay .sheet[data-scheme="D"].sheet')
    expect(printBlock).toMatch(/border:\s*none/)
    expect(printBlock).toMatch(/box-shadow:\s*none/)
    expect(printBlock).toMatch(/padding:\s*0/)
    expect(printBlock).toMatch(/min-height:\s*0/)
  })

  it('屏幕预览的纸宽固定 210mm，不随窗口变窄压缩（否则换行和实际导出对不上）', () => {
    const src = read('src/components/pages/PrintSheet.vue')
    expect(src).not.toContain('max-width: 100%')
    expect(src).toContain('width: 210mm;')
  })
})

describe('方案 D · 专用块保留纸面内容', () => {
  it('EntryField 带块类型标记、图标与只读样式类', () => {
    const src = read('src/components/pages/EntryField.vue')
    expect(src).toContain('blockIcon')
    expect(src).toContain('data-kind="block.类型"')
    expect(src).toContain('blk-ico')
    expect(src).toContain('is-readonly')
  })

  it('标准件只读态走行内条目，不再搬编辑用的左右栏', () => {
    const src = read('src/components/pages/PartsField.vue')
    expect(src).toContain('parts-readonly')
    expect(src).toContain('part-chip')
  })

  it('脚本 / CATIA宏 纸面隐藏下拉后补出可见名称', () => {
    expect(read('src/components/pages/ScriptField.vue')).toContain('print-name')
    const catia = read('src/components/pages/CatiaField.vue')
    expect(catia).toContain('print-name')
    expect(catia).toContain('print-param')
  })
})
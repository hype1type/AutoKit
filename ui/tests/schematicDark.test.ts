import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = (...parts: string[]) => readFileSync(join(process.cwd(), 'src', ...parts), 'utf8')
const comp = (name: string) => src('components', 'schematic', name)

describe('图纸页深色模式', () => {
  it('功能原理图跟随主题切浅/深纸，导出前先切回浅色并等 DOM 更新', () => {
    const text = comp('FunctionalSchematicView.vue')
    expect(text).toContain('schematicPalette(dark.value && !exporting.value)')
    expect(text).toContain('MutationObserver')
    expect(text).toContain("attributeFilter: ['data-theme']")
    expect(text).toContain(':palette="p"')
    expect(text).not.toContain("paper: '#ffffff'")
    expect(text).not.toContain('background: #fff')
    expect(text).toContain('await nextTick()')
  })

  it('顶部说明条用主题令牌，不再靠会编译丢选择器的 :global(html.dark)', () => {
    const text = src('views', 'SchematicView.vue')
    expect(text).toContain('background: var(--color-surface-subtle)')
    expect(text).not.toContain(':global(html.dark) .scope-note')
  })

  it('A3/模块图纸的导线色按当前纸色取，深色纸换对比底衬', () => {
    const workbench = comp('SchematicBoardWorkbench.vue')
    expect(workbench).toContain('wireColor(wire.color, palette.value.dark)')
    const net = comp('SchematicBoardNetTable.vue')
    expect(net).toContain('wireColor(name, props.palette.dark)')
    expect(net).toContain('wireHalo(wireStroke(wire), props.palette)')
    expect(net).not.toContain('wireColor(edge.wire.color)')
    const edge = comp('SchematicBoardEdge.vue')
    expect(edge).toContain('wireHalo(issue ? palette.error : kindColor, palette)')
  })

  it('回路图导线/检查器色点也走深色纸色', () => {
    expect(comp('SchematicWireRow.vue')).toContain('wireColor(row.row.wire.color, p.dark)')
    expect(comp('SchematicInspectorOverview.vue')).toContain('wireColor(row.wire.color, app.dark)')
    expect(comp('SchematicInspectorDetail.vue')).toContain('wireColor(wire.wire.color, app.dark)')
  })

  it('图纸侧栏不使用未定义的旧变量（深色下会掉到浅色 fallback）', () => {
    const files = ['SchematicBoardLeft.vue', 'SchematicBoardRight.css', 'SchematicBoardWorkbench.css']
    for (const name of files) {
      const text = comp(name)
      expect(text).not.toMatch(/var\(--(panel-alt|chip-bg|accent-border|ok|warn|faint|hover-bg|line)\b/)
    }
  })

  it('深色主题的图形样式不把 fill/stroke 写到 html 上（会继承成全局 SVG 暗描边）', () => {
    const expanded = src('components', 'harness', 'ExpandedBoard.vue')
    // scoped 编译器会把 :global(html[data-theme]) .node-label 编译成 html[data-theme]{fill;stroke}，
    // 所有 SVG 文字因此叠上 1px 深色描边。选择器必须整条进 :global()。
    expect(expanded).not.toMatch(/:global\([^)]*\)\s+[.#\[]/)
    expect(expanded).toContain(":global(html[data-theme='dark'] .node-label)")
    expect(expanded).toContain(":global(html[data-theme='dark'] .sheet)")
  })

  it('深色图纸纸面的正文与次要文字都提亮到可读档（小字缩小后不能掉到灰暗）', () => {
    const defaults = src('ui', 'domainColorDefaults.ts')
    const dark = defaults.slice(defaults.indexOf('const SCHEMATIC_DARK'))
    expect(dark).toContain("muted: '#e0e5ee'")
    expect(dark).toContain("faint: '#bcc6d6'")
    expect(dark).not.toContain("muted: '#9aa3b2'")
  })
})
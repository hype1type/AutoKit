import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'

import SchematicBoardTemplateDialog from '../src/components/schematic/SchematicBoardTemplateDialog.vue'
import type { BoardLayoutTemplate } from '../src/ui/boardLayoutTemplates'

let mounted: ReturnType<typeof mount> | null = null

afterEach(() => {
  mounted?.unmount()
  mounted = null
  document.body.innerHTML = ''
})

const TEMPLATES: BoardLayoutTemplate[] = [
  {
    id: 'tpl-sheet',
    name: '标准版面',
    view: 'sheet',
    savedAt: '2026-01-01T00:00:00.000Z',
    entries: [{ key: 'conn:c-1', kind: 'connector', code: 'CN1', x: 100, y: 120 }]
  }
]

describe('SchematicBoardTemplateDialog 版面模板弹窗', () => {
  it('模板不再只显示当前视图：四区模块 / 泳道里也能看到标准横向保存的模板，并标明来源视图', async () => {
    mounted = mount(SchematicBoardTemplateDialog, {
      props: { open: true, view: 'blocks', templates: TEMPLATES },
      attachTo: document.body
    })
    await mounted.vm.$nextTick()
    const row = document.querySelector('.tpl-row')
    expect(row).not.toBeNull()
    expect(row?.textContent).toContain('标准版面')
    expect(row?.textContent).toContain('标准横向模板')
    expect(document.querySelector('.tpl-note')?.textContent).toContain('所有视图的模板')
  })

  it('套用 / 删除确认框通过 modalClass 抬到模板弹窗（3200）之上', () => {
    const css = readFileSync(resolve('src/styles/base.css'), 'utf8')
    expect(css).toMatch(/\.el-overlay\.board-template-confirm\s*\{[^}]*z-index:\s*4400\s*!important/)
    const actions = readFileSync(resolve('src/composables/useBoardTemplateActions.ts'), 'utf8')
    expect(actions).toContain("modalClass: CONFIRM_MODAL_CLASS")
  })
})

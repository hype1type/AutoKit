/**
 * 数据页顶栏的模板跳转守卫。
 *
 * 旧版工具栏的「模板 X」标签在改版成方案 D 顶栏时被弄丢了：数据页只能看到模板名，
 * 却点不进去。这里钉住三处接线：顶栏是按钮、跳转传的是文件名主干（`page.模板`），
 * 数据模板页按 consumeNav('template') 打开对应那一个。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

const root = resolve(__dirname, '..')
const read = (relative: string) => readFileSync(resolve(root, relative), 'utf8')

describe('数据页 · 跳转到所用模板', () => {
  it('顶栏副标题的模板名是可点按钮', () => {
    const page = read('src/views/PageView.vue')
    expect(page).toContain('class="dw-tpl-link"')
    expect(page).toContain('@click="openTemplate"')
    expect(page).toContain('模板 {{ payload.template?.名称 || payload.page.模板 }}')
  })

  it('跳转传文件名主干而不是显示名，并走统一的 requestNav', () => {
    const page = read('src/views/PageView.vue')
    expect(page).toContain('const stem = payload.value?.page?.模板')
    expect(page).toContain("void app.requestNav({ tool: 'template', template: stem })")
  })

  it('数据模板页消费 template 导航并选中对应模板', () => {
    const template = read('src/views/TemplateView.vue')
    expect(template).toContain("app.consumeNav('template')")
    expect(template).toContain('loadList(nav?.template)')
  })

  it('模板链接样式存在且是小圆角', () => {
    const css = read('src/views/PageView.css')
    expect(css).toContain('.dw-tpl-link')
    expect(css).toMatch(/\.dw-tpl-link[^}]*border-radius:\s*4px/)
  })
})
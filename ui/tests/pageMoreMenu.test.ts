/**
 * 数据页顶栏「更多」菜单挂到 body：内容区有 overflow: hidden 与字号 zoom，
 * 菜单留在里面时会被裁掉，数据工具台折叠后按钮靠右更明显。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

const root = resolve(__dirname, '..')
const read = (relative: string) => readFileSync(resolve(root, relative), 'utf8')

describe('数据页 · 顶栏更多菜单', () => {
  it('菜单通过 Teleport 挂到 body，不再受内容区裁切和层叠上下文影响', () => {
    const page = read('src/views/PageView.vue')
    expect(page).toMatch(/<Teleport to="body">[\s\S]*class="dw-more-menu"/)
  })

  it('位置按按钮右边缘和实际菜单宽度算，并从视口边缘收回', () => {
    const page = read('src/views/PageView.vue')
    expect(page).toContain('const width = 194')
    expect(page).toContain('rect.right - width')
    expect(page).toContain('window.innerWidth - width - edge')
  })

  it('菜单颜色使用全局主题令牌，Teleport 后不在 .dw-page 下也能正常显示', () => {
    const css = read('src/styles/paper-workspace.css')
    const menu = css.slice(css.indexOf('.dw-more-menu {'))
    expect(menu).toContain('background: var(--color-surface)')
    expect(menu).toContain('color: var(--color-text-secondary)')
    expect(menu).toContain('color: var(--color-danger)')
  })
})
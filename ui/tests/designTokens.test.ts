/**
 * 主界面样式令牌守卫。
 *
 * 圆角、阴影、控件高度、字号和公共骨架间距都已收口成语义令牌，这里禁止在页面里
 * 重新写死这些值。D 方案纸面（data-sheet-d.css、paper-workspace.css）和独立导出
 * 纸面（sheetStyle.ts）保持独立体系；数据页模板链接的 4px 是既有测试钉住的特例，
 * 扫描前先剥掉那个规则块。
 */
import { readdirSync, readFileSync } from 'node:fs'
import { extname, relative, resolve } from 'node:path'

import { describe, expect, it } from 'vitest'

const root = resolve(__dirname, '..')
const srcRoot = resolve(root, 'src')
const read = (relativePath: string) => readFileSync(resolve(root, relativePath), 'utf8')

function walk(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = resolve(dir, entry.name)
    if (entry.isDirectory()) out.push(...walk(full))
    else if (['.vue', '.css', '.ts'].includes(extname(entry.name))) out.push(full)
  }
  return out
}

describe('UI 设计令牌守卫', () => {
  it('tokens.css 定义语义阴影、字号、间距和安卓触控高度', () => {
    const tokens = read('src/styles/tokens.css')
    expect(tokens).toContain('--radius-control: 6px')
    expect(tokens).toContain('--shadow-sm:')
    expect(tokens).toContain('--shadow-md:')
    expect(tokens).toContain('--shadow-overlay:')
    expect(tokens).toContain('--shadow-lg:')
    for (const size of ['2xs: 10px', 'xs: 11px', 'sm: 12px', 'md: 13px', 'lg: 14px', 'xl: 18px', '2xl: 20px']) {
      expect(tokens).toContain(`--font-size-${size}`)
    }
    for (const space of ['1: 4px', '2: 6px', '3: 8px', '4: 10px', '5: 12px', '6: 16px', '8: 24px']) {
      expect(tokens).toContain(`--space-${space}`)
    }
    expect(tokens).toMatch(/html\.is-android\s*\{[^}]*--control-h-xl:\s*36px/s)
  })

  it('主界面不再使用半像素正文/控件字号', () => {
    const bad: string[] = []
    const paperFiles = new Set([
      'styles/data-sheet-d.css',
      'styles/paper-workspace.css',
      'ui/harnessBoard/sheetStyle.ts',
    ])
    const legacy = /^(?:10\.5|11\.5|12\.5|13\.5|14\.5)px$/
    for (const file of walk(srcRoot)) {
      const rel = relative(srcRoot, file).replaceAll('\\', '/')
      if (paperFiles.has(rel)) continue
      const css = readFileSync(file, 'utf8')
      for (const match of css.matchAll(/font-size\s*:\s*([^;}]+)/g)) {
        const value = match[1].replace(/!important/g, '').trim()
        const pixels = value.match(/^\d+(?:\.\d+)?px/)
        if (pixels && legacy.test(pixels[0])) bad.push(`${rel}: font-size: ${value}`)
      }
    }
    expect(bad).toEqual([])
  })

  it('页面不再新增硬编码圆角', () => {
    const bad: string[] = []
    for (const file of walk(srcRoot)) {
      const rel = relative(srcRoot, file).replaceAll('\\', '/')
      if (rel === 'styles/data-sheet-d.css') continue
      let css = readFileSync(file, 'utf8')
      if (rel === 'views/PageView.css') css = css.replace(/\.dw-tpl-link\s*\{[^}]*\}/g, '')
      for (const match of css.matchAll(/border-radius\s*:\s*([^;}]+)/g)) {
        const value = match[1].replace(/!important/g, '').trim()
        const tokens = value.split(/\s+/)
        const ok = tokens.every((part) => /^(0|50%|var\(--radius-[a-z-]+\))$/.test(part))
        if (!ok) bad.push(`${rel}: border-radius: ${value}`)
      }
    }
    expect(bad).toEqual([])
  })
})
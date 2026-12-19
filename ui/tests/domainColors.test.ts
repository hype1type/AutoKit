/**
 * 线束领域颜色注册表：默认值、归一化、持久化与渲染侧读取。
 *
 * 钉三件事：
 * 1. 坏配置（缺字段 / 非法色值 / 陌生导线名）回落默认，不让 canvas 拿到坏色；
 * 2. 导线色用户改一次，浅纸 / 深纸 / 回路图一起用自定义值；没改时深纸仍用提亮默认色；
 * 3. 设置页落盘后 `paletteFor` / `schematicPalette` / 导出 CSS 真的跟着变。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const store = vi.hoisted(() => ({
  value: null as unknown,
  setCalls: [] as Array<{ key: string; value: unknown }>
}))

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => store.value),
  uiExtraSet: vi.fn(async (key: string, value: unknown) => {
    store.setCalls.push({ key, value })
    store.value = value
    return value
  })
}))

import {
  DEFAULT_DOMAIN_COLORS,
  cloneDomainDefaults,
  isValidColor,
  normalizeDomainColors
} from '../src/ui/domainColorDefaults'
import {
  DOMAIN_COLORS_KEY,
  domainColors,
  loadDomainColors,
  persistDomainColors,
  resetDomainColors,
  wireColorHex,
  wirePaletteFor
} from '../src/ui/domainColors'
import { paletteFor } from '../src/ui/harnessBoard/boardPalette'
import { sheetCss } from '../src/ui/harnessBoard/sheetStyle'
import { schematicPalette, wireColor } from '../src/ui/schematicStyle'

beforeEach(() => {
  store.value = null
  store.setCalls = []
})

afterEach(async () => {
  await resetDomainColors()
  store.value = null
  store.setCalls = []
})

describe('颜色值校验与归一化', () => {
  it('只收 hex 与 rgb/rgba，陌生字符串不认', () => {
    expect(isValidColor('#fab')).toBe(true)
    expect(isValidColor('#123456')).toBe(true)
    expect(isValidColor('#12345678')).toBe(true)
    expect(isValidColor('rgba(31, 36, 48, 0.2)')).toBe(true)
    expect(isValidColor('rgb(31, 36, 48)')).toBe(true)
    expect(isValidColor('red')).toBe(false)
    expect(isValidColor('url(javascript:alert(1))')).toBe(false)
    expect(isValidColor('')).toBe(false)
  })

  it('缺字段补默认、非法值回落默认、陌生导线名丢掉', () => {
    const out = normalizeDomainColors({
      wires: { 红: '#112233', 不存在: '#445566', 蓝: 'not-a-color' },
      board: { light: { sheet: '#eeeeee', ink: 'bad' } },
      chrome: { dark: { accent: 'rgb(1, 2, 3)' } },
      schematic: 'broken'
    })
    expect(out.wires).toEqual({ 红: '#112233' })
    expect(out.board.light.sheet).toBe('#eeeeee')
    expect(out.board.light.ink).toBe(DEFAULT_DOMAIN_COLORS.board.light.ink)
    expect(out.chrome.dark.accent).toBe('rgb(1, 2, 3)')
    expect(out.schematic.dark.paper).toBe(DEFAULT_DOMAIN_COLORS.schematic.dark.paper)
  })

  it('深拷贝默认值互不影响', () => {
    const a = cloneDomainDefaults()
    const b = cloneDomainDefaults()
    a.board.light.ink = '#000000'
    expect(b.board.light.ink).not.toBe('#000000')
    expect(DEFAULT_DOMAIN_COLORS.board.light.ink).not.toBe('#000000')
  })
})

describe('导线颜色解析', () => {
  it('色名 / 字母代号 / 别名都能找到同一个自定义色', async () => {
    domainColors.wires['红'] = '#112233'
    domainColors.wires['黄绿'] = '#22aa44'
    expect(wireColorHex('红')).toBe('#112233')
    expect(wireColorHex('R')).toBe('#112233')
    expect(wireColorHex('黄/绿')).toBe('#22aa44')
    expect(wireColorHex('YG')).toBe('#22aa44')
    expect(wireColorHex('不存在')).toBe('')
    await resetDomainColors()
  })

  it('没自定义时深纸用提亮默认色，自定义后浅 / 深纸统一', async () => {
    expect(wireColorHex('红', false)).toBe('#d93b30')
    expect(wireColorHex('红', true)).toBe('#ef5a4d')
    domainColors.wires['红'] = '#cc0000'
    expect(wireColorHex('红', false)).toBe('#cc0000')
    expect(wireColorHex('红', true)).toBe('#cc0000')
    expect(new Set(Object.keys(wirePaletteFor(false)))).toEqual(
      new Set(Object.keys(wirePaletteFor(true)))
    )
    await resetDomainColors()
  })
})

describe('渲染侧读取与持久化', () => {
  it('改线束图纸纸面 / 图框 / 回路图配色，读取函数立刻生效', async () => {
    domainColors.board.light.sheet = '#101820'
    expect(paletteFor(false).sheet).toBe('#101820')
    expect(paletteFor(true).sheet).toBe(DEFAULT_DOMAIN_COLORS.board.dark.sheet)

    domainColors.chrome.light.paper = '#f0f0f0'
    expect(sheetCss()).toContain('--chrome-panel: #ffffff')
    expect(sheetCss()).toContain('--sheet-bg: #101820')

    domainColors.schematic.dark.paper = '#090909'
    expect(schematicPalette(true).paper).toBe('#090909')
    expect(schematicPalette(false).paper).toBe(DEFAULT_DOMAIN_COLORS.schematic.light.paper)

    domainColors.wires['蓝'] = '#123456'
    expect(wireColor('蓝')).toBe('#123456')
    expect(sheetCss()).toContain('--wire-blue: #123456')
    await resetDomainColors()
  })

  it('保存写 ui_extra，重读能恢复；恢复默认会删掉键', async () => {
    domainColors.board.light.accent = '#445566'
    domainColors.wires['绿'] = '#00aa00'
    await persistDomainColors()
    expect(store.setCalls[0]?.key).toBe(DOMAIN_COLORS_KEY)
    expect((store.value as { board: { light: { accent: string } } }).board.light.accent).toBe(
      '#445566'
    )

    await resetDomainColors()
    expect(domainColors.board.light.accent).toBe(DEFAULT_DOMAIN_COLORS.board.light.accent)
    expect(store.value).toBeNull()

    store.value = {
      wires: { 红: '#aa0000' },
      board: { light: { sheet: '#f1f2f3' } }
    }
    await loadDomainColors(true)
    expect(domainColors.wires['红']).toBe('#aa0000')
    expect(domainColors.board.light.sheet).toBe('#f1f2f3')
    expect(domainColors.chrome.light.paper).toBe(DEFAULT_DOMAIN_COLORS.chrome.light.paper)
  })
})
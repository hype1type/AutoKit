/**
 * 字体大小设置：纯函数 + 页面接线。
 *
 * 缩放比把「字号 px」换算成页面内容区 zoom（13px 基准）；这里钉住默认值、
 * 非法配置兜底、按页面覆盖、动态数据页归并，以及外壳 / 工具台确实消费了这些值。
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

import {
  FONT_PAGES,
  FONT_SIZE_DEFAULT,
  FONT_SIZE_MAX,
  FONT_SIZE_MIN,
  defaultFontSettings,
  effectiveFontPx,
  fontPageKeyOfTool,
  fontZoomOf,
  hasFontSizeSetting,
  normalizeFontSettings,
  parseFontPx,
  toolFontZoom
} from '../src/ui/fontSize'

const src = (rel: string) => readFileSync(join(process.cwd(), 'src', rel), 'utf8')

describe('字体大小纯函数', () => {
  it('默认是 13px、没有页面覆盖', () => {
    expect(defaultFontSettings()).toEqual({ default: FONT_SIZE_DEFAULT, pages: {} })
    expect(FONT_SIZE_DEFAULT).toBe(13)
  })

  it('非法 / 越界字号收敛到 10–20 的整数', () => {
    expect(parseFontPx(14)).toBe(14)
    expect(parseFontPx('16')).toBe(16)
    expect(parseFontPx(14.6)).toBe(15)
    expect(parseFontPx(1)).toBe(FONT_SIZE_MIN)
    expect(parseFontPx(99)).toBe(FONT_SIZE_MAX)
    expect(parseFontPx('abc')).toBeNull()
    expect(parseFontPx(null)).toBeNull()
  })

  it('读盘兜底：坏掉的默认值 / 页面项被丢掉，好的项保留', () => {
    const next = normalizeFontSettings({
      default: '15',
      pages: { template: 16, page: 'bad', harness: 99, unknown: 12 }
    })
    expect(next.default).toBe(15)
    expect(next.pages).toEqual({ template: 16, harness: FONT_SIZE_MAX, unknown: 12 })
    expect(normalizeFontSettings(null)).toEqual(defaultFontSettings())
    expect(normalizeFontSettings({ default: 'x' }).default).toBe(FONT_SIZE_DEFAULT)
  })

  it('旧工具 id 的字号设置自动迁移到接插件库，新键优先', () => {
    expect(normalizeFontSettings({ default: 13, pages: { electric: 16 } }).pages).toEqual({
      connector_library: 16
    })
    expect(
      normalizeFontSettings({ default: 13, pages: { electric: 16, connector_library: 18 } }).pages
    ).toEqual({ connector_library: 18 })
  })

  it('页面 key：所有数据页共用 page 这一份配置，设置页不参与缩放', () => {
    expect(fontPageKeyOfTool('page:line-check')).toBe('page')
    expect(fontPageKeyOfTool('page:supplier')).toBe('page')
    expect(fontPageKeyOfTool('template')).toBe('template')
    expect(hasFontSizeSetting('page:anything')).toBe(true)
    expect(hasFontSizeSetting('template')).toBe(true)
    expect(hasFontSizeSetting('nodes')).toBe(true)
    expect(hasFontSizeSetting('wires')).toBe(true)
    expect(hasFontSizeSetting('settings')).toBe(false)
    expect(hasFontSizeSetting('not-a-page')).toBe(false)
    expect(toolFontZoom({ default: 16, pages: {} }, 'settings')).toBe(1)
  })

  it('没单独覆盖的页面跟随默认；数据页覆盖后所有数据页一起生效', () => {
    const settings = { default: 14, pages: { page: 16 } }
    expect(effectiveFontPx(settings, 'template')).toBe(14)
    expect(effectiveFontPx(settings, 'page')).toBe(16)
    expect(fontZoomOf(settings, 'template')).toBeCloseTo(14 / 13, 4)
    expect(fontZoomOf(settings, 'page')).toBeCloseTo(16 / 13, 4)
    expect(toolFontZoom(settings, 'page:line-check')).toBeCloseTo(16 / 13, 4)
    expect(toolFontZoom(settings, 'page:supplier')).toBeCloseTo(16 / 13, 4)
  })

  it('页面清单 key 唯一，且包含数据工具三项', () => {
    const keys = FONT_PAGES.map((page) => page.key)
    expect(new Set(keys).size).toBe(keys.length)
    expect(keys).toEqual(
      expect.arrayContaining([
        'template',
        'template-preview',
        'template-inspector',
        'page',
        'page-entry',
        'bench'
      ])
    )
  })

  it('数据模板的字段预览 / 字段属性默认跟随数据模板，单独设置后只覆盖自己', () => {
    const follow = { default: 13, pages: {} }
    expect(effectiveFontPx(follow, 'template-preview')).toBe(13)
    expect(effectiveFontPx(follow, 'template-inspector')).toBe(13)

    const templateBigger = { default: 13, pages: { template: 16 } }
    expect(effectiveFontPx(templateBigger, 'template-preview')).toBe(16)
    expect(effectiveFontPx(templateBigger, 'template-inspector')).toBe(16)

    const ownPreview = { default: 13, pages: { template: 16, 'template-preview': 18 } }
    expect(effectiveFontPx(ownPreview, 'template-preview')).toBe(18)
    expect(effectiveFontPx(ownPreview, 'template-inspector')).toBe(16)
    expect(fontZoomOf(ownPreview, 'template-preview')).toBeCloseTo(18 / 13, 4)
    expect(fontZoomOf(ownPreview, 'template-inspector')).toBeCloseTo(16 / 13, 4)
  })

  it('数据页中间条目默认跟随数据页，单独设置后只覆盖自己', () => {
    expect(effectiveFontPx({ default: 13, pages: {} }, 'page-entry')).toBe(13)
    expect(effectiveFontPx({ default: 13, pages: { page: 16 } }, 'page-entry')).toBe(16)
    const ownEntry = { default: 13, pages: { page: 16, 'page-entry': 18 } }
    expect(effectiveFontPx(ownEntry, 'page-entry')).toBe(18)
    expect(effectiveFontPx(ownEntry, 'page')).toBe(16)
    expect(fontZoomOf(ownEntry, 'page-entry')).toBeCloseTo(18 / 13, 4)
  })
})

describe('字体大小设置接线', () => {
  it('App 外壳把当前页内容包进按字号缩放的 view-host', () => {
    const app = src('App.vue')
    expect(app).toContain('app.contentZoom')
    expect(app).toContain('class="view-host"')
    expect(app).toContain(':style="viewHostStyle"')
    expect(app).toContain('const viewHostStyle = computed(() => ({ zoom: app.contentZoom }))')
    expect(app).not.toContain('width: `${100 / zoom}%`')
  })

  it('数据工具台按 bench 字号缩放', () => {
    const bench = src('components/DataToolsBench.vue')
    expect(bench).toContain('app.benchZoom')
    expect(bench).toContain('class="bench" :style="benchStyle"')
    const css = src('components/data-tools/data-tools-bench.css')
    expect(css).toContain('flex: none')
  })

  it('设置页接入字体大小分组，恢复默认界面时一起复位', () => {
    expect(src('components/settings/LookPane.vue')).toContain('<FontSizeGroup />')
    expect(src('views/SettingsView.vue')).toContain('await app.resetFontSizes()')
    expect(src('stores/app.ts')).toContain("uiExtraGet<FontSettings>('fontSizes')")
  })

  it('默认字号滑块拖动时更新本地值、松手再落盘（不能只靠回传旧 modelValue 的 change）', () => {
    const group = src('components/settings/FontSizeGroup.vue')
    expect(group).toContain('@update:model-value="onDefaultInput"')
    expect(group).toContain('@change="onDefaultCommit"')
    expect(group).toContain(':model-value="defaultDraft"')
    expect(group).not.toContain('onDefaultChange')
    expect(group).toContain('onDefaultCommit')
  })

  it('数据页中间条目单独消费字号缩放', () => {
    const store = src('stores/app.ts')
    expect(store).toContain('pageEntryScale(state)')
    const page = src('views/PageView.vue')
    expect(page).toContain('const entryPaperStyle = computed(() => ({ zoom: app.pageEntryScale }))')
    expect(page).toContain('<div class="dw-stagebg" :style="entryPaperStyle">')
  })

  it('数据模板的中间字段预览 / 右栏字段属性各自消费字号缩放', () => {
    const store = src('stores/app.ts')
    expect(store).toContain('templatePreviewScale(state)')
    expect(store).toContain('templateInspectorScale(state)')
    const designer = src('components/template/TemplateDesigner.vue')
    expect(designer).toContain('const previewStyle = computed(() => ({ zoom: app.templatePreviewScale }))')
    expect(designer).toContain('const inspectorStyle = computed(() => ({ zoom: app.templateInspectorScale }))')
    expect(designer).toContain('<div class="dw-stagebg" :style="previewStyle">')
    expect(designer).toContain(':style="inspectorStyle"')
    // 模板库的「排版预览」是导出 PDF 的预览，走 PrintSheet 的固定 12px 纸面版式，
    // 不跟随模板工作区中栏的界面字号（否则预览和实际导出 PDF 会不一致）
    const preview = src('components/template/TemplatePreview.vue')
    expect(preview).toContain("../pages/PrintSheet.vue")
    expect(preview).not.toContain('app.templatePreviewZoom')
  })
})
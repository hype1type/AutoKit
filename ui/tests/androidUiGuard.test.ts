/**
 * Android UI 回归守卫：真实 WebView 里才会暴露的 3 类坑。
 *
 * jsdom 不计算真实布局，也测不到 Android 原生弹层，所以这里用两类断言兜底：
 * 1. 静态扫描：自定义高 z-index 浮层里的 Element Plus 下拉，必须显式抬高 popper 层级；
 * 2. 样式契约：线束页滚动容器的 flex / min-height / overflow 高度链必须完整；
 * 3. 人工真机清单：docs/android-ui-checklist.md 作为 APK / Release 前的必过项。
 *
 * 对应历史问题：显式逻辑导线弹窗的下拉被遮罩压住、线束清单抽屉列表滚不动。
 */
import { describe, expect, it } from 'vitest'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'

const uiRoot = resolve(__dirname, '..')
const srcRoot = resolve(uiRoot, 'src')

type SourceEntry = { rel: string; text: string }

function walk(dir: string, exts: string[], out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name)
    if (statSync(full).isDirectory()) walk(full, exts, out)
    else if (exts.some((ext) => full.endsWith(ext))) out.push(full)
  }
  return out
}

function readEntries(exts: string[]): SourceEntry[] {
  return walk(srcRoot, exts).map((file) => ({
    rel: relative(srcRoot, file).replaceAll('\\', '/'),
    text: readFileSync(file, 'utf8')
  }))
}

function styleBlocks(text: string): string {
  return [...text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/gi)].map((m) => m[1]).join('\n')
}

function templateOf(text: string): string {
  return text
    .replace(/<script\b[\s\S]*?<\/script>/gi, '')
    .replace(/<style\b[\s\S]*?<\/style>/gi, '')
    .replace(/<!--[\s\S]*?-->/g, '')
}

function stylesOf(entry: SourceEntry): string {
  return entry.rel.endsWith('.vue') ? styleBlocks(entry.text) : entry.text
}

/** 收集所有样式块里每个 class 的最大 z-index，用于判断 popper-class 是否真的抬高了层级。 */
function collectClassZIndexes(entries: SourceEntry[]): Map<string, number> {
  const map = new Map<string, number>()
  for (const entry of entries) {
    const css = stylesOf(entry)
    for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const selector = rule[1]
      const body = rule[2]
      const z = body.match(/z-index\s*:\s*(\d+)/)
      if (!z) continue
      const value = Number(z[1])
      for (const cls of selector.matchAll(/\.([A-Za-z_][\w-]*)/g)) {
        const name = cls[1]
        map.set(name, Math.max(map.get(name) ?? 0, value))
      }
    }
  }
  return map
}

function elementPlusBaseZ(mainTs: string): number {
  const match = mainTs.match(/ElementPlus[^{]*\{[\s\S]*?zIndex\s*:\s*(\d+)/)
  if (!match) throw new Error('main.ts 里找不到 ElementPlus zIndex 配置')
  return Number(match[1])
}

const POPPER_TAG_RE =
  /<el-(select|select-v2|cascader|date-picker|time-picker|autocomplete|dropdown|tooltip|popover)(?=[\s>])/i

/**
 * 检查自定义高 z-index 浮层里的 Element Plus 浮层是否被遮罩压住。
 * 返回问题列表：空数组代表通过。
 */
function overlayProblems(entries: SourceEntry[], baseZ: number): string[] {
  const classZ = collectClassZIndexes(entries)
  const problems: string[] = []
  for (const entry of entries) {
    if (!entry.rel.endsWith('.vue')) continue
    const template = templateOf(entry.text)
    if (!POPPER_TAG_RE.test(template)) continue
    const popperClasses = [...template.matchAll(/\bpopper-class\s*=\s*"([^"]+)"/g)]
      .flatMap((match) => match[1].split(/\s+/))
      .filter(Boolean)

    // 浮层自身的遮罩 / 弹窗层级：排除已经挂到 popper-class 上的规则，
    // 否则 popper 自己抬到 5000 会把“需要超过的遮罩层级”也算成 5000。
    const style = styleBlocks(entry.text)
    let overlayZ = 0
    for (const rule of style.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const selector = rule[1]
      if (popperClasses.some((name) => new RegExp(`\\.${name}(?![\\w-])`).test(selector))) continue
      const z = rule[2].match(/z-index\s*:\s*(\d+)/)
      if (z) overlayZ = Math.max(overlayZ, Number(z[1]))
    }
    if (overlayZ < baseZ) continue

    const lifted = popperClasses.some((name) => (classZ.get(name) ?? 0) > overlayZ)
    if (!lifted) {
      problems.push(
        `${entry.rel}: 自定义浮层 z-index=${overlayZ} 已压过 Element Plus 基础层级 ${baseZ}，` +
          `但其中的 Element Plus 浮层没有 popper-class 且 z-index > ${overlayZ}`
      )
    }
  }
  return problems
}

function cssRule(style: string, selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const match = style.match(new RegExp(`(?:^|\\n)\\s*${escaped}\\s*\\{([^}]*)\\}`))
  return match?.[1] ?? ''
}

function scrollRuleProblem(style: string, selector: string, file: string): string | null {
  const body = cssRule(style, selector)
  if (!body) return `${file} ${selector}: 找不到样式规则`
  if (!/(?:^|[;\s])flex\s*:\s*1\b/.test(body)) return `${file} ${selector}: 缺少 flex: 1`
  if (!/min-height\s*:\s*0(?:px)?\b/.test(body)) return `${file} ${selector}: 缺少 min-height: 0`
  if (!/overflow(?:-y)?\s*:\s*(?:auto|scroll)\b/.test(body)) return `${file} ${selector}: 缺少可滚动 overflow`
  return null
}

function source(rel: string): string {
  return readFileSync(resolve(srcRoot, rel), 'utf8')
}

describe('Android UI 守卫：浮层下拉层级', () => {
  it('自定义高 z-index 浮层里的 Element Plus 浮层必须显式抬高层级', () => {
    const entries = readEntries(['.vue', '.css'])
    const baseZ = elementPlusBaseZ(source('main.ts'))
    expect(overlayProblems(entries, baseZ)).toEqual([])
  })

  it('守卫自检：缺 popper-class / 层级不够时必须能报出问题', () => {
    const baseZ = 3000
    const broken: SourceEntry[] = [
      {
        rel: 'Demo.vue',
        text: `<template><el-select v-model="x" /></template>\n<style scoped>.mask { z-index: 4000; }</style>`
      }
    ]
    expect(overlayProblems(broken, baseZ)).toHaveLength(1)

    const fixed: SourceEntry[] = [
      {
        rel: 'DemoFixed.vue',
        text:
          `<template><el-select v-model="x" popper-class="demo-popper" /></template>\n` +
          `<style scoped>.mask { z-index: 4000; } .demo-popper { z-index: 5000 !important; }</style>`
      }
    ]
    expect(overlayProblems(fixed, baseZ)).toEqual([])
  })

  it('安卓确认弹窗保持紧凑宽度，不能把 ElMessageBox 拉成整屏宽', () => {
    const baseStyle = source('styles/base.css')
    const box = cssRule(baseStyle, 'html.is-android .el-message-box')
    expect(box).toMatch(/max-width\s*:\s*min\(380px,\s*calc\(100vw - 32px\)\)/)
    expect(box).not.toMatch(/max-width\s*:\s*calc\(100vw - 24px\)/)
  })

  it('节点模块的拓扑页签保持安卓滚动高度链', () => {
    const viewStyle = styleBlocks(source('views/NodeView.vue'))
    expect(cssRule(viewStyle, '.node-page')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(viewStyle, '.node-page')).toMatch(/flex-direction\s*:\s*column/)
    expect(cssRule(viewStyle, '.np-body')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(viewStyle, '.np-pane')).toMatch(/overflow\s*:\s*hidden/)
    expect(cssRule(viewStyle, '.np-panel')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(viewStyle, '.np-panel')).toMatch(/flex-direction\s*:\s*column/)

    const panelStyle = styleBlocks(source('components/nodes/NodeTopologyPanel.vue'))
    expect(cssRule(panelStyle, '.nt-pane')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(panelStyle, '.nt-pane')).toMatch(/flex-direction\s*:\s*column/)
    expect(cssRule(panelStyle, '.nt-body')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(panelStyle, '.nt-side')).toMatch(/min-height\s*:\s*0/)
  })

  it('导线模块的物理页与逻辑页保持安卓滚动高度链', () => {
    const viewStyle = styleBlocks(source('views/WireView.vue'))
    expect(cssRule(viewStyle, '.wire-page')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(viewStyle, '.wire-page')).toMatch(/flex-direction\s*:\s*column/)
    expect(cssRule(viewStyle, '.wp-body')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(viewStyle, '.wp-pane')).toMatch(/overflow\s*:\s*hidden/)
    expect(cssRule(viewStyle, '.wp-panel')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(viewStyle, '.wp-panel')).toMatch(/flex-direction\s*:\s*column/)

    const panelStyle = styleBlocks(source('components/wires/LogicalWirePanel.vue'))
    expect(cssRule(panelStyle, '.lw-page')).toMatch(/min-height\s*:\s*0/)
    expect(cssRule(panelStyle, '.lw-page')).toMatch(/flex-direction\s*:\s*column/)
    const scroll = cssRule(panelStyle, '.lw-scroll')
    expect(scroll).toMatch(/min-height\s*:\s*0/)
    expect(scroll).toMatch(/overflow\s*:\s*auto/)
  })
})

describe('Android UI 守卫：线束清单滚动高度链', () => {
  it('抽屉 / 详情 / 页签 / 浮层的容器必须撑满高度且允许内部滚动', () => {
    const navStyle = styleBlocks(source('components/harness/HarnessNav.vue'))
    const nav = cssRule(navStyle, '.nav')
    expect(nav).toMatch(/display\s*:\s*flex/)
    expect(nav).toMatch(/flex-direction\s*:\s*column/)
    expect(nav).toMatch(/min-height\s*:\s*0/)
    expect(nav).toMatch(/overflow\s*:\s*hidden/)
    expect(cssRule(navStyle, '.nav.drawer')).toMatch(/(?:^|[;\s])flex\s*:\s*1\b/)

    const viewStyle = styleBlocks(source('views/HarnessView.vue'))
    expect(cssRule(viewStyle, '.detail-pane')).toMatch(/overflow\s*:\s*hidden/)
    expect(cssRule(viewStyle, '.tabbody')).toMatch(/min-height\s*:\s*0/)
    const tabpanel = cssRule(viewStyle, '.tabpanel')
    expect(tabpanel).toMatch(/display\s*:\s*flex/)
    expect(tabpanel).toMatch(/flex-direction\s*:\s*column/)
    expect(tabpanel).toMatch(/min-height\s*:\s*0/)
    expect(tabpanel).toMatch(/overflow\s*:\s*hidden/)

    const sheet = cssRule(styleBlocks(source('components/harness/HarnessTabletSheets.vue')), '.float-sheet')
    expect(sheet).toMatch(/display\s*:\s*flex/)
    expect(sheet).toMatch(/flex-direction\s*:\s*column/)
    expect(sheet).toMatch(/min-height\s*:\s*0/)
    expect(sheet).toMatch(/overflow\s*:\s*hidden/)
  })

  it('各列表滚动容器必须保留 flex: 1 + min-height: 0 + overflow', () => {
    const containers: Array<[string, string]> = [
      ['components/harness/HarnessNav.vue', '.list'],
      ['components/harness/SplicePanel.vue', '.list'],
      ['components/harness/GroupPanel.vue', '.rows'],
      ['components/harness/PinTableView.vue', '.ptv-scroll'],
      ['components/harness/WireTable.vue', '.wire-scroll'],
      ['components/harness/BomTable.vue', '.bom-wrap'],
      ['components/harness/ConnectionPanel.vue', '.link-wrap'],
      ['components/harness/ConnectionPanel.vue', '.grid-scroll'],
      ['components/harness/TracePanel.vue', '.tr-scroll'],
      ['components/harness/DevicePanel.vue', '.dev-scroll'],
      ['components/harness/ProgressPanel.vue', '.done-wrap'],
      ['components/nodes/NodeTopologyPanel.vue', '.nt-list']
    ]
    const problems = containers
      .map(([file, selector]) => scrollRuleProblem(styleBlocks(source(file)), selector, file))
      .filter((item): item is string => Boolean(item))
    expect(problems).toEqual([])
  })

  it('并接点 / 线组页签根容器和安卓端换行规则不能丢', () => {
    for (const file of ['components/harness/SplicePanel.vue', 'components/harness/GroupPanel.vue']) {
      const pane = cssRule(styleBlocks(source(file)), '.pane')
      expect(pane, `${file} .pane`).toMatch(/(?:^|[;\s])flex\s*:\s*1\b/)
      expect(pane, `${file} .pane`).toMatch(/min-height\s*:\s*0/)
      expect(pane, `${file} .pane`).toMatch(/flex-direction\s*:\s*column/)
    }
    expect(cssRule(styleBlocks(source('components/harness/WireTable.vue')), 'html.is-android .statbar')).toMatch(
      /flex-wrap\s*:\s*wrap/
    )
    expect(cssRule(styleBlocks(source('components/harness/BomTable.vue')), 'html.is-android .bom-head')).toMatch(
      /flex-wrap\s*:\s*wrap/
    )
    expect(
      cssRule(styleBlocks(source('components/harness/ConnectionPanel.vue')), 'html.is-android .link-bottom')
    ).toMatch(/flex-direction\s*:\s*row/)
  })

  it('原理图绘制工作台在安卓非全屏时给悬浮顶栏留出顶部空间', () => {
    const editorStyle = readFileSync(resolve(srcRoot, 'components/schematic-editor/SchematicEditorWorkbench.css'), 'utf8')
    const rule = editorStyle.match(/html\.is-android\s+\.ed-shell:not\(\.fullscreen\)\s*\{([^}]*)\}/)?.[1] ?? ''
    expect(rule).toMatch(/padding-top\s*:\s*112px/)
    expect(rule).toMatch(/box-sizing\s*:\s*border-box/)
  })

  it('读图工作台在安卓非全屏时让出图纸页悬浮顶栏，避免左右按钮被遮挡', () => {
    const wb = styleBlocks(source('components/pdf-reader/PdfReaderWorkbench.vue'))
    const rule =
      wb.match(
        /:global\(html\.is-android\s+\.view\.drawing-view:not\(\.is-fullscreen\)\s+\.reader-workbench\)\s*\{([^}]*)\}/
      )?.[1] ?? ''
    expect(rule).toMatch(/padding-top\s*:\s*62px/)
    expect(cssRule(wb, '.reader-workbench')).toMatch(/box-sizing\s*:\s*border-box/)
  })

  it('scoped 样式里的 :global(...) 必须包住整条选择器，不能泄漏到 html 根元素', () => {
    const bad = readEntries(['.vue'])
      .map(({ rel, text }) => {
        const css = styleBlocks(text).replace(/\/\*[\s\S]*?\*\//g, '')
        const leaked = /:global\((?:[^()]|\([^()]*\))*\)\s*[^\s{,]/.test(css)
        return leaked ? rel : ''
      })
      .filter(Boolean)
    expect(bad).toEqual([])
    // 自检：`:global(html.is-android) .route-drawer` 会把 drawer 的定位写到 <html> 上
    expect(/:global\((?:[^()]|\([^()]*\))*\)\s*[^\s{,]/.test(':global(html.is-android) .route-drawer {')).toBe(true)
    expect(/:global\((?:[^()]|\([^()]*\))*\)\s*[^\s{,]/.test(':global(html.is-android .route-drawer) {')).toBe(false)
  })

  it('守卫自检：滚动容器缺少 min-height: 0 时必须报错', () => {
    const broken = '.list { flex: 1; overflow: auto; }'
    expect(scrollRuleProblem(broken, '.list', 'Broken.vue')).toContain('min-height: 0')
    const fixed = '.list { flex: 1; min-height: 0; overflow-y: auto; }'
    expect(scrollRuleProblem(fixed, '.list', 'Fixed.vue')).toBeNull()
  })
})

describe('Android UI 守卫：数据表横向滚动与文本裁切', () => {
  it('物料 / 导线 / 连接配对表在窄屏下必须给出横向滚动宽度', () => {
    const bom = styleBlocks(source('components/harness/BomTable.vue'))
    expect(cssRule(bom, '.grid')).toMatch(/min-width\s*:\s*860px/)
    expect(cssRule(bom, '.bom-wrap')).toMatch(/overflow\s*:\s*auto/)

    const wire = styleBlocks(source('components/harness/WireTable.vue'))
    expect(cssRule(wire, '.grid')).toMatch(/min-width\s*:\s*1360px/)
    expect(cssRule(wire, '.wire-scroll')).toMatch(/overflow\s*:\s*auto/)

    const conn = styleBlocks(source('components/harness/ConnectionPanel.vue'))
    expect(cssRule(conn, '.grid')).toMatch(/min-width\s*:\s*920px/)
    expect(cssRule(conn, '.grid-scroll')).toMatch(/overflow\s*:\s*auto/)
  })

  it('安卓触屏上表格文本允许换行，不靠省略号藏全文', () => {
    const bom = styleBlocks(source('components/harness/BomTable.vue'))
    expect(bom).toMatch(/html\.is-android\s+\.grid\s+td\.b-name,[\s\S]*?white-space:\s*normal/)
    expect(bom).toMatch(/html\.is-android\s+\.gapbar[\s\S]*?max-height:\s*min\(28vh,\s*200px\)/)
    expect(bom).toMatch(/html\.is-android\s+\.gapbar[\s\S]*?overflow-y:\s*auto/)

    const conn = styleBlocks(source('components/harness/ConnectionPanel.vue'))
    expect(conn).toMatch(/html\.is-android\s+\.blk-head[\s\S]*?flex-wrap:\s*wrap/)
    expect(conn).toMatch(/html\.is-android\s+\.blk-head\s+\.note[\s\S]*?white-space:\s*normal/)
    expect(conn).toMatch(/html\.is-android\s+\.grid\s+td\.lk-model[\s\S]*?white-space:\s*normal/)

    const extras = styleBlocks(source('components/harness/TreeExtrasPanel.vue'))
    expect(extras).toMatch(/html\.is-android\s+\.seg-table\s+th,[\s\S]*?white-space:\s*normal/)

    const pins = source('components/devices/DevicePinsPanel.css')
    expect(pins).toMatch(/html\.is-android\s+\.func-name,[\s\S]*?white-space:\s*normal/)
  })

  it('索引页结果表独立占满剩余高度，不与表头争高而被裁掉', () => {
    const index = source('views/IndexView.vue')
    expect(index).toMatch(/<div class="result-body">[\s\S]*?<el-table[\s\S]*?height="100%"/)
    expect(cssRule(styleBlocks(index), '.result-body')).toMatch(/flex\s*:\s*1[\s\S]*?min-height\s*:\s*0/)
  })
})

describe('Android UI 守卫：PDF 读图工作台紧凑布局', () => {
  it('安卓与窄屏默认收起两侧栏，侧栏改成遮罩抽屉并带关闭入口', () => {
    const workbench = source('components/pdf-reader/PdfReaderWorkbench.vue')
    expect(workbench).toContain('const compactLayout = ref(isAndroidClient() || matchesCompactQuery())')
    expect(workbench).toContain('const leftOpen = ref(!compactLayout.value)')
    expect(workbench).toContain('const rightOpen = ref(!compactLayout.value)')
    expect(workbench).toContain('class="rd-mask"')
    expect(workbench).toContain(':compact="compactLayout"')

    const left = styleBlocks(source('components/pdf-reader/PdfReaderCategoryPanel.vue'))
    const leftDrawer = cssRule(left, '.rd-left.is-drawer')
    expect(leftDrawer).toMatch(/position\s*:\s*absolute/)
    expect(leftDrawer).toMatch(/width\s*:\s*min\(56vw,\s*236px\)/)
    expect(left).toMatch(/\.rd-panel-close\s*\{/)
    expect(source('components/pdf-reader/PdfReaderCategoryPanel.vue')).toContain("@click=\"emit('close')\"")

    const right = styleBlocks(source('components/pdf-reader/PdfReaderDetailPanel.vue'))
    const rightDrawer = cssRule(right, '.rd-right.is-drawer')
    expect(rightDrawer).toMatch(/position\s*:\s*absolute/)
    expect(rightDrawer).toMatch(/width\s*:\s*min\(54vw,\s*248px\)/)
    expect(right).toMatch(/\.rd-panel-close\s*\{/)
    expect(source('components/pdf-reader/PdfReaderDetailPanel.vue')).toContain("@click=\"emit('close')\"")
  })

  it('小地图支持按住拖动并在安卓上缩小，不遮挡画布', () => {
    const stage = source('components/pdf-reader/PdfReaderCanvasStage.vue')
    expect(stage).toContain('@pointerdown.stop="onMinimapDown"')
    expect(stage).toContain('@pointermove.stop="stopPointer"')
    expect(stage).toContain('@pointerup.stop="stopPointer"')
    const style = styleBlocks(stage)
    expect(cssRule(style, '.rd-minimap')).toMatch(/touch-action\s*:\s*none/)
    expect(cssRule(style, '.rd-minimap')).toMatch(/cursor\s*:\s*grab/)
    expect(style).toMatch(
      /:global\(html\.is-android \.reader-workbench \.rd-minimap\)\s*\{[\s\S]*?width:\s*clamp\(70px,\s*9\.5vw,\s*98px\)/
    )
    expect(style).toMatch(
      /:global\(html\.is-android \.reader-workbench \.rd-zoom button\)\s*\{[^}]*height:\s*34px/
    )
    const minimap = source('composables/usePdfReaderMinimap.ts')
    expect(minimap).toContain("window.addEventListener('pointermove', onWindowMove, true)")
    expect(minimap).toContain("window.addEventListener('pointerup', onWindowEnd, true)")
  })

  it('紧凑抽屉的遮罩压住画布浮层，抽屉与顶栏依次在上，安卓触控按钮放大', () => {
    const workbench = source('components/pdf-reader/PdfReaderWorkbench.vue')
    const workbenchStyle = styleBlocks(workbench)
    const stageStyle = styleBlocks(source('components/pdf-reader/PdfReaderCanvasStage.vue'))
    const leftStyle = styleBlocks(source('components/pdf-reader/PdfReaderCategoryPanel.vue'))
    const rightStyle = styleBlocks(source('components/pdf-reader/PdfReaderDetailPanel.vue'))
    const topStyle = styleBlocks(source('components/pdf-reader/PdfReaderTopBar.vue'))
    const zOf = (style: string, selector: string): number =>
      Number(cssRule(style, selector).match(/z-index\s*:\s*(\d+)/)?.[1] ?? 0)

    const maskZ = zOf(workbenchStyle, '.rd-mask')
    const minimapZ = zOf(stageStyle, '.rd-minimap')
    const zoomZ = zOf(stageStyle, '.rd-zoom')
    const leftZ = zOf(leftStyle, '.rd-left.is-drawer')
    const rightZ = zOf(rightStyle, '.rd-right.is-drawer')
    const topZ = zOf(topStyle, '.rd-bar')
    expect(maskZ).toBeGreaterThan(Math.max(minimapZ, zoomZ))
    expect(leftZ).toBeGreaterThan(maskZ)
    expect(rightZ).toBeGreaterThan(maskZ)
    expect(topZ).toBeGreaterThan(Math.max(leftZ, rightZ))

    expect(leftStyle).toMatch(
      /:global\(html\.is-android \.reader-workbench \.rd-panel-close\)\s*\{[^}]*width:\s*36px[^}]*height:\s*36px/
    )
    expect(rightStyle).toMatch(
      /:global\(html\.is-android \.reader-workbench \.rd-panel-close\)\s*\{[^}]*width:\s*36px[^}]*height:\s*36px/
    )
    expect(topStyle).toMatch(
      /:global\(html\.is-android \.reader-workbench \.rd-bar \.rd-btn\)\s*\{[^}]*height:\s*34px/
    )
  })
})

describe('Android UI 实机清单', () => {
  it('仓库里保留下拉 / 浮层 / 滚动的真机验收清单', () => {
    const checklist = readFileSync(resolve(uiRoot, '../docs/android-ui-checklist.md'), 'utf8')
    expect(checklist).toContain('黑底白字')
    expect(checklist).toContain('显式逻辑导线')
    expect(checklist).toContain('线束清单')
    expect(checklist).toContain('竖屏')
    expect(checklist).toContain('横屏')
  })
})
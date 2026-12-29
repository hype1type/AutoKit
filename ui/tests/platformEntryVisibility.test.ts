/**
 * Android 隐藏桌面专属入口的源码护栏（`docs/platform-scope.md`）。
 *
 * 这些入口背后的命令在 `platform_guard::ANDROID_BLOCKED` 里被后端拦截；
 * 前端必须直接隐藏，而不是留给用户点了再报错。Windows 默认能力全开，
 * 新增 prop 一律用「只有显式为 false 才隐藏」的写法，避免误伤桌面与旧单测。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

function src(path: string): string {
  return readFileSync(resolve(__dirname, '../src', path), 'utf8')
}

describe('Android 隐藏桌面专属入口', () => {
  it('EntryForm 过滤桌面专属块类型，并在 Android 跳过脚本/宏列表', () => {
    const text = src('components/pages/EntryForm.vue')
    expect(text).toContain('visibleBlocks')
    expect(text).toContain("case '脚本'")
    expect(text).toContain("case 'CATIA宏'")
    expect(text).toContain("case 'BOM清单'")
    expect(text).toContain("case '三维线束'")
    expect(text).toContain("case '知识工程'")
    expect(text).toContain('isAndroidClient()')
    expect(text).toContain('buildEntrySections(visibleBlocks.value)')
  })

  it('标准件缩略图 / 知识工程产品图在 Android 不提供大图入口', () => {
    const parts = src('components/pages/PartsField.vue')
    expect(parts).toContain('canPreview')
    expect(parts).toContain('canPreview && openPreview()')
    const kb = src('components/pages/KbProductButton.vue')
    expect(kb).toContain('allowWindow')
    expect(kb).toContain('v-if="code && allowWindow !== false"')
    expect(kb).toContain("if (props.allowWindow === false) return")
  })

  it('附件块在 Android 隐藏打开 / 定位按钮', () => {
    const attach = src('components/pages/AttachField.vue')
    expect(attach).toContain('allowOpen')
    expect(attach).toContain('allowOpen !== false')
  })

  it('标题栏与置顶快捷键按桌面窗口能力关闭', () => {
    const bar = src('components/TitleBar.vue')
    expect(bar).toContain('isAndroidClient()')
    expect(bar).toContain('v-if="desktop"')
    // Android 没有原生 window 插件：拖动区属性只能在桌面端挂，否则触摸会报「Plugin window not initialized」
    expect(bar).toContain(':data-tauri-drag-region="desktop ? \'\' : null"')
    expect(bar).not.toContain('<header class="titlebar" data-tauri-drag-region>')
    const app = src('App.vue')
    expect(app).toContain('if (app.capabilities.desktopWindow) void app.toggleTopmost()')
  })

  it('Android 标准件目录隐藏框选裁剪（检查器按钮与画布 HUD 一起关）', () => {
    const view = src('views/CatalogView.vue')
    expect(view).toContain('const canCrop = computed(() => app.capabilities.imageCrop && !isAndroidClient())')
    expect(view).toContain(':can-crop="canCrop"')
    const detail = src('components/catalog/CatalogDetail.vue')
    expect(detail).toContain('v-if="canCrop !== false"')
    expect(detail).toContain('框选裁剪')
    const panel = src('components/catalog/SlotPanel.vue')
    expect(panel).toContain('if (!props.canCrop) return')
    expect(panel).toContain(':allow-crop="canCrop"')
    const hud = src('components/image/CanvasHud.vue')
    expect(hud).toContain('v-if="allowCrop !== false"')
  })

  it('设置页在 Android 隐藏窗口行为开关与打开目录按钮', () => {
    const look = src('components/settings/LookPane.vue')
    expect(look).toContain('desktopWindow')
    expect(look).toContain('v-if="desktopWindow !== false"')
    const view = src('views/SettingsView.vue')
    expect(view).toContain('v-if="caps.folderReveal"')
    expect(view).toContain('if (caps.value.catia) await loadMacroDir()')
  })

  it('Android 冷启动先等 AppState 就绪，再挂载工具页', () => {
    const store = src('stores/app.ts')
    expect(store).toContain('await waitForBackendReady(() => appReady())')
    expect(store).toContain('this.booted = true')
    const app = src('App.vue')
    expect(app).toContain('v-if="app.booted"')
    expect(app).toContain('class="boot-mask"')
  })

  it('Android 触摸适配：长按合成右键、画布双指缩放、常显按钮与触摸帮助', () => {
    // 入口：main.ts 在 Android 上打标记并安装长按右键
    const main = src('main.ts')
    expect(main).toContain('markAndroidDocument(document, true)')
    expect(main).toContain('installLongPressContextMenu(document)')
    expect(src('ui/touch.ts')).toContain("pointerType !== 'touch'")

    // 各主要画布都接了双指缩放（原理图板 / 线束图 / 回路图 / 走向图 / 图片查看器）
    for (const file of [
      'components/schematic/SchematicBoardWorkbench.vue',
      'components/harness/HarnessBoardWorkbench.vue',
      'components/schematic/SchematicCanvas.vue',
      'components/harness/TreeCanvas.vue',
      'components/ImageCanvas.vue'
    ]) {
      expect(src(file)).toContain('usePinchZoom(')
    }

    // 触摸屏没有 hover：悬停才出现的按钮常显，拖边 / 把手加宽
    expect(src('components/harness/ConnectorNav.vue')).toContain('html.is-android .entry .acts')
    expect(src('components/sidebar/SidebarHandle.vue')).toContain('html.is-android .handle')
    expect(src('components/schematic/SchematicBoardRight.css')).toContain('html.is-android .panel-resize')
    expect(src('components/harness/HarnessBoardWorkbench.css')).toContain('html.is-android .hb-inspector-resize')
    // 走向并入节点模块后不再用底部分隔条；窄屏 / 平板改成覆盖式右侧抽屉。
    const routePanel = src('components/nodes/NodeTopologyPanel.vue')
    expect(routePanel).toContain('.route-drawer')
    expect(routePanel).toContain('width: min(340px, 86%)')

    // 帮助与状态栏按平台换成触摸说明；Android 有可点的帮助入口
    expect(src('components/HelpDialog.vue')).toContain('ANDROID_GROUPS')
    expect(src('components/HelpDialog.vue')).toContain('isAndroidClient()')
    expect(src('App.vue')).toContain('@click="showHelp = true"')

    // 条目拖拽排序在触摸下必须长按才进入拖动，避免竖滑列表误拖
    expect(src('composables/useEntryDrag.ts')).toContain('TOUCH_HOLD_MS')
  })
})
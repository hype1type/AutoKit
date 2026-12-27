import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { getCurrentWindow } from '@tauri-apps/api/window'

import ElementPlus from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import 'element-plus/dist/index.css'
// 深色主题的 CSS 变量（Element Plus 官方方案：给 <html> 挂 .dark）
import 'element-plus/theme-chalk/dark/css-vars.css'

import App from './App.vue'
import PdfWindow from './PdfWindow.vue'
import ImageWindow from './ImageWindow.vue'
import BoardWindow from './BoardWindow.vue'
import SchematicWindow from './SchematicWindow.vue'
import TreeWindow from './TreeWindow.vue'
import './styles/tokens.css'
import './styles/base.css'
import './styles/components.css'
import './styles/android-pages.css'
import './styles/paper-workspace.css'
import './styles/data-sheet-d.css'
import { installErrorHandlers } from './ui/errors'
import { isAndroidClient } from './ui/platform'
import { installAndroidSelectMenu } from './ui/androidSelect'
import { installLongPressContextMenu, markAndroidDocument } from './ui/touch'

/**
 * 六个入口共用一份产物，按**窗口 label** 分流：
 * `main` 主窗口、`pdf` 取图、`image` 看大图、`board` 线束图、
 * `schematic` 原理图、`tree` 走向。
 *
 * 为什么不用 URL 参数：`WebviewUrl::App` 收的是 PathBuf，`index.html?window=pdf`
 * 里的查询串会被当成文件名的一部分，新窗口就停在 about:blank 了（实测过）。
 * 窗口 label 是 Tauri 注入的元数据，读它不额外要权限。
 */
const label = getCurrentWindow().label
// 主窗口是透明窗口（Win10 没有 DWM 圆角，窗口外轮廓由 CSS 的 .shell 圆角裁出来），
// 页面底色必须透掉；其他窗口仍是系统普通窗口，保持不透明底色，不能一起变透明。
if (label === 'main') document.documentElement.classList.add('win-main')
// Android 平板没有右键：给 <html> 挂标记（样式用），并把长按不动合成为右键菜单
if (isAndroidClient()) {
  markAndroidDocument(document, true)
  installLongPressContextMenu(document)
  // 原生 select 的系统弹层改不了样式：统一换成页面内浅色面板（所有页面一次生效）
  installAndroidSelectMenu(document)
}
const root =
  label === 'pdf'
    ? PdfWindow
    : label === 'image'
      ? ImageWindow
      : label === 'board'
        ? BoardWindow
        : label === 'schematic'
          ? SchematicWindow
          : label === 'tree'
            ? TreeWindow
            : App
const app = createApp(root)

app.use(createPinia())
// 组件库统一中文：日期选择、分页、弹窗按钮文案都是中文
app.use(ElementPlus, { locale: zhCn, size: 'small', zIndex: 3000 })
// 三道网必须在 mount 之前装：errorHandler 是配置项，挂载后再设就漏掉首屏渲染的异常
installErrorHandlers(app)
app.mount('#app')

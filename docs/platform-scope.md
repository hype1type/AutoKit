# 多端范围与 Android 方案

> 状态：范围已确认，按阶段落地。当前分支：`feat/multi-platform-prep`。
> 本文是平台裁剪的唯一口径；代码里的能力表由 `carre-core/src/platform.rs` 提供，
> 后端命令闸门与前端入口都按它判断。

## 1. 端定位

- **Windows**：完整工作台，保留桌面窗口、外部软件集成和全部数据工具。
- **Android**：共享核心的移动工作台，保留「汽车标准件可编辑」与「电气可编辑」两块，
  单窗口、触控适配。
- 框架：**Tauri 2 Mobile + 现有 Vue 3 / Vite 前端 + `carre-core`**，
  原生能力（权限、文件选择、分享、打印）用薄 Kotlin 桥接层补，不重写一套原生 UI。

## 2. 功能边界

| 模块 | Windows | Android | 说明 |
|---|---|---|---|
| 汽车标准件：解析、编号查询、目录、资料进度、接插件解析、端子查询 | 查看 + 检索 + 编辑 | **查看 + 检索 + 编辑** | 业务规则与写命令双端共用；依赖桌面文件选择器、Win32 剪贴板图片等桌面专属入口后续改走 Android 原生桥 |
| 电气：线束清单、图纸、器件、接插件库、符号库、反查、电源接地 | 完整编辑 | **完整编辑** | 移动端改单窗口和触控交互，业务规则共用 `carre-core` |
| 数据工具：数据模板、自建数据页、数据工具台、回收站 | 开启 | **不提供** | Android 隐藏分组和数据工具台；设置入口仍保留 |
| 设置 | 全部 | 通用 + 数据根目录 | Android 隐藏 Python、CATIA、桌面窗口等 Windows 专属项 |
| 独立窗口 | 支持 | **不支持** | Android 只有主窗口，PDF 取图/图纸/大图检查器等改成窗口内页面或弹层 |
| CATIA、知识工程/Python、WebView2 打印 | 支持 | **不支持** | Android 不注册命令，前端不显示 |
| Windows 资源管理器定位、Win32 剪贴板图片 | 支持 | **不支持** | Android 用系统分享/剪贴板能力替代（后续接 Kotlin 桥） |
| 标准件图片框选裁剪 | 支持 | **隐藏** | 安卓只保留查看、选图挂图、交换槽位；`imageCrop` 为 false |
| 平板顶部系统状态栏 | 按系统 | **隐藏** | `MainActivity` 全屏隐藏状态栏（时间/电量/Wi-Fi），顶部下滑可临时呼出 |
| 数据根目录 | **可自定义** | **可自定义** | 两端均可在设置中修改，修改后重启生效 |

能力表字段（`PlatformCapabilities`）：

- `standardParts`: 双端均为 `readWrite`（字段保留，前端按能力判断）
- `electrical`: `readOnly` / `readWrite`
- `dataTools`、`multiWindow`、`customDataRoot`
- `catia`、`pythonKb`、`nativePrint`、`folderReveal`、`clipboardImage`、`imageCrop`、`desktopWindow`

## 3. 数据根目录（方案 1）

两端都把“用户选择的数据根”存成数据根之外的启动配置 `bootstrap.json`：

- Windows：Tauri 的 `app_config_dir()` 下，通常为 `%APPDATA%\com.carre.toolbox\bootstrap.json`
- Android：应用内部配置目录（不在数据根内）

规则：

1. 启动时先读 `bootstrap.json`，有有效 `dataRoot` 就 `paths::init_with(root)`，再迁移/记日志/建 `AppState`。
2. Windows 没配置时保持原有行为（`CARRE_HOME` / 程序目录探测），不破坏便携模式。
3. Android 没配置时默认用 Tauri `app_data_dir()`，其下仍按 `carre/` 目录布局存放。
4. 设置里改数据根目录只写 `bootstrap.json`，提示重启，不在运行中热切换（`paths` 是进程级 `OnceLock`）。
5. Android 按方案 1 申请「所有文件访问权限」，自定义目录使用真实文件系统路径，
   `carre-core` 继续用 `std::fs`；后续用应用内目录浏览器/原生桥选择目录并校验可写。

## 4. 平台拆分实现

- `carre-core`：纯业务 + `platform` 能力模型，不含平台 UI/系统调用。
- `carre-tauri`：
  - `data_root`：启动配置读写的纯函数与测试。
  - `commands::platform_guard`：Android 下只拦截桌面专属命令（资源管理器、多窗口、CATIA、Python 知识工程、原生打印、Win32 剪贴板图片）；汽车标准件与电气的写操作全部放行。
  - `lib.rs`：补 Tauri 2 移动端入口；单实例、窗口几何、Win 边框等桌面能力条件编译。
- `ui`：
  - `AppInfo` 带 `platform + capabilities`。
  - `ui/platform.ts`：能力兜底、工具入口过滤、路径展示分隔符拼接；侧栏/数据工具台按能力隐藏，
    Android 不加载数据页、不显示回收站和窗口置顶。
  - 只读交互闸门只由离线注册状态触发；汽车标准件与电气在 Android 上均可编辑。
  - 设置页「关于」增加数据根目录卡片（显示当前 / 下次启动根目录，选择目录后写 bootstrap 并提示重启）；
    Android 设置保留外观、端子代号、线束代号、接插件代号、线束颜色、关于（数据根 / 注册），
    跳过 Python/CATIA 桌面命令，仅隐藏路径 / 数据 / 清理桌面目录页（`settingsForm.ts` 的 `visibleTabs`）。

## 5. 当前进度（Phase 2：Android 工程与薄桥）

- **已完成**
  1. **Android 工程与构建**：`crates/carre-tauri/gen/android` 已生成（包名 `com.carre.toolbox`，
     `minSdk 30` / `compileSdk 37` / `targetSdk 37`，arm64）。Windows 端用
     `./scripts/android.ps1` 可一键出 arm64 Debug APK；本机未开开发人员模式、无符号链接权限时，
     脚本会自动退化为“复制 .so + Gradle 打包”。APK 输出在
     `crates/carre-tauri/gen/android/app/build/outputs/apk/arm64/debug/app-arm64-debug.apk`。
  2. **Android 桌面 API 适配**：独立窗口相关调用（`unminimize` / `center` / `set_always_on_top`）
     全部加 `cfg(not(target_os = "android"))`，Android Rust 库可编译且无警告；桌面行为不变。
  3. **Kotlin 薄桥**（`AutokitPlugin.kt` + `crates/carre-tauri/src/mobile.rs`）：
     - 申请 / 查询 `MANAGE_EXTERNAL_STORAGE`（所有文件访问权限）；
     - 系统目录选择器（SAF `ACTION_OPEN_DOCUMENT_TREE`）并把 tree URI 还原为
       `/storage/...` 真实路径，供 core 继续用 `std::fs`；
     - 设置页数据根按钮在 Android 先查权限、未授权时跳系统授权页，授权后再调原生目录选择。
  4. **Android 机器码**：`MainActivity` 启动早期把 `ANDROID_ID` 写入应用私有目录，
     Rust 启动时注入 `carre-core::license::set_platform_device_id`，Android 指纹首位用
     `ANDROID_ID` 取代 Windows 卷序列号；Windows 机器码算法与历史注册码保持完全不变。
  5. **图标依赖**：`crates/carre-tauri/icons/icon.png`（128×128，由 `assets/autokit.ico` 转出）
     供 Tauri 移动端构建使用。
  6. **Android 隐藏桌面专属入口**（不只靠后端拦截报错）：
     - 标题栏窗口控制、`Ctrl+T` 置顶、帮助里的窗口/剪贴板/数据页快捷键；设置「外观」里
       置顶、跟随鼠标屏幕、监听剪贴板三个开关按 `desktopWindow` 隐藏；打开备份/数据/配置/日志目录
       按钮按 `folderReveal` 隐藏；启动时不再在 Android 调 `kb_*` / 脚本目录 / CATIA 宏命令。
     - 标准件目录「PDF 取图」「打开文件夹」「看大图」、右键与双击预览、槽位粘贴/复制图片
       （`clipboardImage` 关闭）全部隐藏；原理图与线束图的「独立窗口」入口隐藏。
     - 数据页 / 模板里的桌面专属块不渲染：`脚本` 需 `pythonKb`，`CATIA宏` / `BOM清单` /
       `三维线束` 需 `catia`，`知识工程` 需两者；标准件缩略图与知识工程「产品」大图不提供
       放大入口；附件块隐藏本机打开/定位按钮。
     - 前端新增 `isAndroidClient()`，在 `app_info` 回包前压住桌面入口；源码护栏见
       `ui/tests/platformEntryVisibility.test.ts`。
     - Android 标题栏不再挂 `data-tauri-drag-region`（Tauri 触摸拖动会调 `plugin:window|start_dragging`，
       安卓没有该原生插件，会报「Plugin window not initialized」）；`MainActivity` 全屏隐藏顶部状态栏。
     - Android 冷启动时 WebView 可能早于 Rust `setup` 完成：前端启动先轮询 `app_ready`（带
       `State<AppState>`）成功后才挂载工具页，避免解析页抢跑 `parser_config` 报
       `state not managed for field state`。
  7. **Android 触摸交互适配**（`ui/touch.ts`、`composables/usePinchZoom.ts`、`ui/pinch.ts`）：
     - **长按 = 右键**：`main.ts` 在 Android 上给 `<html>` 挂 `is-android` 并安装
       `installLongPressContextMenu` —— 触摸按住 480ms 不动（移动超过 12px / 抬手取消）合成一次
       `contextmenu` 派发到指下元素，原理图节点 / 空白处、线束图节点 / 边 / 导线、条目 / 标准件
       右键菜单原样生效；同时拦截 WebView 自带的原生右键避免重复，触发后短暂吞掉 click。
     - **双指缩放 / 平移**：`usePinchZoom` 接入原理图板、线束图工作台、回路图画布、走向画布、
       标准件图片查看器；捏合以两指中点为锚缩放，同时跟随中点位移平移；第二指落下即取消单指的
       平移 / 拖节点 / 框选。缩放数学在 `ui/pinch.ts`（纯函数，有单测）。
     - **没有 hover 的补偿**：`html.is-android` 下接插件导航的操作按钮常显、侧栏全隐藏把手常显并
       加宽到 30px；原理图 / 线束图检查器拖边 7→14px，树编辑器横向分割条 11→20px。
     - **拖拽排序防误触**：`useEntryDrag` 在触摸指针下需长按 320ms 才进入拖动，长按前滑动按滚动处理。
     - **文案与帮助**：Android 状态栏把 `F1 快捷键` 换成可点的「帮助」，`HelpDialog` 改为触摸操作说明
       （单指平移 / 双指缩放 / 长按菜单）；侧栏提示去掉 `Ctrl+\` 的说法。
     - **不再整页缩放**：`ui/index.html` viewport 加 `maximum-scale=1.0, user-scalable=no`；
       `html.is-android` 下 `touch-action: pan-x pan-y` 且禁止 overscroll；各画板 SVG / 画布单独
       `touch-action: none`，捏合只作用于画板，不带动整个软件缩放。
     - **长按菜单让开触点**：Android 上 `ContextMenu` 用 `placeTouchMenu`（水平居中于触点、优先落在
       触点下方 `16px`，下方放不下翻到上方并夹进视口），遮罩打开后 350ms 内忽略关闭；触摸按住超过
       抑制窗口再抬手时，click 抑制从抬手时刻重新计时；触摸期间 WebView 原生 `contextmenu` 在捕获阶段
       就地 `preventDefault + stopPropagation`（外接鼠标右键照常放行）。
     - **画板全屏**：`app.boardFullscreen` 控制外壳隐藏侧栏 / 标题栏 / 状态栏，原理图工作台 / 回路图 /
       线束图工作台可一键进入 / 退出全屏（切板块、切模式、卸载时自动复位）；线束图全屏复用同一状态，
       不再用 `position: fixed` 以避开祖先 zoom 尺寸问题。
     - **平板工具栏**：原理图板 / 回路图 / 线束图工具栏在 Android 下改为单行横滑（或两行）大按钮，
       低频操作收进底部「更多」面板（`MoreSheet.vue` + `ui/toolbarActions.ts`）；桌面模板保持原样。
     - **Android UI 回归门**：原生 `<select>` / `<datalist>` 禁止回归（`appSelect.test.ts`），
       高 z-index 浮层里的 Element Plus 下拉必须抬高层级（`androidUiGuard.test.ts`），
       线束清单滚动高度链由同一守卫覆盖；每次打 APK / Release 前按
       `docs/android-ui-checklist.md` 在真机竖屏、横屏、小高度窗口逐项过一遍。
- **尚未完成（后续阶段）**
  1. **Kotlin 薄桥扩展**：系统分享、系统打印、URI 复制到本地临时文件；解析配置 / 附件导入等
     仍使用桌面文件对话框的入口在 Android 上需要改走 SAF。
  2. **移动端 UI**：单窗口替代独立窗口（PDF 取图、图纸、大图检查器改为页内/弹层）、
     触控画布与侧栏抽屉、窄屏布局、回退键行为。
  3. **打包与品牌**：正式启动图标 / 自适应图标与启动页（当前仍是模板图标，需再用品牌图标跑
     Tauri icon 生成）；Release 签名、包体精简（Debug APK 约 360 MB 因未裁调试符号，Release 会小很多）。
  4. **真机验证**：已完成真机启动、数据根权限与目录选择、重启生效、机器码与注册、电气编辑，
     以及标准件解析后的历史写入与「标记已录入」写盘（`marks.json` 持久化）。

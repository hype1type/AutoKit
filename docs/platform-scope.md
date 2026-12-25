# 多端范围与 Android 方案

> 状态：范围已确认，按阶段落地。当前分支：`feat/multi-platform-prep`。
> 本文是平台裁剪的唯一口径；代码里的能力表由 `carre-core/src/platform.rs` 提供，
> 后端命令闸门与前端入口都按它判断。

## 1. 端定位

- **Windows**：完整工作台，保留桌面窗口、外部软件集成和全部数据工具。
- **Android**：共享核心的移动工作台，只保留「标准件只读」与「电气可编辑」两块，
  单窗口、触控适配。
- 框架：**Tauri 2 Mobile + 现有 Vue 3 / Vite 前端 + `carre-core`**，
  原生能力（权限、文件选择、分享、打印）用薄 Kotlin 桥接层补，不重写一套原生 UI。

## 2. 功能边界

| 模块 | Windows | Android | 说明 |
|---|---|---|---|
| 汽车标准件：解析、编号查询、目录、资料进度、接插件解析、端子查询 | 查看 + 检索 + 编辑 | **只读查看 + 检索** | Android 不开放写入：目录编辑、分组、挂图/裁剪/旋转、附件、校核文件、解析配置/历史、代号册保存等 |
| 电气：线束清单、图纸、器件、电器库、符号库、反查、电源接地 | 完整编辑 | **完整编辑** | 移动端改单窗口和触控交互，业务规则共用 `carre-core` |
| 数据工具：数据模板、自建数据页、数据工具台、回收站 | 开启 | **不提供** | Android 隐藏分组和数据工具台；设置入口仍保留 |
| 设置 | 全部 | 通用 + 数据根目录 | Android 隐藏 Python、CATIA、桌面窗口等 Windows 专属项 |
| 独立窗口 | 支持 | **不支持** | Android 只有主窗口，PDF 取图/图纸/大图检查器等改成窗口内页面或弹层 |
| CATIA、知识工程/Python、WebView2 打印 | 支持 | **不支持** | Android 不注册命令，前端不显示 |
| Windows 资源管理器定位、Win32 剪贴板图片 | 支持 | **不支持** | Android 用系统分享/剪贴板能力替代（后续接 Kotlin 桥） |
| 数据根目录 | **可自定义** | **可自定义** | 两端均可在设置中修改，修改后重启生效 |

能力表字段（`PlatformCapabilities`）：

- `standardParts`: `readOnly` / `readWrite`
- `electrical`: `readOnly` / `readWrite`
- `dataTools`、`multiWindow`、`customDataRoot`
- `catia`、`pythonKb`、`nativePrint`、`folderReveal`、`clipboardImage`、`desktopWindow`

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
  - `commands::platform_guard`：Android 下拦截标准件写命令和桌面专属命令，统一返回只读提示。
  - `lib.rs`：补 Tauri 2 移动端入口；单实例、窗口几何、Win 边框等桌面能力条件编译。
- `ui`：
  - `AppInfo` 带 `platform + capabilities`。
  - `ui/platform.ts`：能力兜底、工具入口过滤、标准件只读判定；侧栏/数据工具台按能力隐藏，
    Android 不加载数据页、不显示回收站和窗口置顶。
  - 标准件只读：复用现有离线只读交互闸门，但只在 Android 且当前工具属于标准件组时生效，
    电气页照常编辑；顶部显示只读原因，后端 `platform_guard` 做第二道保险。
  - 设置页「关于」增加数据根目录卡片（显示当前 / 下次启动根目录，选择目录后写 bootstrap 并提示重启）；
    Android 设置只保留外观、线束颜色、关于（数据根 / 注册），跳过 Python/CATIA 桌面命令。

## 5. 当前进度（Phase 1 基础改造）

- 已完成并通过 Windows 侧单测：核心能力模型、数据根 bootstrap 启动、`app_info` 能力字段、
  数据根读写命令、Android 命令闸门、前端工具/设置过滤、标准件组只读交互闸门、数据根设置 UI。
- 尚未完成（后续阶段）：
  1. **Android 工程与构建**：本机无 JDK / Android SDK / NDK，`tauri android init` 与 APK 未执行；
     装好工具链后生成 `src-tauri/gen/android`，再接 Kotlin 桥。
  2. **Kotlin 薄桥**：所有文件访问权限（`MANAGE_EXTERNAL_STORAGE` / SAF 权限申请）、
     原生目录选择、系统分享、系统打印、URI 复制到本地临时文件。
  3. **移动端 UI**：单窗口替代独立窗口（PDF 取图、图纸、大图检查器改为页内/弹层）、
     触控画布与侧栏抽屉、窄屏布局。
  4. **平台细节**：Android 当前数据根默认 `app_data_dir()`；注册机器码需换 Android 设备标识；
     打包签名、图标/启动页、回退键行为。
  5. **真机验证**：需要 Android 设备或模拟器验证标准件只读、电气编辑与数据根切换重启生效。
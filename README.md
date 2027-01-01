# 汽车工具箱（AutoKit）

面向汽车电器设计与线束开发的离线工具集，覆盖汽车标准件查询与维护、接插件/端子代号解析、接插件库、线束项目设计、原理图与线束图绘制等日常工作。软件中文名为「汽车工具箱」，英文标识为 AutoKit。

同一套业务核心同时运行在两种终端上：

- **Windows**：完整工作台，保留桌面窗口、CATIA / Python / PDF 等桌面集成和全部数据工具。
- **Android 平板**：触控适配的移动工作台，完整保留「汽车标准件」与「电气」两大核心模块，支持双端共用同一份数据。

界面基于 Tauri 2 + Vue 3 + TypeScript + Vite + Element Plus，业务逻辑集中在纯 Rust 核心库 `carre-core` 中。

---

## 功能概览

### 汽车标准件（Windows / Android）

- **标准件解析**：按模板规则解析编号，自动拆分标准号、规格、材质等信息。
- **编号查询**：按编号快速定位标准件、规格和对应图纸/图片。
- **标准件目录**：标准件库浏览、检索、编辑、分组；规格分片与图片槽位；资料覆盖度统计；编辑历史。
- **资料进度**：按分组查看编号完成情况，维护资料覆盖状态与校核文件。
- **接插件解析**：按厂商规则解析接插件型号。
- **端子查询**：按公司代号册检索端子代号、功能名与规格。
- **代号册管理**：端子代号、线束代号、接插件代号三类代号册的新建、导入、查询与维护。

### 电气与线束（Windows / Android）

- **线束项目**：项目、器件、逻辑导线、电源分配、接地与线束数据。
- **线束清单**：接插件、孔位、导线、物料、走向结构与完成度。
- **图纸工作台**：器件原理图、A3 图纸、泳道图、功能接口图、原理图绘制、接线图和线束图；Android 端提供单窗口、触控缩放与画板全屏。
- **器件**：项目级器件管理、功能端口、符号绑定与电气信息推导。
- **接插件库**：端子、护套、防水栓、盲堵等厂家件库；侧栏展示物料在项目线束里的使用关系（护套直接引用 + 端子等 BOM 推导使用），保存前预览 BOM 用量与缺口变化；MCP 支持在线查询 DJ（中线网）/ AMP（TE）资料并映射到现有字段补全信息。
- **符号库**：内置 GB/T 4728 常用符号及自定义符号。
- **反查**：图号、线束编号与页码互查。
- **电源接地**：保险丝、配电盒槽位、电源链路与接地管理。
- **规则中心**：只读预览下一接插件编号 / 导线线号 / 器件位号（与新建共用 core 规则），并跨线束汇总电气规则检查（ERC）问题，按规则 ID、严重级别与对象定位展示修复提示。

### 数据工具（仅 Windows）

- 数据模板与自建数据页（自定义字段、复合块、表格块、交叉引用、附件、脚本、CATIA 宏、三维线束、知识工程读取、BOM 清单等）。
- 数据工具台与回收站。

### 桌面集成（仅 Windows）

- CATIA COM 读取：BOM 清单、三维线束、电气线束结构、CATIA 宏。
- 知识工程 / Python 参数读取。
- PDF 取图、独立窗口、原生打印、资源管理器定位、Win32 剪贴板图片。

### 设置与数据根目录（Windows / Android）

- 外观布局、主题、字号。
- 端子 / 线束 / 接插件代号册与线束颜色。
- 数据根目录：双端均可自定义，修改后写入启动配置，重启生效。
- 授权注册与关于信息。

---

## 平台差异

能力口径由 `crates/carre-core/src/platform.rs` 统一定义，后端命令闸门与前端入口都按能力表过滤。

| 模块 / 能力 | Windows | Android |
|---|---|---|
| 汽车标准件（查看 / 检索 / 编辑） | 支持 | 支持 |
| 电气与线束（查看 / 编辑） | 支持 | 支持 |
| 数据模板、自建数据页、数据工具台、回收站 | 支持 | 不提供 |
| 数据根目录自定义 | 支持 | 支持 |
| 独立窗口 / 多窗口 | 支持 | 不支持 |
| 出图导出 / 原生打印 | 支持 | 不提供 |
| CATIA、Python 知识工程 | 支持 | 不支持 |
| PDF 取图、资源管理器定位、Win32 剪贴板图片 | 支持 | 不支持 |
| 标准件图片框选裁剪 | 支持 | 隐藏（保留查看、挂图、交换槽位） |
| 顶部系统状态栏 | 系统默认 | 全屏隐藏 |
| 触控交互 | 鼠标 / 键盘 | 单指平移、双指缩放、长按右键、画板全屏 |

更完整的平台裁剪说明见 [`docs/platform-scope.md`](docs/platform-scope.md)。

---

## 数据目录与存储

### 目录布局

数据根目录下固定使用 `carre/` 布局：

```text
<数据根>/
└── carre/
    ├── config/                 配置与运行状态
    │   ├── config.json
    │   ├── marks.json          解析 / 录入标记
    │   ├── history.json
    │   ├── license.json
    │   ├── pdf_prefs.json
    │   ├── image_rotation.json
    │   ├── terminal.json       当前端子代号册
    │   ├── harness-code.json   当前线束代号册
    │   └── connector-code.json 当前接插件代号册
    ├── data/
    │   ├── autokit.db          SQLite 主数据库
    │   ├── pages/              数据页与条目（JSON）
    │   ├── templates/          数据模板（JSON）
    │   ├── specs/              规格分片与图片
    │   ├── checks/             校核文件与历史（JSON）
    │   ├── symbol_library.json 自定义符号库
    │   ├── ui_extra.json       本机界面偏好
    │   └── harness/            线束历史快照与回收站快照（JSON）
    ├── logs/                   运行日志与崩溃日志
    ├── assets/                 应用资源
    └── backups/                整库备份
```

### SQLite 存储范围

`carre/data/autokit.db` 是下列数据的唯一运行期权威来源：

- 标准件库、分组覆盖、共享分组、目录编辑历史。
- 接插件库。
- 三类代号册（端子 / 线束 / 接插件）。
- 线束项目全量数据：项目、器件、逻辑导线、电源分配、保险丝、接地、线束、版本记录、图纸信息、版面、接插件、孔位、导线等。
- `ui_extra` 中的业务状态（当前项目、条目/模板分组与排序、标题块、图纸布局与锁定、线束域颜色等，落在 `ui_kv`）。

Schema 版本存放在 SQLite `PRAGMA user_version`（当前为 `3`），程序拒绝打开或写入高于本机版本的数据库。写事务统一使用 `BEGIN IMMEDIATE`，首次启动时会按迁移标记执行一次旧 JSON 数据的迁移。

仍保留 JSON / 文件存储的数据：

- 配置、运行标记、授权与当前代号册选择。
- 数据页、数据模板、规格分片与图片、校核表、自定义符号库。
- 本机界面偏好（`ui_extra.json`）。
- 线束版本历史与回收站快照。
- 旧 JSON 数据仅保留作首次迁移源或兼容兜底，不再作为运行期写入路径。

> `data/standard_parts.json` 目前仍被用作 Windows 数据根探测标记和数据库异常时的回退数据，请勿直接删除；`page_groups.json`、`connector_library.json` 同样仍保留兜底读取。

### 数据根目录

用户选择的数据根通过数据根之外的启动配置 `bootstrap.json` 保存：

- Windows：`%APPDATA%\com.carre.toolbox\bootstrap.json`，未配置时沿用 `CARRE_HOME` / 程序目录探测。
- Android：应用内部配置目录，未配置时默认使用 Tauri `app_data_dir()`；自定义外部目录时通过系统目录选择器指定真实路径，并申请所有文件访问权限。

修改数据根目录不会热切换，重启后生效。

### 备份

备份为真实文件备份，不是“列一份清单”：

1. 先对 `autokit.db` 执行 `PRAGMA wal_checkpoint(TRUNCATE)`，把 WAL 并回主库。
2. 将 `carre/data` 和 `carre/config` 复制到 `carre/backups/<标签-时间戳>/`。
3. 跳过 `logs`、`assets`、`backups`、`.trash`、数据库 WAL/SHM 临时文件、`.tmp` / `.importing` 临时文件以及 `config/ai.json`。
4. 还原前自动生成一份「还原前-时间戳」安全备份。

---

## 仓库结构

```text
crates/
├── carre-core/               纯 Rust 业务核心：数据模型、规则、持久化、解析、SQLite、平台能力
└── carre-tauri/              Tauri 命令层与平台适配
    ├── src/commands/         按领域拆分的 IPC 命令
    ├── src/db/               启动迁移、备份与数据库辅助
    ├── src/mobile.rs         Android 原生桥（权限 / 目录选择 / 设备标识）
    └── gen/android/          Android 工程（Gradle）
ui/                           Vue 3 + TypeScript 前端（Vite 构建，产物内嵌进 Tauri）
  ├── src/views/              业务页面
  ├── src/components/         组件
  ├── src/composables/        状态与交互逻辑
  ├── src/ui/                 纯函数与通用工具
  └── tests/                  前端单元测试
scripts/                      构建、运行、检查、Android 打包脚本
docs/                         设计与模型文档
testdata/                     跨端测试夹具
AGENTS.md                     仓库唯一开发规范
```

---

## 环境要求

### 通用

- Rust `1.85+`（当前工作区使用 stable 工具链）。
- Node.js `20+`，使用 pnpm（可用 `corepack pnpm`）。
- Windows 构建需要 Visual Studio C++ 构建工具和 WebView2。
- Android 构建需要：Android SDK、NDK、JDK 17、Rust `aarch64-linux-android` 目标，以及可用的 `adb`。

首次构建前端依赖：

```powershell
cd ui
pnpm install
```

---

## 构建与运行

以下命令在仓库根目录执行（PowerShell）。

### Windows

```powershell
# Debug 构建（内嵌前端，产物 target\debug\AutoKit.exe）
.\scripts\build.ps1 -DebugBuild

# 指定数据根运行 Debug 程序
.\scripts\run.ps1 -Home "D:\CarRe"

# Release 构建 + NSIS 安装包
.\scripts\build.ps1

# 只构建 Release exe，不生成安装包
.\scripts\build.ps1 -NoBundle

# 运行 Release
.\scripts\run.ps1 -Release
```

`build.ps1` 会先构建 `ui/dist`，再调用 Tauri 编译，因为 Tauri 在编译期内嵌前端资源，顺序不能反。

### Android

```powershell
# 构建 arm64 Debug APK
.\scripts\android.ps1

# 构建 arm64 Release APK
.\scripts\android.ps1 -Release

# 安装到已连接设备
adb install -r .\crates\carre-tauri\gen\android\app\build\outputs\apk\arm64\debug\app-arm64-debug.apk
```

如果 Windows 未开启开发人员模式、没有创建符号链接的权限，`android.ps1` 会自动退化为复制 `.so` + Gradle 打包。

---

## 检查与测试

```powershell
# 完整检查门：Rust 单测、命令层测试、端到端测试、前端单测、类型检查、前端构建
.\scripts\check.ps1

# 跳过端到端测试，适合快速回归
.\scripts\check.ps1 -Fast
```

按需单独运行：

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p carre-core --quiet
cargo test -p carre-tauri --lib --quiet
cargo test -p carre-tauri --tests --quiet

cd ui
node .\node_modules\vitest\vitest.mjs run --reporter=dot
node .\node_modules\vue-tsc\bin\vue-tsc.js --noEmit
```

---

## 开发约定

动手前请先阅读 [`AGENTS.md`](AGENTS.md)，它是仓库唯一开发规范，下面是几条硬边界：

- `carre-core` 是纯领域层，禁止依赖 `tauri`，业务规则不放在命令层或前端。
- 碰 COM 的命令必须使用 `async`，避免破坏 WebView2 线程模型。
- 删除用户文件只能进回收站，不允许直接 `remove_file` / `remove_dir_all` 删除数据目录内容。
- 线束 / 器件 / 电源分配按项目隔离，路径和存储必须带项目上下文，复用只能派生不能共享。
- 页面与模板的修改走 `update` 锁内更新，不自行 `load` 后 `save`；破坏性操作前先备份。
- 数据目录的写入统一经过 `carre-core`，命令层不直接 `fs::write`。
- 新块类型走 `BlockKind` 注册表，前端通过 `ui/blockKinds.ts` 扩展，不手工维护多份白名单。
- 前后端各只有一份搜索语法实现（`ui/src/ui/query.ts` 与 `crates/carre-tauri/src/query.rs`），改一侧必须同步另一侧并更新 `testdata/query_cases.json`。
- 新增 / 修改代码后通过 `scripts/check.ps1`，并同步受影响的文档与 `AGENTS.md` 现状记录。

---

## 相关文档

- [`docs/user-guide.md`](docs/user-guide.md)：面向 Windows / Android 用户的 AutoKit 使用指南（安装注册、各业务模块操作、备份同步与平台差异）
- [`AGENTS.md`](AGENTS.md)：开发规范、分层、数据安全与验证流程
- [`docs/platform-scope.md`](docs/platform-scope.md)：Windows / Android 平台边界与 Android 实现
- [`docs/harness-model.md`](docs/harness-model.md)：线束数据模型契约
- [`docs/harness-architecture.md`](docs/harness-architecture.md)：线束架构设计
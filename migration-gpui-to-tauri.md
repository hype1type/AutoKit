# CarRe 迁移架构文档：gpui → Tauri 2

> 本文档是**唯一权威的迁移执行规范**。任何执行迁移的 AI / 开发者必须严格按本文档
> 的阶段、边界和验收标准来做，不得擅自扩大范围或重写不在范围内的代码。
>
> 版本：v1.1（基于代码现状 2026-11-01，补充技术栈选型）
> 状态：待评审 → 评审通过后按阶段执行
>
> **技术栈（已定，不可替换）**：桌面壳 Tauri（Rust 后端）· 前端 Vue 3 + Vite（极简，
> 禁止重型 UI 库）· 核心表格组件 `@virt-table/vanilla`（虚拟滚动 + 合并单元格 + 固定行列）。

---

## 0. 现状基线（迁移前必须知道的数字）

| 项目 | 规模 | 迁移策略 |
|---|---|---|
| `carre-core` | 14,304 行，26 个模块 | **原样保留，零改动** |
| `carre-app` | 32,131 行，59 个文件 | **重写为前端 + 薄 Rust 层** |
| 其中 `platform/imp_windows.rs` | 1,039 行 Win32 | 大部分改为 Tauri 能力/插件 |
| 其中 `image_view/`、`editor/` | 自绘组件 | 改为前端 canvas / DOM |

关键结论：**业务逻辑全部在 `carre-core`，UI 全部在 `carre-app`**。二者边界清晰，
core 不依赖 gpui（可单测、纯函数 + serde）。迁移 = 保留 core，重写 app 的 UI 外壳。

---

## 1. 目标架构

```
carre/                          ← 仓库根（数据目录约定不变）
├── crates/
│   ├── carre-core/             ← 原样保留（14k 行，零改动）
│   └── carre-tauri/            ← 新：Tauri 后端（command 层）
│       ├── src/
│       │   ├── main.rs         ← Tauri 入口 + 单实例 + panic 日志
│       │   ├── lib.rs          ← tauri::Builder + invoke_handler
│       │   ├── commands/       ← 每个 command 文件对应一个 core 领域
│       │   │   ├── catalog.rs  ← 目录/规格/图片
│       │   │   ├── parser.rs   ← 编号解析
│       │   │   ├── pages.rs    ← 数据页/条目/表格
│       │   │   ├── template.rs ← 模板
│       │   │   ├── settings.rs ← 配置/历史/标记
│       │   │   ├── backup.rs   ← 备份/还原
│       │   │   └── media.rs    ← 图片导入/孤儿扫描
│       │   ├── state.rs        ← 应用状态（Mutex<AppState>）
│       │   └── error.rs        ← 统一错误类型（序列化为字符串）
│       ├── capabilities/       ← Tauri 权限
│       └── tauri.conf.json
└── ui/                         ← 新：前端（Vue 3 + TypeScript + Vite，极简，禁止重型 UI 库）
    ├── src/
    │   ├── components/
    │   │   ├── ImageCanvas.vue    ← 图片查看器（缩放/平移/旋转/裁剪）
    │   │   ├── DataTable.vue      ← 数据页表格（薄封装 @virt-table/vanilla）
    │   │   ├── ParserView.vue     ← 编号解析器
    │   │   ├── CatalogView.vue    ← 标准件目录
    │   │   ├── PageView.vue       ← 数据页
    │   │   ├── TemplateView.vue   ← 模板编辑器
    │   │   └── SettingsView.vue   ← 设置面板
    │   ├── api/                ← 封装 invoke()
    │   ├── stores/             ← Pinia 状态
    │   └── main.ts
    └── package.json
```

**铁律**：
1. `carre-core` 的任何 `.rs` 文件**禁止修改**。若确实需要新增能力，只能在
   `carre-tauri` 的 command 层里包一层，**不得**改动 core 内部实现。
2. 前端**不复制任何业务逻辑**。解析、校验、计算、读写文件一律走 command 调 core。
3. 数据目录布局**保持兼容**（见 §4），迁移后新版本必须能直接打开旧数据。

### 1.1 技术栈（已定，不可替换）

以下选型是**既定决策**，执行迁移时不得擅自更换或引入同类的其它库：

| 层 | 选型 | 版本/约束 |
|---|---|---|
| 桌面壳 | **Tauri**（Rust 后端） | Tauri 2.x |
| 前端框架 | **Vue 3 + Vite** | Vue 3（Composition API + `<script setup>`）、Vite 极简构建 |
| 状态 | Pinia | 仅做 UI 缓存，真源在 core |
| 核心表格组件 | **`@virt-table/vanilla`** | 零框架依赖、行列双向虚拟化、合并单元格、固定行/列 |
| 其它 UI | **`Element Plus`**（2026-11-01 v1.2 修订，见下） | 按钮/输入/下拉/弹窗/消息/菜单等通用控件一律用它，样式细节不再手写 |

> **修订记录（v1.2，2026-11-01，经需求方明确授权）**
>
> 原 v1.1 写的是「其它 UI：原生 CSS + 手写组件，**禁止**引入 Element Plus /
> Ant Design / Naive UI 等重型 UI 库」。评审后需求方明确要求「界面要好看、用成熟
> 的前端组件库」，并**授权覆盖这一条**（连同 §6.4 里对 UI 库的禁令）。因此：
>
> - **改为引入 `Element Plus`**，通用控件（按钮/输入/选择/复选/开关/滑块/弹窗/
>   消息/通知/菜单/下拉/标签页/表格外壳/树/描述列表）一律用它的组件；
> - `@virt-table/vanilla` **仍然强制**用于数据页表格（§1.1 关于它的要求全部有效，
>   不许换成 `ElTable`）；
> - 仍然**禁止**再引入 Ant Design / Naive UI / 任何第二套组件库 —— 一套就够，
>   两套只会让样式和交互互相打架；
> - 代价：安装包体积增加约 1 MB（内嵌资源，不走网络，可接受）。
>
> 迁移执行时若看到「禁止引入 Element Plus」的旧表述，以本条修订为准。

**关于 `@virt-table/vanilla` 的强制要求**：

- 数据页的表格**必须**用它（不是 `@virt-table/vue` 封装，而是 vanilla 版，由
  `DataTable.vue` 做一个**薄桥接**：`onMounted` 里 `new VirtTable(...)` 挂到 DOM，
  响应式数据变化时调用其命令式 API 更新）。
- 引入方式：`import { VirtTable, type VirtTableColumn } from '@virt-table/vanilla'`，
  并 `import '@virt-table/vanilla/core.css'`；容器必须有明确的宽高。
- 它直接覆盖旧 gpui 表格的下列能力，**前端不要再手写这些**：
  - 虚拟滚动（海量数据/大表）→ `VirtTable` 的行列双向虚拟化
  - 合并单元格 → 表体/表头/表尾，按值自动合并
  - 冻结表头/首列（原「冻结行/列」需求）→ 固定行 / 固定列
  - 单元格编辑 + 校验 → 内置单元格编辑器
  - 列宽拖拽、排序、筛选、键盘导航、剪贴板、右键菜单等 → 按需引入对应插件
- **按需引入**：用不到的插件连 CSS 一起 tree-shaking 掉，禁止全量引入。

### 1.2 操作逻辑对齐（v1.2 补充，硬性要求）

界面换组件库**不等于**可以顺带换操作方式。旧 gpui 版的键盘与鼠标操作是用户已经
形成肌肉记忆的东西，必须逐条对齐（清单见仓库 `README.md` 的「快捷键与操作对照」一节）：

- 外壳：`Ctrl+T` 置顶、`Ctrl+,` 设置、`F1` 快捷键帮助、`Esc` 逐层关闭弹层、
  `Ctrl+Shift+F` 全库搜索；
- 解析页：`Ctrl+Enter` 解析、`Ctrl+S` 导出 TXT、`Ctrl+Shift+S` 导出 CSV、
  `Ctrl+A` 全部标记、`Ctrl+Z` 撤销标记、`Ctrl+I` 收起/展开输入栏；
- 目录页：无焦点 `↑↓` 挪选择、`Ctrl+F` 跳搜索框、搜索框内 `↑↓` 挑结果、
  无焦点 `Ctrl+V` 把剪贴板图片贴到当前槽位、`Ctrl+Z` 撤销最近一次图片操作、
  大图预览（`Esc` 关、`←→` 换图）、图片栏右键菜单；
- 数据页 / 模板页：`Ctrl+S` 保存；条目右键菜单（编辑 / 删除 / 导出这一条）；
- 侧栏工具页右键菜单（打开 / 改名 / 导出 JSON / 导入 JSON / 删除这一页）。

新加的操作可以有，但**旧操作不能少**；做不到时要在这里记录原因并告知需求方。


---


## 2. 迁移边界清单（逐项判定「复用 / 重写 / 替换」）

### 2.1 直接复用（carre-core 暴露的 API）

以下通过 `carre-core::*` 直接调用，包成 command：

| 领域 | core 模块 | 关键公开 API |
|---|---|---|
| 编号解析 | `parser` | `parse_code`, `normalize_code` |
| 目录/对照表 | `catalog` | `Catalog`, `CatalogEntry`, `get_catalog` |
| 规格 | `specs` | `SpecBook`, `SpecView`, `get_specs`, `attach_to`, `part_image_path`, `IMAGE_SLOTS` |
| 模板 | `template` | `Template`, `TableDef`, `ColumnDef`, `validate` |
| 数据页/条目 | `page` | `Page`, `Entry`, `PageMeta` |
| 配置/历史/标记 | `storage` | `ConfigManager`, `HistoryManager`, `MarkManager`, `AppConfig`, `UiState` |
| 备份 | `backup` | `make`, `list`, `restore` |
| 导出 | `export`, `tabular` | 导出页/CSV/XLSX |
| 孤儿扫描 | `media` | `scan_all_orphans`, `trash_file` |
| 图片历史 | `history` | 图编辑历史/回滚 |
| 路径 | `paths` | 所有 `carre/` 路径解析（**必须继续用，见 §4**） |
| 报告/审计 | `report`, `audit`, `find` | 解析结果、体检、查找 |

### 2.2 重写为前端（原 gpui 自绘组件）

| 原组件 | 前端替代 | 关键点 |
|---|---|---|
| `image_view/`（图片画布） | `<canvas>` + 自写交互 | 缩放/平移/旋转/裁剪框选/放大镜；旋转角度仍存 core（`image_rotation`） |
| `editor/`（自研文本编辑器） | `<textarea>` / 富文本 | 只读结果展示用 DOM，录入用原生输入 |
| `render/table_view.rs`（表格） | **`@virt-table/vanilla`**（由 `DataTable.vue` 薄桥接） | 虚拟滚动、合并单元格、固定行/列、单元格编辑、列宽拖拽等全部交给 VirtTable；**禁止**再用 CSS sticky 手写冻结（见 §1.1、§5） |
| 自绘滚动条（`scroll_bar`） | VirtTable 内置虚拟滚动 / 浏览器原生 | 删除自绘逻辑 |
| 十字高亮 | CSS `:hover` / 选中态 class | |
| `pdf_window/` | Tauri 侧 WebView + 前端 `<iframe>` 或 pdf.js | PDF 取图裁剪需要重新设计（见 §5 难点） |

### 2.3 Win32 补丁 → Tauri 能力 / 插件

| 原 Win32 补丁 | Tauri 替代 |
|---|---|
| `set_topmost`（置顶） | Tauri `WebviewWindow::set_always_on_top` |
| `apply_icon`（窗口图标） | `tauri.conf.json` 的 `bundle.icon` / `WindowConfig.icon` |
| `claim_single_instance`（单实例） | `tauri-plugin-single-instance` |
| `open_url` / `open_dir` | `tauri-plugin-opener` 或 `tauri-plugin-shell` 的 open |
| `clipboard_image_to_png`（读位图） | `tauri-plugin-clipboard` 或前端 `navigator.clipboard.read()` + 后端转 PNG |
| `clipboard_write_image`（写位图） | 前端 `navigator.clipboard.write([ClipboardItem])`（**Chromium 支持写图片**）；若不行则保留一个 Rust command 写 CF_DIB |
| `left_button_down` / `right_button_down` | 前端鼠标事件自带按键状态 |
| `error_dialog` | 前端弹窗 |
| `install_frame_hook`（自绘标题栏拖动） | Tauri `decorations: false` + 前端 `data-tauri-drag-region` |

> **保留项**：`clipboard_write_image` 的 CF_DIB 写入（需求 3 的图片复制）在 Tauri 里
> 优先走前端 `navigator.clipboard.write`；若 Chromium 版本不支持写图片，则在
> `carre-tauri` 保留一个等价 command（复用现有 DIB 构造逻辑，**从 gpui 版本移植**，
> 属于「Win32 补丁 → command」这一类）。

---

## 3. 分阶段迁移计划（每阶段有验收标准，顺序不可跳）

> 原则：**每个阶段都要能编译、能跑、能用**。绝不允许「先铺一大片半成品」。

### 阶段 0：骨架搭建（空壳可运行）

**产出**：
1. 新建 `crates/carre-tauri`，`Cargo.toml` 依赖 `carre-core` + `tauri 2`。
2. 新建 `ui/`（Vue 3 + TS + Vite），`npm create tauri-app` 或手工搭。
3. `tauri.conf.json`：窗口尺寸、图标、单实例插件、opener 插件。
4. `lib.rs`：`tauri::Builder::default().invoke_handler(...)` 空壳。
5. `main.rs`：保留 panic 日志逻辑（写到 `carre/logs/crash.log`，复用 core 的 `paths::crash_file`）。

**验收标准**：
- `cargo run -p carre-tauri` 能弹出空窗口。
- 窗口标题 = `APP_TITLE`（从 core `constants` 取）。
- 前端能 `invoke("ping")` 拿到 `"pong"`。

---

### 阶段 1：目录只读展示（最小可用切片）

**产出**：
1. command：`list_catalog`（调 `catalog::get_catalog` 返回 `Vec<CatalogEntry>` 序列化）。
2. 前端 `CatalogView.vue`：左侧目录列表（搜索/筛选），右侧只读展示编号/名称/标准/页次/备注。
3. command：`get_spec_view(code)` 返回规格视图（`SpecView`）。

**验收标准**：
- 能浏览目录、点编号看规格（纯文本，暂无图片）。
- **验证数据目录兼容**：直接用现有 `carre/data/` 打开，字段显示正确。

---

### 阶段 2：图片查看器（核心难点，先攻克）

**产出**：
1. command：`load_image(path, rotate)` 返回图片字节（base64 或 `tauri::ipc::Response` 二进制）。
2. `ImageCanvas.vue`：canvas 实现缩放（Ctrl+滚轮）、平移（拖拽）、旋转（90°步进）、
   适应窗口、裁剪框选、放大镜。
3. 旋转角度持久化：command `get_rotation` / `set_rotation`（复用 core `specs` 的旋转记录）。

**验收标准**：
- 目录详情能显示标准件图 / 技术条件图 / 规格图三栏。
- 缩放/平移/旋转/裁剪与旧版交互一致。
- 旋转角度重启后保持。

---

### 阶段 3：编号解析器 + 速查

**产出**：
1. command：`parse_codes(text)` → 调 `parser::parse_code`，返回 `Vec<ParseResult>`。
2. `ParserView.vue`：多行输入 → 表格展示解析结果（含类型/优先级/摘要），复用 core `report`。
3. `QuickLook.vue`：速查 + 复制结果（前端 `navigator.clipboard.writeText`）。

**验收标准**：
- 解析结果与旧版**逐字段一致**（core 有单测锁定，直接复用即保证）。

---

### 阶段 4：数据页 + 模板

**产出**：
1. command：`list_pages`, `get_page`, `save_entry`, `get_template`, `save_template` 等。
2. `PageView.vue`：条目列表 + 表单 + 表格（`DataTable.vue`）。
3. `DataTable.vue`：薄桥接 `@virt-table/vanilla`（`new VirtTable(...)`），用它实现
   **冻结表头 + 固定首列 + 虚拟滚动 + 合并单元格 + 单元格编辑**；整栏/列宽/行高/对齐/
   表格线这些**展示偏好继续存 `Entry`/`TableDef`**，由 core 序列化，前端把偏好翻译成
   VirtTable 的列/单元格配置。
4. `TemplateView.vue`：模板编辑器（块/列/行键/展示选项）。

**验收标准**：
- 能增删改条目、编辑表格、保存后重开数据一致。
- 表格由 `@virt-table/vanilla` 驱动：冻结表头/首列、虚拟滚动、合并单元格均正确。

---

### 阶段 5：设置 + 备份 + 孤儿清理

**产出**：
1. `SettingsView.vue`：两栏比例、输入栏宽度、置顶、主题、几何位置（读写 core `AppConfig`/`UiState`）。
2. command：`backup`, `list_backups`, `restore`（复用 core `backup`）。
3. command：`scan_orphans`, `trash_orphan`（复用 core `media`）。
4. 窗口置顶/图标/单实例用 Tauri 原生能力。

**验收标准**：
- 设置项重启保持；备份/还原可用；孤儿清理能扫 `pages/media` + `specs/images`。

---

### 阶段 6：PDF 取图窗口（最后，依赖稳定）

**产出**：
1. 评估 `pdf.js`（前端渲染 PDF）+ 裁剪坐标回传 command 落盘。
2. 或保留一个极简原生 PDF 渲染（若前端方案不满足，可延后/降级为「用外部程序打开 PDF」）。

**验收标准**：
- 能从 PDF 框选区域存成规格图；或明确降级方案并记录。

---

### 阶段 7：清理 + 下线旧 app

**产出**：
1. 删除 `crates/carre-app`（gpui 版）。
2. 删除 `rust/` 旧的 workspace 结构，统一为新的 `crates/` workspace。
3. 更新 `.gitignore`、CI、构建脚本、README。

**验收标准**：
- 全量单测（core 153 条）仍然通过；`cargo build --release` 产出 Tauri 安装包。

---

## 4. 数据目录兼容性（强制）

**绝对禁止**在前端或新 command 层另起一套路径。必须复用 `carre-core::paths` 的约定：

```
carre/
├── config/   config.json、marks.json、history.json、license.json 等
├── data/     standard_parts.json、specs/、pages/、templates/
├── logs/     app-*.log、crash.log
├── assets/   图标
└── backups/
```

- 所有「读/写文件」的 command 一律调用 core 里已有的函数（它们内部已用 `paths::*`）。
- 若 command 需要知道某个路径用于前端展示（如「打开数据目录」），用
  `paths::data_dir()` 返回，**不要**在前端硬编码路径字符串。

---

## 5. 关键难点与决策（迁移时逐条落实）

1. **图片画布**：用原生 `<canvas>` + 手写交互，不引入重型图片库。缩放用 CSS transform
   或 canvas 重绘，旋转 90° 用 canvas 变换，裁剪框选用 canvas 覆盖层。**旋转角度仍存
   core**（`specs::rotation_of` / `image_rotation_file`）。

2. **表格（虚拟滚动 + 合并单元格 + 冻结行列）**：**一律用 `@virt-table/vanilla`**，
   不要在前端用 CSS `position: sticky` 手写冻结、不要自写虚拟滚动。
   - 冻结表头/首列 → VirtTable 的「固定行 / 固定列」。
   - 海量数据 → 行列双向虚拟化（十万级流畅）。
   - 合并单元格 → 表体/表头/表尾按值自动合并。
   - 单元格编辑、列宽拖拽、排序、筛选、键盘导航、剪贴板 → 按需引入对应插件。
   - `DataTable.vue` 只做「Vue 生命周期 ↔ VirtTable 命令式 API」的薄桥接，不承载业务逻辑。

3. **剪贴板图片**：
   - 写图片：优先 `navigator.clipboard.write([new ClipboardItem({...})])`。
   - 若不可用：在 `carre-tauri` 保留一个 `write_image_to_clipboard` command，
     移植 gpui 版 `clipboard_write_image`（CF_DIB）逻辑。
   - 读图片（粘贴）：`navigator.clipboard.read()` + 后端转 PNG（或移植
     `clipboard_image_to_png`）。

4. **文本编辑器**：放弃自研 `editor/`，录入用 `<textarea>`（或 ProseMirror 如需富文本），
   只读结果用 DOM。**不要**试图把 gpui 的 editor 逻辑搬到前端。

5. **PDF 窗口**：最高风险项，放到最后。优先尝试 pdf.js；若不达标，降级为「调用系统
   PDF 阅读器」并记录决策，不在本迁移内强行实现自绘 PDF。

6. **状态管理**：Rust 侧用 `Mutex<AppState>`（`AppState` 持 `ConfigManager`、
   `HistoryManager`、`MarkManager`、`Catalog`、`SpecBook`），前端用 Pinia。**core 的数据
   结构是唯一真源**，前端 store 只做 UI 缓存，不复制业务状态。

7. **序列化边界**：command 的入参/出参用 `serde::Serialize` / `Deserialize`，core 已有
   的数据结构（`CatalogEntry`、`Entry`、`Template`、`ParseResult` 等）**直接序列化**，
   不手工映射成另一套 DTO（除非前端确实需要不同形状，此时新建薄 DTO 并在 command 层转换）。

---

## 6. 给执行 AI 的硬性约束（必须逐字遵守）

1. **`carre-core` 零改动**。任何「顺手优化 core」的行为一律禁止；发现 core 缺能力时，
   在 command 层包装，不进去改。
2. **不一次性全量重写**。严格按 §3 的 7 个阶段顺序，每阶段单独提交、单独验收。
3. **每阶段结束必须**：`cargo test`（core 153 条）全绿 + `cargo build --release` 通过 +
   前端 `pnpm build` 通过 + 手动冒烟（用现有 `carre/data/` 打开验证兼容）。
4. **技术栈锁定**：桌面壳 Tauri、前端 Vue 3 + Vite、表格 `@virt-table/vanilla`，三者
   **不得替换**。禁止引入 Element Plus / Ant Design / Naive UI 等重型 UI 库；前端优先
   原生能力（canvas、原生滚动条），后端优先 Tauri 官方插件。
5. **数据页表格必须用 `@virt-table/vanilla`**（vanilla 版，`DataTable.vue` 薄桥接），
   虚拟滚动/合并单元格/固定行列/单元格编辑都交给它，**禁止**用 CSS sticky 手写冻结、
   禁止自写虚拟滚动。
6. **数据兼容优先于 UI 还原度**。宁可某个自绘细节（如放大镜）先不做，也要保证数据
   能打开、能保存、能回读。
7. **所有 command 必须处理错误**（返回 `Result<T, String>`，不 panic）；文件读写用 core
   已有的容错函数。

---

## 7. 迁移验收总清单（全部通过才算完成）

- [ ] `carre-core` 未被改动（`git diff` 无 core 变更）。
- [ ] 7 个阶段全部完成，每阶段单独提交。
- [ ] 桌面壳为 Tauri、前端为 Vue 3 + Vite（无重型 UI 库依赖）。
- [ ] 用现有 `carre/data/` 打开，目录/规格/数据页/模板/设置全部可读、可改、可存。
- [ ] 图片查看器缩放/平移/旋转/裁剪可用，旋转角度持久。
- [ ] 数据页表格由 `@virt-table/vanilla` 驱动：冻结表头 + 固定首列、虚拟滚动、
      合并单元格、单元格编辑均可用。
- [ ] 编号解析结果与旧版一致。
- [ ] 备份/还原、孤儿清理可用。
- [ ] 窗口置顶、图标、单实例正常（Tauri 原生能力）。
- [ ] 剪贴板图片复制/粘贴可用（前端或保留 command）。
- [ ] 旧 `crates/carre-app` 已删除，workspace 结构清理完毕。
- [ ] `cargo test` 全绿、`cargo build --release` 产出安装包。

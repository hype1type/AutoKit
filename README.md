# CarRe 汽车标准件工具箱

标准件编号解析 / 标准件目录 / 数据页 / 模板 / PDF 取图 的桌面工具。
**业务逻辑全部在 `carre-core`（纯 Rust、零 UI 依赖），界面是 Tauri 2 + Vue 3。**

> 迁移档案：本仓库从 gpui 版界面迁到 Tauri 2，规范文档见
> [`migration-gpui-to-tauri.md`](migration-gpui-to-tauri.md)（阶段与验收标准都在里面）。

---

## 目录结构

```
carre/                     ← 运行期数据（不进版本库）
├── config/                 config.json（含 ui 段）、history.json、marks.json、
│                           image_rotation.json、pdf_prefs.json、license.json …
├── data/                   standard_parts.json、page_groups.json、
│                           specs/（分片 + 图片）、pages/、templates/
├── logs/                   app-YYYY-MM-DD.log（保留 7 天）、crash.log
├── assets/                 图标
└── backups/                整库备份

crates/
├── carre-core/             ← 核心逻辑（14k 行，26 个模块，**迁移期间零改动**）
└── carre-tauri/            ← Tauri 2 后端：薄 command 层 + 单实例 + 窗口几何
    ├── src/
    │   ├── main.rs         入口：老布局迁移 → panic 日志 → 运行日志 → run()
    │   ├── lib.rs          tauri::Builder + 插件 + 窗口事件
    │   ├── state.rs        AppState：配置 / 历史 / 标记 / 解析批次 / 目录与规格快照
    │   ├── commands/       每个文件对应 core 的一个领域（catalog / image / parser /
    │   │                   pages / pdf / settings / maintenance / system）
    │   ├── clipboard.rs    Win32 CF_DIB 写图片（从 gpui 版移植）
    │   └── error.rs        统一 `Result<T, String>`
    ├── capabilities/       Tauri 权限（窗口控制 / 对话框 / 剪贴板 / opener）
    └── tauri.conf.json     窗口、CSP、打包配置

ui/                         ← 前端（Vue 3 + TypeScript + Vite，无重型 UI 库）
└── src/
    ├── api/                每域一个文件，只包 invoke()
    ├── components/         ImageCanvas / DataTable / 表单 / 槽位面板 …
    ├── stores/app.ts       纯 UI 缓存（真源在 core）
    ├── views/              各工具页 + registry.ts（侧栏注册表）
    └── styles/base.css     设计令牌（配色沿用 gpui 版 theme.rs）
```

---

## 构建与运行

前置：Rust ≥ 1.85（MSVC 工具链）、Node ≥ 20、pnpm。

```powershell
# 1) 先构建前端（Tauri 会在**编译期内嵌** ui/dist，顺序不能反）
cd ui
pnpm install
pnpm build

# 2) 跑起来（debug）
cd ..
cargo run -p carre-tauri

# 3) 出安装包（NSIS，产物在 target/release/bundle/nsis/）
& .\scripts\build.ps1                       # 前端 + release + 安装包，一条命令
# 或者手动：
ui\node_modules\.bin\tauri.cmd build --config crates/carre-tauri/tauri.conf.json
```

改了前端之后**必须重新 `cargo build`**：`crates/carre-tauri/build.rs` 盯着
`ui/dist`，src 没变也会触发重编译 —— 否则窗口里还是上一次内嵌的旧界面。

### 数据目录怎么找（打包后尤其要注意）

路径规则全在 `carre_core::paths`，**与旧版一致**：从可执行文件所在目录向上找
「包含 `carre/data/standard_parts.json` 的目录」当项目根；找不到就退回 exe 所在目录。

- 开发时：exe 在 `target/debug`，向上走到仓库根，数据就是仓库里的 `carre/`。
- 打包/便携使用时：把 `carre/` 放在 exe 旁边，或者设环境变量 `CARRE_HOME=D:\某个目录`
  （该目录下要有 `carre/`）。装到 Program Files 里又没有 `CARRE_HOME` 时，
  程序会往安装目录里写数据，这是旧的既有行为，没有为了迁移去改 core。

### 测试

```powershell
cargo test -p carre-core            # 153 条核心单测 + 18 个集成测试文件
cargo test -p carre-tauri           # command 层单测
cargo test -p carre-tauri --tests   # 端到端：图片流水线 / 数据页往返 / 备份还原 / PDF 取图
```

端到端用例都跑在**临时 `CARRE_HOME`** 里（见各 `tests/*.rs` 顶部注释），
不会碰真实的 `carre/`。

### 冒烟截图（给 migration agent 用）

```powershell
# 启动 → 截图 → 关窗口
& tools\shot.ps1 -Wait 8 -Out target\shot.png

# 先驱动一下再截图（click 坐标相对于窗口；keys 走 SendKeys）
& tools\shot.ps1 -Steps "click 320 130;keys Q32012T13F61;sleep 300;keys ^{ENTER};sleep 900"

# 把工具页切到某一项（写 core 的 ui.active_tool，重启生效）
& tools\set-ui.ps1 -Key active_tool -Value pdf
```

`set-ui.ps1` 用 UTF-8 **无 BOM** 写文件：core 的 `read_json` 是
`serde_json::from_str`，带 BOM 会让整份配置静默退回默认值。

---

## 迁移状态（对照文档 §3 / §7）

| 阶段 | 内容 | 状态 |
|---|---|---|
| 0 | 骨架可运行、`ping` 通 | ✅ |
| 1 | 目录只读展示（321 条 / 去重 / 缺图筛选 / 选型夹） | ✅ |
| 2 | 图片查看器（canvas 缩放平移旋转、放大镜、框选裁剪、三栏挂图、回收站） | ✅ |
| 3 | 编号解析 / 速查 / 挂图进度 | ✅ |
| 4 | 数据页 + 模板 + `@virt-table/vanilla` 表格 | ✅ |
| 5 | 设置 + 备份还原 + 孤儿清理 + 置顶 / 单实例 | ✅ |
| 6 | PDF 取图 | ✅（未用 pdf.js，用 core 的 hayro 渲染） |
| 7 | 清理旧 app、文档、CI | ✅ |

### 已验证的验收点

- `carre-core` 与基线**逐字节一致**（`git diff` 基线树与当前树为空）。
- 用现有 `carre/data/` 直接打开：目录 321 条、模板 4 个、数据页「列测试」4 条条目、
  规格分片与图片全部可读；改完能存、重开一致（`tests/page_round_trip.rs`）。
- 图片流水线：读字节 → 旋转角落 `image_rotation.json`（重启保持）→ 裁剪（尺寸精确）
  → 摘图进回收站 → 挂回 → 交换槽位（`tests/image_pipeline.rs`）。
- 备份 → 改坏 → 还原 → 数据回来；孤儿图片扫描与清理（`tests/maintenance_round_trip.rs`）。
- PDF：真实手册（604 页）渲染 + 框选裁剪挂到槽位 + 页码偏移持久化（`tests/pdf_crop.rs`）。
- 单实例：第二个进程启动后自行退出并激活已有窗口。

### 与旧版的差异（有意为之，或尚未接 UI）

- **自绘滚动条 / 十字高亮 / 自研文本编辑器**：按文档 §2.2 删除，改用浏览器原生能力。
- **表格**：改用 `@virt-table/vanilla`（固定首列 + sticky 表头 + 双向虚拟化 + 按值合并
  + 单元格编辑）。列宽不再由前端算，交给 core 的 `layout::table_widths`。
- **PDF**：不引 pdf.js；页面在 Rust 侧渲染，框选回传**页面比例**，后端按 2.6 倍重渲染再裁
  （比旧版按屏幕像素裁更清晰）。
- **尚未接 UI 的 core 能力**（数据兼容不受影响，按文档 §6.6 排在 UI 还原度之前）：
  图片编辑历史回滚面板（`core::history`）、目录并组/拆组与「组共用」操作
  （`Catalog::merge_into_new_group` 等）、体检面板（`catalog_audit` 命令已就绪）、
  XLSX 导出（`tabular::write_csv` 已接，XLSX 未接）。

---

## 约定（改代码前先看）

1. **`carre-core` 不动**。缺能力就在 command 层包一层。
2. **前端不写业务逻辑**：解析、校验、计算、读写文件一律走 command。
   连「表格列宽」「筛选规则」「导出文本格式」也都在 Rust 侧算好。
3. **数据目录布局不变**：路径一律来自 `carre_core::paths`，前端不许拼路径。
4. **命令返回 `Result<T, String>`**，不 panic；二进制数据（图片、PDF 页）走
   `tauri::ipc::Response`，不走 base64。
5. 界面状态存在 core 的 `UiState`（`config.json` 的 `ui` 段），重启保持。

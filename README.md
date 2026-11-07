# CarRe 汽车标准件工具箱

标准件编号解析 / 标准件目录 / 数据页 / 模板 / PDF 取图 的桌面工具。
**业务逻辑全部在 `carre-core`（纯 Rust、零 UI 依赖），界面是 Tauri 2 + Vue 3。**

> 迁移档案：本仓库从 gpui 版界面迁到 Tauri 2，规范文档见
> [`migration-gpui-to-tauri.md`](migration-gpui-to-tauri.md)（阶段与验收标准都在里面）。
>
> **改代码前先读 [`AGENTS.md`](AGENTS.md)**：分层边界、新增块类型的 6 处清单、
> 交付前必跑的检查门、双仓库同步规则都在那里。本 README 只讲"是什么、怎么跑"。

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
    │   ├── catalog_edits.rs 目录条目的编辑历史（新增能力，core 冻结所以放这一层）
    │   ├── stitch.rs       裁剪块上下拼接（从旧版 carre-app/crop.rs 移植，带测试）
    │   ├── clipboard.rs    Win32 CF_DIB 写图片（从 gpui 版移植）
    │   └── error.rs        统一 `Result<T, String>`
    ├── capabilities/       Tauri 权限（窗口控制 / 对话框 / 剪贴板 / opener）
    └── tauri.conf.json     窗口、CSP、打包配置

ui/                         ← 前端（Vue 3 + TS + Vite + Element Plus；表格另用 @virt-table/vanilla）
└── src/
    ├── api/                每域一个文件，只包 invoke()
    ├── components/         ImageCanvas / DataTable / 表单 / 槽位面板 / pdf/PdfCropPane …
    ├── stores/app.ts       纯 UI 缓存（真源在 core）
    ├── views/              各工具页 + registry.ts（侧栏注册表）
    ├── PdfWindow.vue       PDF 取图**独立窗口**的根组件（`?window=pdf`，不在侧栏）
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

最近一次构建产物（`scripts\build.ps1` 实测）：

| 产物 | 大小 |
|---|---|
| `target\release\carre-tauri.exe` | 14.1 MB |
| `target\release\bundle\nsis\CarRe_1.3.0_x64-setup.exe` | 5.01 MB |
| 前端 `ui/dist` | JS 1.09 MB（gzip 358 KB）+ CSS 377 KB（gzip 52 KB） |

> Windows PowerShell 5.1 的两个坑写进了 `scripts/build.ps1` 的注释里：
> ① `.ps1` 必须存成 **UTF-8 BOM**（否则中文注释按 ANSI 读、语法直接崩）；
> ② `$ErrorActionPreference='Stop'` 下原生程序往 stderr 写一行就会被当终止错误，
> 所以脚本里所有外部命令都走 `Invoke-Native`，只认退出码。
>
> 另外：构建前要确认没有正在运行的 `carre-tauri.exe` —— 否则链接器会报
> `failed to remove file ... 拒绝访问 (os error 5)`。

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

交付前跑一条命令就够（等价于下面六条，任何一项红都不许交付）：

```powershell
./scripts/check.ps1          # 加 -Fast 可跳过端到端（PDF 渲染那条要十几秒）
```

分开跑时：

```powershell
cargo test -p carre-core            # 核心单测 + 集成测试
cargo test -p carre-tauri --lib     # command 层单测
cargo test -p carre-tauri --tests   # 端到端：图片流水线 / 数据页往返 / 备份还原 / PDF 取图
cd ui; node ./node_modules/vitest/vitest.mjs run   # 前端单测（纯逻辑，不需要后端）
cd ui; node ./node_modules/vue-tsc/bin/vue-tsc.js --noEmit
cd ui; node ./node_modules/vite/bin/vite.js build
```

前端单测在 `ui/tests/`（vitest + jsdom，36 个文件 419 条），测两类东西：**纯逻辑**
（侧栏分组、草稿守卫、blob URL 回收、快捷键分发、搜索词解析、目录筛选与型号拼装、
多选集合运算、右键菜单摆位、表格显示参数、图片坐标换算与画法、PDF 键盘与视口、
设置页的数值与状态文案）和**拆分后组件的接线**（模板编辑器两个区块、数据页左栏与表格、
目录页三块面板、图片区两栏与裁剪条、设置页五页分组 —— 只验 props / 事件，不测业务规则）。
其中两条是跨语言的护栏 —— 块类型名直接与
`crates/carre-core/src/block.rs` 的 `BLOCK_KINDS` 比对，搜索语法与后端共用
`testdata/query_cases.json`，改一侧漏了另一侧会当场变红。

`--lib` 的用例需要对照表和规格数据，它们来自仓库里的 **`testdata/carre/`**（fixture，
入库约 57 KB），运行时由 `crate::test_support::home()` 拷到临时目录再指过去 ——
所以**不需要本机装过数据，也不会写脏仓库**。新用例要别的数据就往
`testdata/carre/data/` 里加，别指向 `D:\CarRe`。

端到端用例各自跑在**临时 `CARRE_HOME`** 里（见各 `tests/*.rs` 顶部注释），
同样不碰真实的 `carre/`。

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

### 数据页的条目操作

- **复制块可以按条目改指向**：模板里勾的是默认值，条目里那个多选框一改就只影响这一条
  （存 `块[块键] = {复制: [键…]}`，点「恢复模板」删掉覆盖值回到模板配置）；
- **条目复制副本**：条目右键「复制副本」，块值 / 表格 / 列定义原样带走，标题自动变成
  `X 副本`（重名再补 `2`、`3`…），新条目排在最后并直接打开（`duplicate_entry`）；
- **重新加载脚本**：脚本块下拉旁的 ↻ 只重读脚本目录 —— 往目录里新拷了 `.py` 不用重开
  条目（模板编辑器的脚本下拉旁也有一个）；
- **图片块可以粘贴**：截图后点「粘贴」直接把剪贴板位图落进页面 `media/`
  （`paste_page_image`，落库走 `media::import` 那套按内容指纹命名 + 扩展名跟文件头），
  缩略图当场补上。
- **模板里勾了「必填」就真的拦**：保存这一条时缺哪个必填块会直接报出来
  （`必填项还没填：零件名称、材料`），留在编辑态不改。例外两处：新建条目（刚建出来的
  空壳）不查，动作块 / 小标题 / 分隔线不查 —— 它们的值不是人手填的。
- **块的「对齐 / 字号 / 加粗」生效于录入与查看两态**（字号档位换算在
  `ui/ui/blockStyle.ts`，和 core 的 `FontScale` 同值）；以前只写在数据里没人读。

### 与旧版的差异（有意为之，或尚未接 UI）

- **自绘滚动条 / 十字高亮 / 自研文本编辑器**：按文档 §2.2 删除，改用浏览器原生能力。
- **通用控件**：v1.2 起改用 **Element Plus**（经需求方授权，见文档 §1.1 修订记录）。
  自绘控件换成组件库，但**配色仍是旧版 palette**（`styles/base.css` 把 Element Plus
  的 CSS 变量指到同一套值上），操作习惯见下面的对照表。
- **表格**：仍用 `@virt-table/vanilla`（文档强制）。固定首列 + sticky 表头 + 双向虚拟化
  + 按值合并 + 单元格编辑；列宽交给 core 的 `layout::table_widths`。
- **PDF**：不引 pdf.js；页面在 Rust 侧渲染，框选回传**页面比例**，后端按 2.6 倍重渲染再裁
  （比旧版按屏幕像素裁更清晰）。
- **XLSX 导出**：core 只读不写 xlsx，所以在 `carre-tauri/src/xlsx.rs` 里写了一个
  最小的 OOXML 打包器（表头加粗 + 冻结首行；`12` 这类无损数字写成数字单元格，
  `0.50` / `00650` 这类**代号**保持文本，不然尾零会被 Excel 吃掉）。测试用 core
  同款读取器 calamine 把文件读回来逐格比对（`tests/xlsx_export.rs`）。

---

## 快捷键与操作对照（v1.2 补齐，与旧 gpui 版一致）

旧版的操作是用户的肌肉记忆，所以**组件库换了，键位一个都没动**。按 `F1` 随时看这张表。

**搜索语法**（目录 / 全库搜索 / 解析结果筛选 / 历史库 / 挂图进度，全部一致）：
**空格 = 且**（`Q1 螺柱`：两个词都出现），**中文逗号 = 或**（`Q120，Q121`）；
混着用时「且」先把每组收紧，例如 `Q1 螺柱，Q2 螺钉` = （含 Q1 且含螺柱）**或**（含 Q2 且含螺钉）。
解析规则在 `crates/carre-tauri/src/query.rs`（走命令的搜索）与 `ui/src/ui/query.ts`
（纯界面内过滤的两个框），两边规则一致、各有测试。

| 场景 | 键 / 操作 | 行为 |
|---|---|---|
| 外壳 | `Ctrl+T` | 窗口置顶 / 取消 |
| | `Ctrl+,` | 打开设置面板 |
| | `Ctrl+Shift+F` | 全库搜索（编号 / 名称 / 标准 / 备注 / 规格明细 / 数据页内容） |
| | `F1` | 快捷键帮助 |
| | `Esc` | 关闭当前弹层（逐层关，最上面那层先关） |
| 解析页 | `Ctrl+Enter` | 解析输入栏 |
| | `Ctrl+S` / `Ctrl+Shift+S` | 导出 TXT / 导出 CSV |
| | `Ctrl+A` | 无输入焦点时：本批全部标记为已录入 |
| | `Ctrl+Z` | 无输入焦点时：撤销上一次标记 |
| | `Ctrl+I` | 收起 / 展开输入栏 |
| | `↑` / `↓` | 结果卡片挪一格（焦点在结果区时） |
| | 点卡片 | 切换「已录入」（旧版同） |
| 目录页 | `↑` / `↓` | 挪选择（搜索框里也能用） |
| | `Ctrl+F` | 跳到搜索框 |
| | `Ctrl+V` | 无输入焦点时：把剪贴板图片贴到当前槽位 |
| | `Ctrl+Z` | 无输入焦点时：撤销最近一次图片操作（挂图 / 裁剪 / 摘图） |
| | 双击图片 | 看大图（`Esc` 关，`←→` 换图） |
| | 右键列表行 | 选型 / 复制编号 / 看大图 / 编辑目录条目 / 并组 / 拆组 / 恢复自动分组 |
| | 右键图片栏 | 粘贴图片 / 换一张 / 复制图片 / 看大图 / 撤销 / 摘图 |
| 裁剪模式 | 左键拖 | 框一块（可以拖很多块，松手就不再留着框选状态） |
| | 按住左键 + 滚轮 | **长图一边滚一边框**：滚动把画面往下带，框跟着变长（框两端锚在图像像素上，不是屏幕上） |
| | 点框左上角组号 | 这一块换到下一组 |
| | 工具栏「框选裁剪」 | 进 / 出裁剪模式（裁剪条：＋新组 / 撤回一块 / 清空 / 生成并挂图） |
| PDF 取图窗口 | `←` `→` / `PageUp` `PageDown` | 翻页（按住 PageUp/PageDown 一次 5 页） |
| | `+` / `-` / `0` | 放大 / 缩小 / 整页 |
| | `r` | 页面顺时针转 90°（有框时先清框） |
| | `Esc` | 有框先清框，再按一次关窗口 |
| | 左键拖 / 右键拖 / 滚轮 | 框区域 / 平移 / 翻页（`Ctrl+滚轮` 缩放） |
| 数据页 | `Ctrl+S` | 保存当前条目 |
| | 右键条目 | 编辑 / 导出这一条 / 删除 |
| | 双击表格单元格 | 编辑单元格，回车提交 |
| 模板页 | `Ctrl+S` | 保存模板 |
| 侧栏 | 右键数据页工具项 | 打开 / 改名 / 导出 JSON / 导入 JSON / 删除这一页 |

已补齐的旧版面板与流程：**历史库**（解析页）、**体检**、**图片编辑历史回滚**、**图片回收站**
（设置 → 清理）、**选型夹面板**（占左栏 `pick_ratio` 高度，可拖边界，含复制清单/清空/收起；
规格 / T / F 三格都是**输入框 + 候选**，合成完整型号后再复制）、
**大图预览**、**全库搜索**、**新建工具页向导**（侧栏「＋ 新建工具页」，建完模板即锁定）、
**组共用**（目录右键）、**并组 / 拆组 / 恢复自动分组**、**导出 Excel**、
**编辑目录条目弹窗**（名称 / 标准 / 备注 / 页次一次改完）、
**PDF 取图独立窗口**（照旧版 `pdf_window` 布局：标题行 + 翻页/页次校准行 + 缩放旋转行 +
左侧画布 + 右侧 226px 槽位面板；左键框选、右键平移、滚轮翻页、`Ctrl+滚轮` 缩放；
**框可以跨页**，同一槽位的几块由后端拼成一张再挂；挂完广播事件、目录自动刷新；
不占侧栏、不占工具页）、**图片 HUD**（图下方 ⤢ 适应 / ↺↻ 旋转 / 1:1 / 看大图 / 框选裁剪，
不用先点开大图）。

**多框裁剪**（按旧版 `tools/catalog/crop.rs` 重做）：工具栏「框选裁剪」进裁剪模式，
在图上拖出任意多块，每块归一个「组」，组再指派槽位（技术条件和规格可以一起裁）；
点框左上角的组号徽章可换组；最后「生成并挂图」按**目标槽位**把多块上下拼成一张
（`stitch.rs`：窄块居中等比缩放、块间留白缝、总高超 15000 像素整体缩）。
长图不用先缩得很小：**按住左键滚滚轮**，画面往下走、框跟着变长（选区锚在图像像素上）。

**图片默认按宽度适应**（旧版 `ImagePane` 的基准就是 `min(视宽/图宽, 1)`）：扫描件按宽度铺满，
纵向超出的部分用滚轮上下看；纵向没超过才居中。HUD 的 ⤢ 和快捷键 `0` 都是这个口径，
`1:1` 才是原图像素大小。

**十字参考带**：图片栏里 18px 宽、12% 透明的横竖带跟着光标走，交点有定位方框；
单击钉住（变色 + 小刻度），再单击松开 —— 每张图各一份，钉住后可以用 `H`/`V` 在钉住点打参考线。

**侧栏分两段**：上面是工具分组（汽车标准件 / 数据工具 + 自建页），最下面是 **设置 / 回收站 /
主题（浅色 ⇄ 深色）/ 窗口置顶 / 折叠侧栏**；
「自检 / 关于」已并入设置（数据目录也从侧栏移进设置的关于页）。

**回收站**在侧栏最下面：图片 / 页面 / 模板 / 条目 / **解析历史** 五个页签，所有删除都进这里，
可以还原或彻底删（解析历史以前是直接删，现在也进回收站）。
版面是「胶囊页签 + 数量徽标 + 表格」：每栏一张表（编号 / 名称 / 大小 / 时间 / 操作各占一列），
行高放松、hover 高亮；「图片」栏分**挂图移除**（能挂回）与**孤儿图**（清理面板挪进
`specs/images/.trash` / `media/.trash` 的那种）两段，不再混在一行行文字里。

**数据模板**（旧版 `tools/template` 的布局）：左栏模板清单、右栏定义；块与列是**只读表格，
点一行弹窗改**，行首 `⠿` 按住可**拖动排序**。
模板页分**查看 / 编辑**两态：默认查看（字段与块/列只读，右上角提示「只读 · 点编辑才能改」），
点「编辑」才放开；点「完成」时若有改动会先保存，存失败就留在编辑态。切模板一律回到查看态。
左栏清单和数据页的条目侧栏是同一套交互：**分组**（建组 / 改名 / 删组 / 折叠 / 拖模板到组上）、
**多选**（勾选 / 全选 / 删除所选；锁定的、被工具页用着的会跳过并报出名字）。
分组存 `ui_extra.json` 的 `templateGroups:templates`，不写进模板文件。
新建时选起点（标准条文 / 零件数据 / 空模板），
可以另存为副本、用它建一页；随工具页锁定的模板只读。表格开关只保留 core 真有的三项
（列不固定 / 显示表格线 / 整栏）——「列宽自适应」是**条目**上的显示偏好，在数据页编辑态里。

**数据页条目**分「查看 / 编辑」两态：查看是只读（值、图片、标准件清单直接排出来，表格不可编辑），
编辑才有输入框与表格编辑。工具栏只留常用按钮，其余在「更多 ▾」和条目右键菜单里。

**标准件块**（旧版 `parts.rs`）：左搜型号 / 右看标准件图（**点图放大**，只读也看得到）/
下面螺纹名生成器（公称直径 + 螺距 + 件名 → `螺母-M05*0.8`）；「全部复制」一次复制所有
`型号 名称`，「粘贴选型」直接读剪贴板。值一行一个 `型号` 或 `型号<Tab>名称`，只写型号时名称现查目录。

**表格**（`@virt-table/vanilla` + 编辑/框选/键盘插件）：序号列 + 斑马纹 + 框选 + 键盘导航 +
右键「复制选中区域 / 这条记录」（TSV，走系统剪贴板）；「合并相同」是按条目存的显示偏好
（记在 `Entry.table.合并相同`），编辑态可开关。列宽严格按设置渲染 —— 库原本会把「列宽之和小于容器」的表格等比拉伸，
这里把表格根节点的宽度限制成 `min(内容总宽, 容器宽)` 来抵消，并新增 `entry_widths`
让编辑态切换「列宽自适应」时当场重算。格子内边距与 core 的宽度估算一致（左右各 8px）。
右键菜单分三组（复制 / 行 / 列），还能「左边/右边插一列」、导入 CSV（按表头对齐）。
单击单元格就进编辑（列宽也能拖），行数据更新合到一帧、列配置指纹不变就不重建表头。
双击单元格才进编辑；右键可插入/删除行列，加列改列走弹窗（改键会连数据一起搬）；
只读态完全不装编辑器，双击不会变脏，但仍可框选复制。

**JSON 交换**三种，别混：`导出整页 JSON`（可再导入，但导入是**另存新页**）、
`导出填写用 JSON`（带字段/表列说明与现有数据，给 AI 填）→ `导入填写结果`（**就地写回本页**）、
`导出这一条` → `导入条目文件`（同 id 覆盖，否则追加）。

**目录信息压成 2×2 紧凑表**：采用标准 ｜ 备注 / 挂图状态 ｜ 规格核对（固定 4 列网格
`72px / 1fr / 72px / 1fr`，列宽不随内容变）。「规格核对」格里直接列同组编号按钮（只写代号、
点了跳转，数据来源那条带强调色底边）。图片工具条上有「打开文件夹」打开 `images/<编号>`。

**挂图进度看板**：5 个筛选模式（全部 / 一张都没挂 / 缺标准件图 / 缺规格图 / 缺技术条件图）+
搜索；「分组」模式勾选编号后并成一组 / 各自独立 / 恢复自动；卡片显示三槽位 ✓/·、数据来源、
手动分组标记，还能组内去重；点编号直接跳目录页看原图。

**PDF 取图窗口跟着编号走**：目录里换一条编号，已经开着的取图窗口自动换成那条的名称 / 页次 /
页面（`pdf_sync_window` → 窗口收到 `carre:pdf-code` 重读上下文并跳页），窗口标题也一起换。

**同组零件**：详情标题下一行列出同组编号（可点跳转），借数据的标「（数据）」，
一键「整组用本编号」。**条目编辑历史**：每次改条目都记一条（改了哪些字段、从什么改成
什么 + 改前快照），工具栏「条目历史」可查、可还原。

**类别筛选**（编号第 2 个字符：Q1…Q9）放在工具栏（搜索框）下面那一行。

几个已知的「坑」也都堵上了（都是自测时暴露的）：

- **`Ctrl+A` / `Ctrl+Z` 在输入框里必须留给浏览器**（全选文字 / 撤销输入），只有
  焦点不在输入框时才是旧版的「全部标记 / 撤销标记」；
- **最大化窗口不写 `ui.geometry`**：最大化矩形是整块屏幕（`-8-8`），写下去下次启动
  会开成「铺满但没最大化」的窗口，把用户原来的普通尺寸冲掉（`should_save_geometry`）；
- **建窗口的 command 必须 `async`**：同步 command 跑在主线程，而
  `WebviewWindowBuilder::build()` 要把建窗任务投递到主线程再等回来 —— 在同一个线程上
  等自己就死锁。症状很迷惑：窗口出来了、标题也对，里面却是 `about:blank`，前端
  invoke 永远不返回（`open_pdf_window` 因此是 `async fn`）；
- **`navigator.clipboard` 不可靠**：`tauri.localhost` 不是安全上下文，部分机器上它是
  `undefined`，「复制编号 / 复制清单 / 复制解析结果」会静默失败。文本一律走
  `copy_text`（clipboard-manager 插件），粘贴图片走 `attach_clipboard_image`；
- **命令参数是 camelCase**：Tauri 2 的 `#[tauri::command]` 默认按 **camelCase** 找参数
  （`tauri-macros` 里 `ArgumentCase::Camel` 是默认值），写成 `page_no` 这种 snake_case
  会报 `missing required key pageNo`。所以 `ui/src/api/*.ts` 里的键一律 camelCase
  （`pageName` / `entryId` / `fileName` / `pageNo` / `enableDupCheck` …）。
  这一条曾经让「数据页保存 / 导出 / 媒体」「挂图对话框的文件名」「PDF 页码跳转」静默失效。
- **`<canvas>` 不会被 `inset: 0` 撑开**：canvas 是替换元素，`width/height: auto` 会退回
  300×150，必须显式写 `width/height: 100%`，位图分辨率再交给 JS 按 dpr 设
  （PDF 取图窗口 7% 显示、画面缩在左上角就是这个原因）。

---

## 约定（改代码前先看）

> 完整的开发规则在 [`AGENTS.md`](AGENTS.md)。这里只列最容易被违反的几条。

1. **`carre-core` 与 tauri 无关**。core 可以改（迁移期"零改动"的冻结已经解除），
   但必须带单测，且不许 `use tauri` —— CI 会拦。缺能力优先加在 core 的纯函数里，
   而不是继续往 command 层堆规则。
2. **前端不写业务逻辑**：解析、校验、计算、读写文件一律走 command。
   连「表格列宽」「筛选规则」「导出文本格式」也都在 Rust 侧算好。
3. **数据目录布局不变**：路径一律来自 `carre_core::paths`，前端不许拼路径。
4. **命令返回 `Result<T, String>`**，不 panic；二进制数据（图片、PDF 页）走
   `tauri::ipc::Response`，不走 base64。碰 COM / 重活必须 `async` + `spawn_blocking`。
5. 界面状态存在 core 的 `UiState`（`config.json` 的 `ui` 段），重启保持。

### 知识工程读取（CATIA 参数）

模板块类型「知识工程」：数据不是手填的，而是跑本机 Python 脚本 `read_current_admin.py`
（和解释器同目录）连**当前已打开的 CATIA**，把每个 `.CATPart` 的知识工程参数读回来。

- 设置 → 知识工程：指定 `python.exe` 路径（存 `carre/data/kb_python.json`），可「试读一次」；
- 条目里该块自带「**读取知识工程**」按钮：读到的参数**写回当前条目**（不新建条目）；
- 单个零件：整块竖排（一行一个「名字 + 值」）；多个零件：每块竖排不变、块与块**横排**并带横向滚动条；
- 每块「**已校对**」勾选框在文件名**上方**，状态存在数据里（重读时清零），**查看态也能勾**（自动保存）；
  文件名加粗一行，不显示路径 / 参数个数。

目录详情里「标准件」与「技术条件 / 规格」两栏中间有一条**可拖拽的分割条**（双击回 50%），
比例记在 `carre/data/ui_extra.json`（`ui_extra_get` / `ui_extra_set`）。

脚本失败会翻成人话：连不上 CATIA（多半是权限级别不一致）、没装 pywin32/pycatia、
没打开文档、文档里没有 CATPart。

### CATIA 宏（定位并居中）

模板块类型「CATIA宏」：把「零件号 / 实例名」交给 CATIA **进程内**的 `.catvbs` 宏去
搜索并 Center Graph。和「脚本」块（Python 子进程 + stdout）完全独立，两者互不影响。

- 为什么不再走 pycatia：整车（几万零件）里搜一次 22 秒，跨进程 + 逐层封装 + CATIA
  每次选择都刷新内部表示，三笔开销叠在一起。现在只剩**一次 COM 调用**，搜索和居中
  都在 CATIA 里跑；
- 调用链：`catia.rs`（`GetActiveObject` 取**已运行**的 `CATIA.Application`，绝不新开）
  → `SystemService.ExecuteScript(宏目录, 1, 宏文件, "CATMain", [target])`。库类型
  `1 = catScriptLibraryTypeDirectory`，库名是**目录**、文件名单独传，实参在
  `DISPPARAMS` 里是**倒序**的；
- **宏的接口由宏自己声明**（就两行注释，不用改程序，也不用改 Rust）：

  ```vbscript
  ' @param target 目标零件号
  ' @param length 长度(mm)
  ' @out 重量 单件重量
  ' @out 孔数 孔位数量
  Sub CATMain(target, length)
    ' …宏本体…
  End Sub
  ```

  有 `@param` 就按**声明顺序**生成参数行，每个参数的值可以填 `@块键`（取那个块的
  当前值）或者直接输入字面量；没声明就是老宏，模板里那一个「目标值取哪个块」
  照样有效（只传一个参数）。**参数个数必须和 `CATMain` 的形参一致** ——
  VBScript 对参数个数是严格的，多传一个 CATIA 会弹模态框，调用方就永远等不回来；
  不接收参数的宏写一行 `' @args 0` 明确声明零参（只写 `@out` 也算声明过接口），
  这样程序不会再按老规则塞一个 target 进去；
- **结果里的每个键都会回写**：宏往结果文件写 `键=值`（一行一个），除协议字段
  `ok/err/count/by/sel/cmd/ms` 之外都算输出，按**同名块**写回条目 ——
  写 `重量=1.24` 就落到名为「重量」的块里；键名和块键不一致时在条目的覆盖值里配
  `{回写: {"weight": "重量"}}`。宏只回写业务数据、不写 `ok` 也不会被判成失败
  （`ok` 只有定位宏才需要）；结果文件按 UTF-8 → GBK 兼容读取，`FSO` 写出来的
  中文值不会变乱码；
- 模板里配三项：`选项[0]` 宏文件名、`选项[1]` 目标值取自哪个块、`选项[2]` 状态写回
  哪个块（可空）。条目里可以用 `{宏: "x.catvbs", 参数: {"length": "@长度块"}}`
  覆盖模板默认，和脚本块同一套写法；查看态也能改宏和参数，但只在本次执行生效、
  不写回条目；
- **可以放自己的宏**：宏目录里所有 `.catvbs` / `.CATScript` 都会出现在下拉框里，
  点按钮同样能跑。后缀只认这两种（CATIA 文件系统宏库的语言）；Windows 上随手写的
  `.vbs` 不是 CATIA 宏，改名成 `.catvbs` 即可，内容基本不用动。不要参数的宏就写成
  `Sub CATMain()` 加 `' @args 0`；完全不回写结果文件也算成功
  （只是界面上拿不到任何结论）。宏目录里放着一份 `README.md`，写清了完整的报告
  协议、标准错误码和新增宏的骨架 —— 加新能力照着抄就行。
- 宏目录：设置 → CATIA 宏（`ui_extra.json` 的 `catiaMacroDir`），不配就跟脚本文件夹
  同一个目录；
- **宏文件放在宏目录里，程序不内置**：宏目录（设置 → CATIA 宏）里所有 `.catvbs` /
  `.CATScript` 都会出现在模板和条目的下拉框里，点按钮就执行。宏不打进 exe，改宏、
  加宏都不用重新编译，点下拉框旁的 ↻ 就能刷出新列表；目录空着时下拉框也是空的，
  会明确提示「宏目录里现在一个宏都没有」。`scripts/catia/` 只是开发期的宏样例目录，
  不再是运行期依赖；
- 宏里必须全程 `On Error Resume Next`：`ExecuteScript` 期间冒出的未捕获错误会在
  CATIA 里弹模态框，把调用方**永久**卡住。结论写在 `%TEMP%\carre_catia_result.txt`
  （ASCII 的 `key=value`），后端读完就删 —— `ExecuteScript` 的返回值不可靠；
- 宏文件**不要存成 UTF-8（尤其不要带 BOM）**：CATIA 按 ANSI 代码页读 `.catvbs`，
  BOM 会让解析直接失败，而且报错信息毫无线索。想写中文说明、中文输出键名，把文件
  存成 ANSI(GBK) 就行（程序读宏头和结果文件都兼容 GBK）；保守做法是全 ASCII、
  输出键用英文，再在条目里用 `回写` 映射到中文字的块。
- 结果文件里 `sel=` 是**最终选择集大小**、`cmd=` 是居中实际用的命令名
  （`Hdr` / `Graph` / `Localized`，空 = 三种命令名都被 CATIA 拒了）。后端拿 `ok=1`
  但 `sel=0` 会直接报错，不会出现「界面说成功、CATIA 里什么也没选中」；
- 两个已踩过的坑：`Selection.Item(i)` 返回的是 `SelectedItem` 包装器，取对象必须
  `.Item(i).Value`，否则 `Selection.Add` 静默失败（`On Error Resume Next` 会吞掉）；
  `StartCommand` 在**装配设计工作台**下对部分版本不生效，所以宏里按
  `CATCafCenterGraphHdr` → `CATCafCenterGraph` → `Center Graph` 三级降级。

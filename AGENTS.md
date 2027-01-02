# CarRe 开发规则

> 这份文件是本仓库的**唯一开发规范**。改任何代码之前先读第 0 节；提交之前过一遍第 9 节。
> 规则不是建议：每一条后面都跟着"为什么"，那个"为什么"基本都是已经踩过的坑，
> 不要靠重新踩一遍来验证它。

---

## 0. 三条红线（违反即打回，不需要讨论）

1. **`carre-core` 不许 `use tauri`**。core 是纯领域层，必须能在没有窗口、没有 IPC 的环境里跑。
   CI 会检查依赖方向，这条是自动拦的。
2. **碰 COM 的命令必须是 `async`**。同步命令跑在主线程，会破坏 WebView2 的 STA 公寓，
   表现为**整个 CarRe 窗口直接消失**（0xc0000374 那两次闪退就是这么来的）。
3. **删用户文件只能进回收站**，不许 `remove_file` / `remove_dir_all` 直接删数据目录里的东西。
   已有的出口是 `carre_core::trash`、`cleanup/preview` 那一套，用它们。

### 0.1 电气模块的项目维度（第二条硬边界）

线束 / 器件 / 电源分配**都挂在项目下**，项目之间零共用文件（`data/json/harness/p-0001/`）。
所以：

- **不许写 `harness_root().join(id)`**。路径一律走 `project_dir(project)` 或
  `store::load_in(project, id)`。漏一处的后果不是少点数据，而是**静默读写到别的项目的
  同名线束** —— 找 id 会找到两个结果，改的是另一个项目。
- **每个线束命令必须带 `project`**。前端不要绕开 `api/harness.ts` 的 `harnessCall`
  直接 `invoke`（少一个参数，后端一律拒绝）。
- 写操作还要核「这条线束的目录在不在本项目里」（`store::save`）：切项目时上一个项目的
  保存请求可能还在飞，回来时已经指向新项目了。
- **复用只能是派生（复制 + 换 id），不能共享**。共享会让「B 项目改一处 A 跟着变」。

契约见 `docs/harness-model.md` §0.1，理由见 `docs/harness-architecture.md` §6.0。

---

## 1. 分层：谁能调谁、谁该放什么

| 层 | 位置 | 只许做 | 不许做 |
|---|---|---|---|
| 领域 | `crates/carre-core/` | 数据结构、规则、持久化、解析、规格 | `use tauri`、拿 `AppHandle`、关心窗口、写 UI 文案以外的控制流 |
| 命令 | `crates/carre-tauri/src/commands/` | 收参数 → 调 core → 序列化 → 映射错误 | 长业务规则（见下）、直接 `fs::write` 到数据目录 |
| 适配 | `crates/carre-tauri/src/*.rs`（`catia` / `stitch` / `xlsx` / `query` / `logging`） | 与外界的边界（COM、OOXML、协议解析） | 一个文件里同时放 `#[tauri::command]` 和 200 行业务判定 |
| 前端 | `ui/src/` | 编排、展示、交互 | 复制后端的业务规则；`invoke` 直接写在 `.vue` 里 |

**判断标准（很实用）**：如果这段逻辑"换一个入口（CLI、另一个窗口）还得一模一样地跑一遍"，
它就该在 core；如果它只是"把前端给的参数翻译成一次调用"，它才留在 command 层。

### 1.1 已经存在的技术债，不要再加重

- `crates/carre-tauri/src/catia.rs` 目前同时是"COM 适配器 + 宏协议解析 + 文案拼装 + IPC 命令"。
  **新增宏能力时不要在它里面塞业务判定**，往 `MacroSchema` / `parse_macro_schema` 这类纯函数里加，
  纯函数必须能单测（不连 CATIA）。
- 后端与前端**目前都回到 §1.2 线内了**（`scripts/check.ps1` 开头的规模盘点为准，
  它只报告不判失败 —— 别看到绿就以为可以随便长）。拆的口径固定成两条，以后照这个办：

  1. **测试外置**：`#[cfg(test)] #[path = "xxx_tests.rs"] mod tests;`，测试文件里直接
     写 `use super::*;`。**不要再包一层 `mod tests { }`** —— 包了以后 `super` 指的是外面
     那个测试模块，`Template` / `BlockKind` 这些全都找不到。测试私有的辅助函数若要用
     模块内的私有函数，把那个函数放开成 `pub(crate)`，再在父模块写一行
     `#[cfg(test)] pub(crate) use xxx::{…};`。
  2. **按用途拆子模块**：`xxx.rs` + `xxx/` 目录，原文件留 `mod a; pub use a::*;`，
     对外路径 `specs::foo` / `page::delete_page` 一行都不用改，调用方无感。已经这样拆的：
     `specs/`（旋转 / 入库 / 回收站 / 覆盖度）、`page/`（回收站 / 工具页）、
     `template/`（存读 / 回收站）、`commands/parser/`（导出 / 速查 / 看板）。
     子模块开头写 `use super::*;` 就能拿到父模块的导入与私有项；父模块 `pub use` 出去的
     东西也会被带进来，所以兄弟模块之间可以直接互用。

  这两条也适用于**前端**：`PartRows`（数据形状）之类的小工具放 `.ts`，纯展示的一段
  单独成 `.vue`，父组件只留状态 —— 见下一条。
- 前端现在最接近上限的是 `views/ParserView.vue`（895，压 900 的线）。块渲染路径上的
  `EntryForm.vue`（块表单：状态 + 分组排版）与 `EntryField.vue`（单块：标签 + 控件）以前是
  一个 670 行的文件，已按「谁持有状态 / 谁只画」拆开：**改块类型时两边都要看**，
  加控件加在 `EntryField`，加状态加在 `EntryForm`（能力通过 `entryFieldApi.ts` 的
  `EntryFieldApi` 传下去，子组件只调用、不持有）。拆这类文件之前要在实机上把各类块的
  查看态 / 编辑态点一遍（拆错了只会在某个不常用的块上出问题，你不会立刻发现）。
- 前端 `ui/src/ui/query.ts` 与后端 `crates/carre-tauri/src/query.rs` 是同一套搜索语法的两份实现。
  改任何一份，必须同时改另一份，并补 `testdata/query_cases.json` 的用例（见 §5.3）。
  **这份 JSON 两边都在跑**（`crates/carre-tauri/src/query.rs` 的 `shared_cases_with_frontend`
  与 `ui/tests/query.test.ts`），改完一侧不跑另一侧，CI 会替你想起来。

### 1.2 文件规模上限（软约束，超了要说明理由）

| 类型 | 建议上限 |
|---|---|
| `carre-core/src/*.rs` | 800 行 |
| `commands/*.rs` | 800 行 |
| `ui/src/views/*.vue` | 900 行 |
| `ui/src/components/**/*.vue` | 600 行 |

| `ui/src/composables/*.ts` | 300 行 |
| `ui/src/ui/*.ts`（纯函数） | 400 行 |

超限的解法不是"再挤一挤"，而是把可复用的逻辑提成 composable（`ui/src/composables/useXxx.ts`）
或 core 里的纯函数。**新代码不许让已有超限文件继续变长**——要加功能先拆。

拆分的通用口径（下面 §1.2.1–§1.2.6 都是它的实例，不要逐条背）：

1. **按「谁持有状态」拆，不按界面看起来是几块拆。** 子组件默认只画 + emit；
   例外是「保存单位就是它手上那份数据」（`EntryTable` 就地改 `draft`，因为整条
   `draft` 才是保存单位，子组件再持副本必然漏）。
2. **会失败的那一段单独成 composable**（写盘、挂图、IO）。失败时怎么收场
   （框要留着、不切条目、不关窗）写在它自己的 `catch` 里，不要散在视图。
3. **纯换算 / 判定提成 `ui/*.ts` 的纯函数**，那才是能被单测钉住的部分 ——
   组件里算错通常不报错，只表现为「看起来差一点」。
4. 下面这些小节是**现状记录**，不是新代码要照抄的模板。改了结构就同步那张表；
   过时的条目直接删（见 §8 最后一条）。

`./scripts/check.ps1` 开头会打印**规模盘点**：超过上表的文件逐条列出（只报告，
不判失败 —— 存量太多，卡了就没法交付）。交付说明里如果清单非空，要写一句为什么
这次没拆。

### 1.2.1 模板编辑器：父持草稿，区块只报事件

`TemplateView.vue` 曾经 1574 行（超出 §1.2 上限近一倍），现在按「区块」拆开：

| 文件 | 管什么 |
|---|---|
| `views/TemplateView.vue` | 清单、工具栏、基础字段、校验 —— **草稿的唯一持有者** |
| `components/template/BlockSection.vue` | 块列表 + 加 / 改 / 删 / 拖（内嵌块弹窗） |
| `components/template/TableSection.vue` | 表的属性 + 列列表 + 拖（内嵌列弹窗） |
| `components/template/BlockEditDialog.vue` / `ColumnEditDialog.vue` | 打开时克隆、确定时回传 |
| `ui/templateForms.ts` | 表单 ↔ core 数据的纯转换（`选项` 按块类型拼装） |
| `composables/useRowDrag.ts` | 表格行拖动排序，**每张表一个实例** |

三条规矩：

1. **结构性增删改一律 emit 回 `TemplateView`**，由它写 draft。别在子组件里
   `props.blocks.push(...)` —— 草稿只有一处持有者，多一处就要多一处同步。
2. 表的**属性**（键 / 行键列 / 列宽 / 三个开关）是例外：就地改父给的 `table` 对象，
   与拆分前完全一致（整页靠 `dirty` 的 JSON 快照判断有没有改动）。这里再套一层
   v-model 只会多一份要同步的状态。
3. 弹窗的表单状态留在弹窗内（打开时克隆、关掉丢弃），父组件不持有半成品；
   键空 / 键重名这类校验也留在弹窗里。

拖动排序**每个表一个 `useRowDrag` 实例**：以前两处共用一个 `drag` 状态，
拖列表时块表也会跟着高亮（`rowClassOf` 不区分哪张表）。



### 1.2.2 数据页：表格与导入导出搬出去，`draft` 仍在视图里

`PageView.vue` 原本 2040 行，分三刀拆到 877 行：

| 文件 | 管什么 |
|---|---|
| `views/PageView.vue` | 查看/编辑两态、草稿的读入与落盘、右键菜单动作 —— **`draft` 的唯一持有者** |
| `components/pages/EntryList.vue` | 左栏：多选条、拖动高亮、条目行内容（分组树的壳在 `common/GroupTreeNode.vue`，这里只填 `#row` 插槽） |
| `components/pages/EntryMenu.vue` | 条目右键菜单（分区 + 子菜单 + 键盘导航，teleport 到 body） |
| `components/pages/EntryTable.vue` | 表格：行 / 列的增删改、右键菜单、列定义弹窗、复制框选、CSV 导入 |
| `composables/useEntryDrag.ts` | 侧栏拖动的全部指针判定（阈值、组标题优先、落点前后、吞 click） |
| `composables/useEntrySelection.ts` | 多选模式、勾了哪些、Shift 连选、点一下是打开还是勾 |
| `composables/useTableLayout.ts` | 表格显示参数：列 / 行 / 列宽 / 行高 / 对齐 / 合并相同 |
| `composables/useTitleBlock.ts` | 条目标题取自哪个块（整页统一，`ui_extra` 的 `titleBlock:<页名>`，落数据库 `ui_kv`） |
| `composables/usePageIo.ts` | 导出 / 导入 / 删整页（弹框 → command → 提示） |
| `ui/entrySelect.ts` | 多选的集合运算（纯函数） |
| `ui/entryTitle.ts` | 块值 → 标题那一行字（纯函数，三种值形态） |
| `ui/contextMenu.ts` | 右键菜单摆位（贴边翻面） |
| `ui/csvImport.ts` | CSV → 行的对齐规则（认表头、按需加列、对不上留空） |
| `ui/groupTree.ts` | 分组树的纯逻辑：迁移、父子查询、深度、移动合法性、建树、路径、重名、搜索过滤 |
| `composables/useEntryGroups.ts` | 分组状态与落盘（**条目侧栏和模板清单共用**，`nested` 开关） |
| `components/common/GroupTreeNode.vue` | 递归渲染一层组（组标题 + `#row` 插槽 + 递归 children），两个页面共用 |
| `components/common/TreeFilterBar.vue` | 侧栏树工具条：搜索框 + 全部展开 / 全部收起（两边共用，只 emit） |

`EntryTable` 是**就地改草稿**（`draft.表.行` / `draft.表列`），不像模板编辑器那样
emit 回父：数据页的保存单位就是整条 `draft`，子组件再持一份副本，保存时必然漏。
它只 emit 两件事：`dirty`（父组件标脏）和 `widths-changed`（列变了要重算列宽）。

`EntryList` 反过来，**什么都不改**：勾选、建组、拖动落点全 emit 回视图，因为那些
动作要么要动草稿（切条目之前先 flush），要么要写 `ui_extra`。条目行与组标题分两处画：
组标题（还有嵌套递归）在 `common/GroupTreeNode.vue`，条目行由 `EntryList` 填 `#row`。
`useEntryDrag` 的落点判定靠 DOM 约定找元素，所以 `.entry[data-id]`、`.group-head[data-group]`
这两个属性和 `drop-target` / `drop-before` / `drop-after` 三个 class **不能改名**。

拆 `useTableLayout` 时记一条：**编辑态看草稿，查看态看 `payload`**。
`payload.widths` 是按已保存的条目算的，刚拨「列宽自适应」还没保存时那份不会变，
界面上就像开关没反应 —— 编辑态要用 `entry_widths` 当场重算（`refreshDraftWidths`）。

### 1.2.3 标准件目录：选中在视图，选型夹在 composable

`CatalogView.vue` 原本 1393 行。它天然分四块（选型夹 / 清单 / 详情 / 右键菜单），
拆的时候按「谁持有状态」分，不按「界面上看起来是几块」分：

| 文件 | 管什么 |
|---|---|
| `views/CatalogView.vue` | 当前选中编号、搜索、类别、分组动作、各面板接线 —— **`active` 与 `detail` 的唯一持有者** |
| `composables/useCatalogPick.ts` | 选型夹数组、三段候选缓存、复制清单；`rows` 用 getter 传（搜索会整个换掉目录） |
| `ui/catalogPick.ts` | 型号拼装、筛选、↑↓ 落点、并组目标、候选过滤 —— **纯函数** |
| `components/catalog/PickTray.vue` | 选型夹：三段代号、复制清单、拖高度（拖完 emit `commit` 才写盘） |
| `components/catalog/CatalogList.vue` | 左栏清单：筛子、表头、行；勾选 / 选中 / 右键全部 emit |
| `components/catalog/CatalogDetail.vue` | 右栏详情：2×2 表、同组成员、借用来源、组内数据来源标记 |
| `components/catalog/RowMenu.vue` | 右键菜单（teleport 到 body，列表是 `overflow:auto` 会被裁） |

三条规矩：

1. **筛过的行只算一次**（`filterRows`）。`CatalogList` 收的是结果，不再自己判断一遍；
   计数（总数 / 缺图 / 选型）由视图传进去，子组件只负责显示。
2. **选型夹的增删只在 `useCatalogPick` 里**，`PickTray` 里的 `v-model` 只改三段代号
   （那是这条记录自己的字段）。子组件再持一份 `picks` 副本，复制清单就会复制到旧数据。
3. **右键菜单只发 `act(kind)`**，具体动作在视图里做 —— 那里才拿得到选型夹、分组接口
   和正在看的那一条。列表 `.c-check` 上的 `@click.stop` 不能去掉（否则勾选会连带换选中，
   用例会红）。

### 1.2.4 图片区：一栏一个组件，裁剪会话在 composable

`SlotPanel.vue` 原本 1035 行（组件上限 600）。左右两栏除了标题行以外逐字相同，
所以先把「一栏」提成组件，再把裁剪会话提出来：

| 文件 | 管什么 |
|---|---|
| `components/catalog/SlotPanel.vue` | 组装：读槽位、两栏、工具栏、分割条、快捷键、换编号清会话 |
| `components/catalog/SlotPane.vue` | 一栏：标题条 + 画布 + 空态挂图 + hover 工具条 + 借用提示；标题行用 `#head` 插槽 |
| `components/catalog/CropBar.vue` | 裁剪条那两行（纯展示 + 转发） |
| `composables/useSlotCrop.ts` | 框 / 组 / 目标槽位、「生成并挂图」 |
| `ui/slotCrop.ts` | 标号顺序、按槽位分批、颜色与计数（纯函数） |

两条：

1. 画布的 `rotateBy` / `zoomBy` / `fit` 由 `SlotPane` 用 `defineExpose` 转出去，面板的
   快捷键按 `activePane` 决定转哪一栏 —— 别再让两栏各存一个 canvas ref。
2. 进裁剪模式时如果当前栏没图，是**面板**把当前栏挪到有图那栏再 `start(slotName)`；
   `useSlotCrop` 不知道「哪一栏有图」，知道了就要和 `activePane` 同步，多一处状态。

### 1.2.5 图片查看器：坐标换算是纯函数，画法不碰状态

`ImageCanvas.vue` 原本 790 行（组件上限 600），而且里面混了**三套坐标系**：

| 坐标系 | 谁在用 |
|---|---|
| 屏幕（画布 CSS 像素） | 指针事件 |
| 转正后位图像素 | 裁剪框 —— 交给后端，后端按同一个旋转角裁 |
| 源图像素（**没转过**的图） | 光标读数、放大镜 |

混一次的表现是「框选整体偏一格」「放大镜看的不是光标下那个点」，只有肉眼能发现。
所以先把换算抽干净：

| 文件 | 管什么 |
|---|---|
| `components/ImageCanvas.vue` | 状态 + 事件：读盘、指针、ResizeObserver、每帧组装 |
| `components/image/CanvasHud.vue` | 底部那一条（标题 / 比例 / 读数 / 六颗按钮），`#tools` 插槽给父组件加按钮 |
| `ui/imageView.ts` | 坐标换算纯函数：`fitView` / `clampPan` / `zoomAt` / `screenToSource` / `screenToRotated` / `rotatedToScreen` |
| `ui/imageDraw.ts` | 画法：底图、十字带、已提交的框、正在拖的选区、放大镜；`CropMark` 类型也在这儿 |

两条约定：

1. **画法只吃 `ctx + ViewFrame + 数据`**，不读组件里的 ref —— 一旦读 ref 就又绑回去了。
   `CropMark` 从 `ImageCanvas.vue` 挪到 `ui/imageDraw.ts`（原来三处从 .vue 里 import 类型，
   等于让纯函数依赖组件）。
2. `draw()` 里的**绘制顺序不能改**：十字带 → 已提交的框 → 正在拖的选区 → 放大镜。
   裁剪框必须压在十字带上面，否则边界被高亮带盖住就判断不了有没有框到位。

缩放那条性质要记住：**锚点不动**（`t' = p - (p - c) * k`），`imageView` 的用例是拿
`screenToSource` 前后对比钉住的 —— 少减一个 `cw/2` 就会整体漂，肉眼很难看出。

### 1.2.6 PDF 取图窗口：视口 / 挂图 / 上下文三段切开

`PdfCropPane.vue` 拆完第一刀还有 821 行（组件上限 600），超的那部分几乎全是脚本。
这个窗口是**独立窗口**（`label = "pdf"`），不读 store、不 import 视图层，所以按
「一件会失败的事」切，而不是按界面切：

| 文件 | 管什么 |
|---|---|
| `components/pdf/PdfCropPane.vue` | 框选交互（拖框 / 右键平移 / 滚轮）、槽位、清单动作、各面板接线 —— **框数组 `rects` 的唯一持有者** |
| `composables/usePdfViewport.ts` | 缩放 / 平移 / 旋转、页面比例 ⇄ 画布坐标、画布尺寸、每帧绘制 |
| `composables/usePdfAttach.ts` | 「生成并挂图」—— 唯一写盘的一段 |
| `composables/usePdfWindowContext.ts` | 编号 / 名称 / 页次、`carre:pdf-code` 联动、换编号作废旧框 |
| `composables/usePdfDocument.ts` | 打开 / 渲染 / 翻页 / 页次校准；持有 `path`、`pages`、`index`、`offset`、位图 |
| `ui/pdfKeys.ts` | 按键 → 命令名（纯函数） |
| `ui/pdfGeometry.ts` | 页面比例 ⇄ 画布坐标（含旋转、缩放、平移），纯函数 |
| `ui/pdfDraw.ts` | 把位图和框画到 canvas（线宽要除以 scale 那一套） |
| `ui/pdfSlots.ts` | 槽位名 / 颜色 / 徽章类型、按槽位分批 |
| `ui/pdfStatus.ts` | 标题、文件名、状态栏、「手册 P? = PDF 第 ? 页」等文案拼装 |
| `components/pdf/CropToolbar.vue` | 顶栏三行（纯展示 + 转发，不持状态） |
| `components/pdf/CropCanvas.vue` | canvas + 删除徽章 + 中央提示；只发原始指针事件 |
| `components/pdf/CropPanel.vue` | 右侧面板：选槽位、已框清单、生成并挂图 |

这几条不能破：

1. **视口只读位图，不读草稿**。`rects` / `live` 用 getter 传进去，框归面板管 ——
   这样视口才能单独测（`pdfViewport` 的用例不挂 canvas，只喂数字）。
2. **`panLimit` 不是「超出部分的一半」**：它还留页面 40% 的余量，让人能把页面拖偏
   看边角。写用例时按直觉断言 `(dw-cw)/2` 会红，那不是 bug。
3. **挂图失败必须留框**。这条写在 `usePdfAttach` 的 `catch` 上，且有用例钉着
   （在 catch 里清空 `rects` 会当场变红）—— 框是照着 PDF 一格格拖出来的，重来一次
   几十秒就没了。

4. **坐标换算只在 `pdfGeometry` 里做一次**，绘制和「屏幕 → 比例」共用同一个
   `Geometry`。两边各算一套的结果是「框和眼睛看到的位置差一点」，旋转 90° 后最明显。
   它的单测里有一条「来回换算能回到起点」，把 `Math.cos(-rad)` 改成 `Math.cos(rad)`
   会当场变红。
5. **渲染请求号**（`usePdfDocument` 里）：翻页快于渲染完成时，迟到的位图必须
   `close()` 并丢掉，否则翻一页漏一张（一张几十兆）；失败时也要清掉旧位图，
   旧图配新页会裁错地方。`tests/pdfDocument.test.ts` 里手工制造了这个竞态。
6. **`CropCanvas` 不碰业务状态**：父组件通过 `defineExpose` 拿 `canvas` / `host`
   两个元素（测量尺寸、读鼠标相对位置、抓指针），事件原样往上抛。

`onMounted` 的先后顺序也是约定：`usePdfViewport` 在 setup 里先调用，它的挂载钩子
先注册、先跑（拿 canvas 与 ctx），面板自己的 `onMounted` 才去问上下文和打开上次
那份 PDF。反过来会出现「第一帧画不出来」。

### 1.3 侧栏拖拽只有一套：指针事件

拖动逻辑在 `ui/src/composables/useEntryDrag.ts`（`PageView.vue` 只接落点动作），
用 `pointerdown/pointermove/pointerup` 自己算落点，
**不要给元素加 `draggable="true"` 或 `@dragstart/@drop`**：WebView2 里 HTML5 拖放不可靠，
而且它一旦生效就会吃掉 pointer 事件，两套机制互相打架。历史上组标题上挂过 `@drop`，
从来没触发过（条目行是 `draggable="false"`），"拖进组"这个功能等于空着。

落点只有两种，都在 `useEntryDrag` 的 `drop` 里分派：

| 压在什么上面 | 结果 |
|---|---|
| `.group-head`（组标题行，带 `data-group`） | 整条归进那个组 |
| `.entry`（条目行，带 `data-id`） | 排序；若目标条目属于别的组，先跟着换组 |

`dragOverGroup` 用 `null` 表示"没压在组标题上"，**不能**用空串——空串是"未分组"这个**真实存在**的分组
（未分组的组 id 就是空串），两者必须能区分，否则拖到「未分组」标题上会被当成「没拖到组上」。
这条已经被 `ui/tests/entryDrag.test.ts` 钉住（把 `?? ''` 写成 `|| null` 会当场变红），
同一份用例还守住了「5px 才算拖」「落在别的组的条目上要先归组再排序」「拖完那一下 click 要吞掉」。
另外 `ui_extra`（业务键落数据库 `ui_kv`）里存的分组只认 `entryId`，条目删掉后残留的 `assign` 项由
`saveGroups` 里的 `pruneAssign` 顺手剔掉（`entries()` 为空时跳过，否则会清空整页分组）。

### 1.3.1 分组是一棵树，引用一律用组 id

分组从平铺列表换成了树（`{ id, name, parent }`），**所有引用都改用组 id，不再用组名**。
原因很直接：嵌套之后同名组可以出现在不同父组下面（哪怕全树强制唯一），按名字反查
一定会写错地方；而且改名会一次性把所有引用打断。现在：

- 落盘格式 `{ v: 2, groups: [{id, name, parent}], assign: { 条目id: 组id } }`；
  老格式（字符串数组 + 按名字引用）由 `normalizeGroups` 在第一次读时**一次性迁移**，
  迁移里带五条兜底：父组没了拉回根、超过 5 层拉回根、重名补「 2」、
  `assign` 指向不存在的组就当未分组、删组只上提子组不级联。
- `MAX_DEPTH = 5`，超了 `addGroup` 直接报「最多 5 层：这一组已经在第 N 层了」；
  `canMove` 拦「挂到自己或自己的子孙下面」（成环）和超深两种移动。
- 折叠 = **不渲染 children**（不是 CSS 隐藏），这样被收起来的条目真的不在 DOM 里。
- DOM 契约只换了语义没换名字：`.entry[data-id]`、`.group-head[data-group]` 照旧，
  但 `data-group` 现在是**组 id**（未分组仍是空串）。

递归渲染抽在 `components/common/GroupTreeNode.vue`，条目侧栏和模板清单都复用它 ——
两边只提供 `#row` 插槽画自己的行（条目画标题 + 时间，模板画块数/带表/随页锁定），
以及一个 `idOf` 取行键（模板摘要没有 `id`，靠模板名当键）。**别再各写一份递归**：
以前 `EntryGroupNode.vue` 就是只服务条目的，模板侧想加子组只能再抄一遍。

**缩进由 `.g-children` 容器承担，不要改回行内 `padding-left: depth*N`。** 侧栏只有
215 / 230px，行内缩进五层就吃掉 50px，再加上 hover 冒出来的三个按钮，名字直接没了；
真实 bug 是 `.group-name` 当年没有 `min-width: 0`，flex 项不肯缩到内容以下，
长名字连省略号都出不来，被 `.list` 的 `overflow: auto` 硬切掉。现在的口径：

- 每层 `margin-left: 10px` + 一条 `border-left` 引导线，行本身固定内边距
  （组头 6 / 条目 26 —— 组名起点是 `6 + caret 12 + gap 6 = 24`，条目要比它靠右一点，
  「这条属于上面那个组」才看得出来；写 18 时条目比组名还靠左，看着像挂在上一级）；
- 名字一律 `min-width: 0` + 省略号，`title` 给全名（组名全树唯一，够认人）；
- 操作按钮放 `.head-actions`（`position: absolute`）浮在右侧，**不参与排版**；
- 根组加粗 + 只有根组画分隔线，深层靠引导线，不然一路横线像表格。

**整栏收起 / 排序**（只有条目侧栏有）：

- 收起状态在 `stores/app.entryListMini`（`toggleEntryList`，Ctrl+B 注册在
  `EntryList` 内 —— 条目栏只在数据页存在）。**不要下放到组件局部状态**：切页会
  重建 `EntryList`，状态留在组件里每换一页就弹回来。收起态必须留一条能点开的窄边，
  这是「收起后还能不能回来」的唯一入口。
- 排序偏好按页存（`ui_extra` 的 `entryGroupsSort:<页名>`，落数据库 `ui_kv`），读写都在
  `composables/useEntrySort`。**排序作用在树上，不参与建树**：
  `ui/groupTree.sortTreeByTitle` 只重排每个节点的 `entries`，组的先后和 `total` 都不动。
  别改成「先排 entries 再 buildTree」——那也能work，但会把「组顺序」和「组内顺序」
  耦在一起，将来想按组名排就会互相干扰。

**搜索与展开收起**：工具条是 `components/common/TreeFilterBar.vue`（两个侧栏共用），
筛选规则在 `ui/groupTree.filterTree`，展开状态在 `useEntryGroups` 的 `expandAll` /
`collapseAll`。三条别改坏：

- 组名命中的**整组留下**（含组里所有条目），否则搜「支架」只看到一个空组标题；
- 只命中条目时留它**和通往它的祖先组**，沿途 `total` 按筛完的条数重算 ——
  不重算的话组头数字和看到的东西对不上；
- 搜索期间 `rowState.forceOpen = true`，让 `GroupTreeNode` 忽略折叠状态：
  命中的条目藏在收起的组里，等于「搜了没反应」。这也意味着搜索时点「全部收起」
  看不出效果，属预期。

### 1.4 blob URL 与图片预览

后端给的是字节，`<img>` 要先 `URL.createObjectURL` 包一层，而这些 URL **不会自己回收**。
统一用 `ui/src/ui/blobUrl.ts` 的 `makeBlobUrl` / `releaseBlobUrl` / `releaseBlobUrls`，
并且**在换掉它和 `onBeforeUnmount` 时都还回去**（历史问题：四处建了都不还，
来回翻条目时几十张原图一直躺在内存里）。

### 1.5 composable 不是垃圾桶

拆分拆多了会滑向另一个极端：每个视图都配一个 `useXxx`，里面只是把 `ref` 转手一次，
视图里该乱还是乱。判定标准只有一条 —— **这段东西提出来之后，能不能单独测一次**。

提成 composable 的信号：

- 一组状态和一组动作成对出现，视图里只剩调用（`usePdfViewport`、`useSlotCrop`）；
- 有一件会失败的事，失败时的收场要集中（`usePdfAttach` 的「留框」）；
- 状态要跨组件共享且不属于全局（`useCatalogPick`）。

不该提的信号：

- 只是把 `const a = ref()` 换个文件放，视图里照样直接读写它；
- 参数传 `props` 的**值**而不是 getter。

四条写法约束：

1. **入参一律传 getter**（`() => props.code` / `() => state.value`）。composable 的
   函数体只执行一次，传值等于拍一张快照，之后父组件换了它不知道；传整个
   `reactive` 对象又会把父子状态黏在一起，改一处两边都动。
2. **不许在 composable 里复制父状态**。真要一份副本（防抖、回滚）就在注释里写清
   谁是权威、什么时候同步 —— `PickTray` 那版就是复制了 `picks`，界面上改了、
   复制清单还是旧值。
3. **生命周期钩子的执行顺序 = 注册顺序**。`usePdfViewport` 必须在 setup 里先调用，
   它要先拿到 canvas 与 ctx；依赖顺序颠倒不会报错，只是第一帧空白。
4. **创建与清理成对**：`requestAnimationFrame` / `ResizeObserver` / `listen` /
   `URL.createObjectURL` 在同一个 composable 里建，就必须在它的 `onBeforeUnmount`
   里还。跨文件的清理一律算 bug。

### 1.5.1 接插件解析：规则是数据，解析是纯函数

- **规则只在 `carre-core/src/connector.rs`**（`PRODUCTS` / `CATEGORIES` / `GROUPS` /
  `HOUSING_CATEGORIES` / `ALLOC1` / `ALLOC2` / `TAB_WIDTHS` … 一组 `const` 表 + 按位切分）。前端 `ConnectorView.vue` 只负责把 `segments` 画成
  色块，**一条规则都不许复制过去**：以后 Excel 导入、CATIA 读回来的型号也要走同一套，
  前端各写一份必然对不上。
- **加一家厂商 = `Rule` 加一个分支 + 一个 `parse_*` + 一组单测**，界面加一个单选按钮
  （`ConnectorView` 的 `RULES`，去掉 `pending` 标记）就行。别改 `Parsed` 结构。
- **`DJ` 底下有两套文法**：端子（分类 2/4/6/8）和护套（分类 3/7）。分派靠「DJ 后面
  第一位」，所以**分类号不许重叠** —— 以后加第三个品类，先确认它的分类号没被占。
  两套的字段也不同（端子有分组/导线/材质，护套有孔数/插片宽/配用），别硬挤进一套。
- **两份资料对不上时两个都报**（见 `ALLOC2_ALT`：配用第二位 2 / 4 / 5）。这种地方
  不是「选一个更像的」，是**把分歧写进 `notes`**：抄错一位就是整批货装不上。
  同理，资料里没给的表（端子包装代号、端子型式代号、材质代号 3）就让它空着。
- **返回值是 `Segment { text, field, meaning, ok }` 的数组**，不是拼好的字符串。
  `ok=false` 表示这一段在表里找不到 —— 界面靠它标红、人靠它一眼看出是哪一位错了。
  改成只返回一句话，这一页就没法用了。
- **认不出不算异常**：返回 `kind = "unknown"` + 低 `confidence` + `notes` 里写清理由，
  绝不 panic、也不硬凑一个看起来对的字段。文档里空着的表（比如包装代号只有
  `S = 链式`）就直说空着，别自己编代号 —— 编出来的代号会被当成事实抄进 BOM。
- **`spec_key` 故意不含材质 / 包装 / 镀层 / 特殊标记**：那四样是同一规格的不同采购
  形态。改这个口径要先问：BOM 上它们算不算同一条。

### 1.6 依赖与打包体积

`ui/src/main.ts` 里 **Element Plus 是整包引入**（`import ElementPlus from 'element-plus'`
+ 全量 CSS），主 chunk 现在 1.12 MB（gzip 368 KB），这是已知的、暂时不动的债。

- **不许再引入第二个 UI 组件库 / 图表库 / 日期库**。要图表就用 canvas 自己画
  （`ui/pdfDraw.ts`、`ui/imageDraw.ts` 都是这么来的），要日期就用 `Date`。
- 新增依赖前先看 gzip 体积，并在提交信息里写一句「为什么必须加」。能写成
  30 行纯函数解决的，不要加包。
- 引入要指名到子路径（`lodash-es/xxx`、`dayjs/plugin/xxx`），**不许 `import _ from 'lodash'`**。
- 视图已按路由分包（`views/*` 各自成 chunk）。新页面必须能被路由懒加载，
  不许在 `App.vue` / `main.ts` 里静态 import 视图。

---

## 2. 新增一种「块类型」的固定清单

块类型现在是**注册表**驱动，不再是"六处白名单手工同步"。加一个类型只改 2 处，
其余全部自动跟上：

1. `crates/carre-core/src/block.rs` —— `BlockKind` 加变体 + `parse`/`as_str` 加分支
   + `BLOCK_KINDS` 里加名字（同一个文件里的三小步）。
   **`BLOCK_KINDS` 是唯一权威清单**：命令层的 `block_kinds` 直接返回它，
   模板校验靠 `is_known` 判断，谁也别再抄一份数组。
   core 的两个用例（`every_listed_kind_round_trips` /
   `block_kinds_covers_every_known_variant`）会把"常量 ↔ 枚举"钉死，漏一个就红。
2. `ui/src/ui/blockKinds.ts` —— 需要专用录入控件（不是普通输入框）时，
   往 `SPECIAL_FIELDS` 里加一条 `{ component, props }`。

可选（按需）：

3. `ui/src/views/TemplateView.vue` —— 这个类型在模板编辑器里要配参数时，加一段配置表单。
4. `ui/src/ui/blockKinds.ts` 的 `TITLE_EXCLUDED` / `COPY_EXCLUDED` —— 只有当它
   "不能当标题"或"不能被复制"时才往里加（默认是能）。

**硬要求**：查看态和编辑态必须都能渲染这个块。现在两者共用 `EntryForm.vue` 里的
**同一个** `<component :is>` 分支（专用组件只多收一个 `readonly`），所以这一点由
结构保证；新写控件时组件必须接受 `readonly`，查看态不许出现"按钮整块消失"，
只能"按钮在、但不写回数据"（临时选择放组件本地的 `localPick` / `localArgs`）。

> 历史事故：脚本块、CATIA 宏块都出现过"只读界面没有执行按钮"，原因是当时查看态与
> 编辑态是两段并列的 `v-if` 链、只改了一处。改成注册表 + 单一分支之后这类漏改
> 在结构上不可能再发生 —— **别再退回两段链的写法**。

### 2.0 复合块：组 / 表格 / 交叉引用

这三种块的值不是一段文字，加它们时**下面几条是边界，不是建议**：

| 块 | 值 | 边界 |
|---|---|---|
| 组（选型 / 原理图 / 线束 / 分组） | `{子键: 值}` | 只装**录入型**子字段（`BlockKind::is_group_child`：文字/长文本/数值/日期/下拉/链接/标签/附件）。不套组、不套表格、不放图片 —— 校验会挡保存。子键只在组内唯一，和顶层块键是两个命名空间，**别加全局去重** |
| 表格 | `{列: [ColumnDef], 行: [{…}]}` | 列定义**跟着这一条走**（自包含），所以一个模板可以有多张表；模板级的 `表` 仍是"这一页共用一张"，两者并存 |
| 交叉引用 | `{页, 条目, 键, 文本, 时间}` | `条目` 存**内部 id**（标题会改，id 不会）；`文本` 是快照。显示优先读当前值，读不到才回落快照并标"断链" |

几条容易踩的：

* **预设只有一份**：`crates/carre-core/src/block_group.rs` 的 `GroupPreset::sub_blocks()`，
  前端经命令 `block_presets` 拉（`ui/ui/blockPresets.ts` 缓存一次）。别在前端再抄一份
  —— 抄过的白名单都出过事（见 `block.rs` 顶部注释）。
* **组块不用 `EntryForm` 递归渲染**：`GroupField.vue` 自己画子字段。用 `EntryField`
  会成 `blockKinds → GroupField → EntryField → blockKinds` 的环。同理
  `TEXT_KINDS` / `TITLE_EXCLUDED` / `COPY_EXCLUDED` 挪到了 `ui/ui/textKinds.ts`。
* **表格块复用 `EntryTable.vue`**，通过 `blockValue` 参数决定读写谁（给了它就不碰
  `draft.表`）。原来直接摸 `props.draft.表` 的地方都收进了 `tableData()` —— 漏一处
  就是"界面上改了、存下去没变"。
* **交叉引用不做反向索引**："谁引用了我"靠全库扫，页数不多，少一处会不同步的状态。
* **交叉引用的「定位」走 `requestNav`**（唯一导航入口）：`tool: page:<页>` +
  `pageName` + `entryId`，目标页的 `onMounted` 用 `consumeNav` 取走并选中那一条。
  别直接改 `activeTool` —— 那会绕过「当前页还有未保存的草稿」的询问，跳一下丢一路改动。
* **表格块的建表时机要 `watch(readonly)`，不能只在 `onMounted`**：`EntryForm` 在
  查看 ↔ 编辑之间切换时**不重新挂载**，只靠 `onMounted` 的话，从查看态进来的表
  永远是空的，界面上只剩一句提示。建出来的表先放本地（`local`），第一次真动它
  （`@dirty`）才写回条目 —— 免得「只是看一眼」就把条目标脏、还写进三列占位列。
* **表格块的 CSV 是一对**：导入 `EntryTable::importCsv`（`ui/csvImport.ts::planCsvImport`），
  导出 `toCsv` + 命令 `write_text_file`。导出必须带 BOM，否则 WPS 打开中文是乱码。
* **表格块与纸面**：表格块永远不进 `EntryForm`（不能被画成虚拟滚动控件），由
  `printSheet.ts::printBlockTable` 单独排成真表，`PrintTableBlock.vue` 渲染。
  其余块默认全部上纸；预览侧边栏（`PdfBlocksSidebar.vue`）勾「不上纸」的块键
  通过 `buildPrintSheet(..., hiddenKeys)` 同时过滤表单块和表格块（不改模板）。
* **方案 D（页面渲染 = PDF 纸面）**：`docs/data-block-d-specimens.html` 是样式准稿，
  落地样式只在 `ui/src/styles/data-sheet-d.css`；条目页 `.dw-paper.entry-paper.sheet` 与
  `PrintSheet` 的 `.sheet` 都带 `data-scheme="D"`。改任何块渲染只改这一套（块图标在
  `ui/src/ui/blockIcons.ts`），别在组件里另写配色。页面跟随 `--dw-*` 主题，PDF 纸面锁浅色；
  纸面隐藏 `button / .el-button / .el-select`，要读的内容（附件文件名、标签、脚本与宏名称、
  标准件只读行内条目）必须另有纯文本或专用类，不能随操作件一起消失。

### 2.1 块的键（数据落点）与显示名

界面上新加一个块，键 = **类型代号 + 两位序号**（`txt01` / `sel02` / `ref03`），
规则在 `ui/ui/blockKeys.ts`（`KEY_PREFIX` / `nextKey` / `isAutoKey`）；显示名先填类型名。
三条不能破：

* **键定了就不改**。它是存量数据的落点，改键 = 老条目里的值找不到家（不会被删，但会静默变空）。
  所以**编辑已有的块、切类型都不许换键**，只有「新块且键还是自动起的」才跟着类型换前缀。
* **序号不复用空号**：取同前缀的 `max + 1`，不是「第一个空号」。复用会让「指向已删块的引用」
  悄悄指到新块上 —— 那种错没人看得出来。
* **显示名不与键联动**。用户改显示名不动键；显示名只在自己还是「出厂名」（类型名 / 类型名+数字）
  时才跟着类型走。旧版那条「键跟着显示名跑」（`settleSubKeys`）只保留给**组里的子字段**——
  子键是另一个命名空间，不跨块引用，改它不迁数据。

加新块类型时 `KEY_PREFIX` 要补一行，`tests/blockKeys.test.ts` 会检查前缀表覆盖每一种类型、
且前缀互不重复（漏了会落到 `blk`，两种块抢一个号段）。

### 2.1.1 块的占宽（12 栏栅格）

`占宽` 是**12 栏逻辑栅格里跨几栏**（2–12，最窄 2）。四条不能破：

* **磁盘格式不许换成纯数字**。6 / 12 必须继续写 `"半栏"` / `"整栏"`
  （`BlockWidth::to_text`），只有非标准档才写 `"7栏"`。老版本读到 `"7栏"` 会退成
  半栏但**不会报错**；要是写成纯数字，老版本的 `String::deserialize` 直接失败，
  **整个模板打不开**。`template_tests.rs::old_widths_survive_a_rewrite_untouched`
  守着这条（老模板重存后内容一字不差）。
* **前端只走 `ui/ui/blockWidth.ts`**（`widthOf` / `widthText` / `setWidth`），
  别在组件里自己 `=== '整栏'` 或 `parseInt`。core 的 `BlockWidth` 与它各有一组
  对称用例，改一边就会对不上。
* **不升 `FORMAT_VERSION`**。宽度是纯增量、读时全兼容（老值照读），升版本会让
  "没用新功能的模板" 一旦保存就回滚不了，代价远大于收益。
* **最窄档两端必须一致**：core 的 `BlockWidth::MIN` 与前端 `blockWidth.MIN_COLS`。
  不一致的后果是"填 2 栏保存、读回来变 3 栏"，改一次跳一次，用户会当成丢数据。
  最窄是 2 栏（约 68px，放得下一个数字框）；1 栏约 27px，连三位数都显示不全，
  真需要更窄就说明该改模板结构，不是压格子。

栅格轨数只在 `EntryForm.vue` 的 `.fields`（和 `GroupField.vue` 的 `.group`）里定义，
块自己只写 `grid-column: span N`。

**拖分隔条只在一个地方**：模板的**排版预览**（`TemplatePreview.vue`）。
它打开 `EntryForm` 的 `resizable`，拿一个空条目画骨架 —— 不另写一套渲染，否则
「预览」和「条目」迟早不一样。拖完走 `resize` 事件回 `TemplateView.resizeBlocks`
改的是**草稿**，仍然要点「保存」才写盘。

两条别踩：
* 别在录入界面接上 `resizable`。条目只引用模板，不是它的持有者；在那里拖要么
  拖不动、要么得偷偷改模板，两个都不对。
* 拖拽的边界在 `pointerdown` 时量一次就固定（`startResize`）。别在 `pointermove`
  里重新量 —— 块宽一直在变，跟着重量分隔条会自己抖。
* 块列表里的「占宽」步进器必须带 `@click.stop`。它在 `el-table` 的行里，而
  `row-click` 会打开块编辑弹窗 —— 少一个 `.stop`，点一次 +/- 就弹一次窗。
  `templateSections.test.ts` 有源码断言守着（jsdom 测不出真机的行点击）。

### 2.2 块上的每个声明都要有消费者
`BlockDef` 的字段是**给用户看的承诺**。加字段时顺手问一句"谁读它"，
读不到就别加 —— 一个配了没反应的开关，比没有这个开关更伤信任。

已有的两条链，改块相关代码时别拆掉：

| 声明 | 消费方 | 规矩 |
|---|---|---|
| `对齐` / `字号` / `加粗` | `ui/ui/blockStyle.ts` → `EntryForm.vue` 的 `:style`（CSS 变量） | 换算只有这一份；像素值和 core 的 `FontScale::px` / `label_px` 对齐，两边一起改 |
| `必填` | `Page::missing_required_of` ← `save_entry` 命令 | 挡保存，错误里带**显示名**；新条目（页里还没有这个 id）和动作块 / 排版块**不查** —— 否则新建条目、或勾了必填的脚本块会把正常操作永久卡死 |

导出口径同理：动作块（复制 / 脚本 / 宏 / 判断）在条目里存的是**配置**，
不是正文；`export.rs` 的 `render_value` 必须把它们和对象值挡掉，
不许落到 `as_text`（那对对象是 `Value::to_string()`，会往 Word 里印 JSON）。
结构化数据只有两个例外，各走各的渲染：知识工程 `render_kb`（参数清单）、
BOM 清单 `render_bom`（四列表 + 合计）。加新的结构化块时照这个办 ——
先在 `render_value` 里给它一个专用分支，**别让它落到兜底**。
组 / 表格块的渲染在 `export_group.rs`（`render_group` / `render_block_table`）：
组是一行一个字段，表格块是管道表；交叉引用取 `文本` 快照（纸上没有链接可点，
写"见某条目"等于没写）。

块自己的**类型参数**放 `选项`，按位置读、顺序即语义（判断比哪两块、脚本用哪个、附件是
链接还是复制）。要加参数就往这个数组尾部加，别为一块开一个 `BlockDef` 字段 ——
新字段意味着模板文件要跟着升版本，而 `选项` 老模板缺省时天然能兜底。

**BOM 的名称不要做「真假」判断**：用户要的是 CATIA 树里那一行 —— 实例名去掉末尾 `.N`
（`支架.1` → `支架`），`Part1` 也可能真是名字，过滤只会误伤。读的时候**不读**
`Nomenclature`（它常被回填成编号 / 实例名，读了才需要一套判断去兜）。标准件的实例名
就是编号，这类行由界面拿零件号去**标准件库**换成目录名（`ui/bom.ts::displayName`，
判据是解析结果的 `found`）；解析不到就保留实例名，别被目录里的空值顶掉。

**BOM 的名称和零件号是两个属性，不许互相顶**：名称 = `Product.Name`（实例名，core 去
末尾 `.N`）；零件号 = `Product.PartNumber` → `ReferenceProduct.PartNumber` →
**文件名去扩展名**（`ReferenceProduct.Parent.Name`，`ABC-123.CATPart` → `ABC-123`；
取不到文档时才拿 `ReferenceProduct.Name` 试，且必须带 `.CATPart`/`.CATProduct` 后缀）。
**大装配里 `ReferenceProduct` 会因为「链接指向的文档没加载」直接报错**，这时补最后一级
`Product.GetMasterShapeRepresentationPathName()`（路径 → 文件名，CATIA 对这个场景的官方做法）。
**所有路都读不到就留空**，界面显示「—」。用户问过三次「为什么零件号读的是实例名」——
旧代码有两处让它发生：读取侧拿 `ReferenceProduct.Name` 当零件号，core 又在编号为空时
用实例名顶上。现在两处都拆开了：合并键（`merge_key`）可以退回实例名，**显示用的编号不行**。
`catia/imp/bom.rs` 要把**用文件名顶上的 / 编号和文件名都没有的 / COM 读取失败**分开计数，
各带 3 个实例名进 warnings；读不到时**每一路读到了什么**（`Walk::trace`）也要进 warnings
和日志——用户在 CATIA 属性框里看到编号、界面上却是「—」时，那是唯一能查的线索。

**BOM 的层级：树是主数据，汇总表是从树推出来的**。core 里 `RawNode`（读到的原始树）
→ `build`（合并树）→ `flatten`（汇总行）。用户明确要过「**不同装配体下面的零件数量要
分开算**」：合并键是「**同一父 + 零件号**」（`carre_core::bom::merge_key`），
同一颗螺栓装在两个子装配里就是两行，各算各的；以前全树按零件号一把合并成一行，
界面上看不出谁装的，也没法和图纸上的分总成对账。
数量必须给两个：`quantity` 本层（一个父件装几个）、`total` 累计（乘上祖先链）。
**别只留一个** —— 报料看累计，装配指导看本层，两者都对。

**BOM 展开子件：同一个子装配只递归一次**。旧做法是「逐实例遍历」（父件出现 N 次就
走 N 遍子树）—— 数量对，但深装配上 COM 调用翻 N 倍。现在读取侧用 `merge_key` 在**同一层**
去重，只展开第一个，其余只留 `assembly = true`，数量由 `build` 乘出来。
两边的键算法必须一致（所以 `merge_key` 是 pub 的）：不一致会出现「第一个实例没展开、
后面的被当成已展开跳过」，那个子装配整个空掉。
代价与闸门：`MAX_TOTAL`（5 万节点）与 `MAX_DEPTH`（12 层），撞到就停并告警 ——
半份清单比卡死好，但必须让用户知道是截断的。
装配行要打 `assembly` 标记（core `Node`/`Row` → 命令 `BomNode`/`BomRow` → 块值 `装配`），
否则「共 N 件」会把装配和它的零件数两遍。

**BOM 的两张表是两个组件**（`BomTreeTable` / `BomSummaryTable`）：树按 `visibleTree`
摊平后画，折叠状态按**位置路径**记（节点没有稳定 id）；收起的分支不渲染，不是 CSS 隐藏。

---

## 3. IPC 契约

1. 命令名 `<域>_<动作>`，全小写下划线；参数用 **camelCase**（Tauri 序列化约定）。
2. 新命令必须做三件事：写 `#[tauri::command]`、登记到 `crates/carre-tauri/src/commands/mod.rs`
   的 `handler()`、在 `ui/src/api/<域>.ts` 加一个函数。**`.vue` 里不许直接 `invoke`。**
3. 返回统一 `CmdResult<T>`；错误统一走 `crates/carre-tauri/src/error.rs` 的 `context` / `invalid`，
   **不要在命令里 `unwrap()`**——release 是 `panic = "abort"`，一次 unwrap 就是整进程退出。
4. 重活必须 `async fn` + `tauri::async_runtime::spawn_blocking`。判定标准（满足任意一条即可）：
   - 碰 COM / 外部进程 / 网络
   - 读解码图片、渲染 PDF、写 xlsx
   - 可能超过 16 ms 的磁盘遍历（全目录扫描、备份、全量重写）

   **护栏在 `crates/carre-tauri/tests/command_async_guard.rs`**：点名的重命令必须
   `pub async fn`；命令体里出现 `PdfDoc::open(` / `backup::make(` / `backup::restore(` /
   `xlsx::write(` 等重活符号也必须是 async。这条测试抓到过一次漏网（`pdf_open`
   同步解析整份 PDF）。加新的重活符号时，往那个文件的 `HEAVY_CALLS` 里补一行。
5. 需要 `AppState` 的异步命令：参数收 `app: AppHandle<R>`（靠 `Manager::state`
   在线程里取），不要收 `State<'_, AppState>` —— 后者借的是生命周期，进不了
   `'static` 的 `spawn_blocking` 闭包。注意 handler 是泛型 `R`，签名要写
   `pub async fn xxx<R: Runtime>(app: AppHandle<R>, …)`。
6. 前端要拿"后端才有的事实"时，**加一个命令去问**，不要在前端猜或在内存里维护副本
   （例：某块"能不能当标题"由 `block.类型` 决定，就别在 PageView 里再抄一份规则——
   抄了一份就意味着下次加块类型会漏）。

---

## 4. 数据安全

### 4.1 块值是整份替换的（最贵的坑）

`EntryForm` 回写块值 = 用新对象**整体覆盖**。所以任何"只改一部分"的入口（勾选、删行、改一格、
写校核结论）都必须**先展开旧值再覆盖**：

```ts
// 对
const next = { ...data.value, 零件: list }        // 展开旧值，只换 零件
// 错：下一个字段会静默丢失
const next = { 读取时间: data.value.读取时间, 零件: list }
```

> 历史事故：勾一次「已校对」把 `校核` 整段丢掉了（绿勾当场消失）。根因就是上面第二行的写法。
> 新增写块入口时，**先问一句"这个块里还有哪些字段不该被我覆盖"**。

### 4.2 写盘

- 数据目录的写入只能通过 `carre-core` 的 `save_*` / `storage` 接口；
  command 层不许自己 `fs::write` 到 `carre/data/`。
- 写文件一律走 `catalog::write_atomic`（同目录临时文件 + rename）：中途崩了不会留下半个 JSON。
  临时文件名带 pid + 自增序号，**不许再写固定名**（`xxx.json.tmp` 会让两个并发写互相踩）。
- **改一整份页面 / 模板必须走 `page::update` / `template::update`**，不许自己
  `load_*` 了再 `save_*`：Tauri 的非 async command 跑在线程池里，不同命令会真并发，
  而这两个文件是整份重写的 —— 后写的那个把先写的整份覆盖，全程无报错。
  实测 8 线程各加 25 条，不锁时最后只剩 27 条。
  - `update` 的闭包里**别**再调 `save_*`（锁不可重入，会死锁）；
  - 闭包返回 `Err` 就不写盘，校验该拦在写盘之前；
  - 闭包没改内容时 `update` 自己跳过写盘（免得「点开看一眼」把修改时间顶新、
    让这条页面跳到列表最前面）。
- 只有「新建」可以直接 `save_*`（文件本来不存在，没有读改写竞态）。
- 回收站、媒体目录这些**非页面/模板**的写入不在写锁范围内，各自保证原子即可。
- 破坏性操作（清空、批量覆盖、还原备份）前先 `carre_core::backup`。

> 护栏：`crates/carre-tauri/tests/write_lock_guard.rs`。
> 命令层出现「load + save」又没有 `update` 直接红；`update` 里少了 `write_guard()` 也红。
> 并发正确性由 `crates/carre-core/tests/concurrent_write.rs` 守（多线程加条目，一条不许少）。

### 4.2.1 SQLite 存储边界（`carre/data/db/autokit.db`）

- **数据目录三类分放（不要再往 `data/` 顶层摊文件）**：
  - `data/db/`：`autokit.db` 及 `-wal/-shm`。
  - `data/json/`：文件型内容与小 JSON —— `pages/`、`templates/`、`checks/`、
    `harness/`、三类代号册目录、`pyscript/`、`vbscript/`、`catia-macros/`、
    `ui_extra.json`、`kb_python.json`、`trash_orphans.json`、`catalog_edits.json`、
    `history_trash.json`。
  - `data/library/`：基本不改的大数据 —— `standard_parts.json`、`page_groups.json`、
    `connector_library.json`、`symbol_library.json`、`specs/`（规格分片与图片）、`part_specs.json`。
  - `data/.trash/` 仍在顶层。启动时 `paths::migrate_storage_layout()` 把旧摊平布局幂等迁入
    三类目录；冲突旧文件进 `data/.trash/storage-legacy-<时间>/`，未知条目进
    `data/json/_legacy/`，不直接删除。代码里一律用 `paths::db_file()` / `json_file(name)` /
    `library_dir()` / `pages_dir()` 等访问器，不要手拼 `carre/data/xxx`。

- **进数据库**：线束项目（项目 / 器件 / 逻辑导线 / 电源分配 / 线束 / 孔位 / 导线 / 版面）、
  标准件库 + 分组覆盖 + 目录编辑历史、接插件库、三类代号册（端子 / 线束 / 接插件，
  `code_book` + `code_book_entry`）、`ui_extra` 的业务状态（`ui_kv`：当前项目、
  条目/模板分组与排序、标题块、图纸布局/锁定/版面模板、线束领域颜色）。
  运行期以 SQLite 为唯一权威来源；`ui_extra` 中哪些键进库统一由
  `db::ui_extra_key_is_db()` 判定，本机界面偏好（侧栏折叠、字号、脚本/宏目录等）仍留 JSON。
- **仍走文件 / JSON**：配置 / 授权 / 历史 / 录入标记、模板、符号库、数据页、
  校核表（`checks/` 保持文件存储）、规格分片与图片、回收站快照、日志、旧 JSON 备份。
- 首次启动 `db::init()` 在 `harness::migrate_legacy()` 之后、`AppState::new()` 之前执行，
  把旧 JSON 一次性导入并写 `meta.legacy_imported=1`；后续补迁项（`codebooks_imported`、
  `catalog_edits_imported`、`ui_extra_split_imported`）由 `db::import::import_extended()`
  按标记各跑一次，兼容「旧库已迁移、升级后才有新表」；旧 JSON 文件保留作备份，不再回写。
- SQLite 用 `rusqlite` 的 bundled 特性（Windows / Android 同一份 schema）；schema 版本放
  `PRAGMA user_version`（当前 v3：v1 旧库在打开时补建代号册与 `ui_kv` 表；v2 旧库把旧接插件库表 `electric_part` 改名为 `connector_part` 并迁移元信息键），高于当前版本必须拒绝打开/写入。
- 所有写事务用 `BEGIN IMMEDIATE`（`transaction_with_behavior(Immediate)`）+ `busy_timeout`，
  避免两个 DEFERRED 事务同时读后升级写锁直接报 `database is locked`。
- 备份前先 `db::checkpoint_at()` 把 WAL 并回主库；恢复时把旧库 `-wal/-shm/-journal`
  挪进 `.trash`，恢复旧布局备份（顶层 `autokit.db` 或没有数据库）时按新三类目录映射并
  把当前库也挪进 `.trash`，让还原后的旧 JSON 在下次 `ensure_ready()` 重新导入。
- 不允许对网盘/共享目录里正在被另一台设备打开的 `.db` 双端并发修改；删除用户数据仍遵守
  §0 第 3 条（只能进回收站）。

### 4.3 格式版本（读不许读新的、写不许覆盖新的）

`格式版本` 字段由 `crates/carre-core/src/schema.rs` 统一管，`load_*_from` 与
`save_*_to` 两头都查：

- **读**：文件版本 > 本机版本 → 直接报错，不返回内存对象。原因很硬：serde 会把
  不认识的字段**默默丢掉**，旧程序"打开→保存"一次就等于删了新版的字段。
- **写**：磁盘上那份版本更高 → 拒绝覆盖。内存里这份不一定来自这个文件
  （备份恢复、另一个入口构造），不查就会替用户删掉他新版里填的东西。
- 升级结构时改 `schema::TEMPLATE_VERSION` / `PAGE_VERSION` 并加一，同时在
  `schema::needs_migration` 那一档里写迁移 —— **别**把 if 堆进 `load_*_from`。
- 只新增一种块类型**不用**加版本：旧程序把它当"认不出的类型"原样保留。

### 4.4 编码

- 用户可见的文本文件（TXT/CSV 导出）按现有约定：CSV 带 BOM，TXT 不加。
- 读外部文本（宏结果文件、老配置）**必须**走 `decode_text`（UTF-8 → GBK 回退）。
  直接 `read_to_string` 遇到 GBK 会整份失败，表现为"写了却什么都没读到"。

### 4.5 前端草稿：换之前先落盘

`PageView` 的编辑态是「改本地草稿 → 点保存」的模型，草稿只有一份（`draft`）。
**任何会替换 `draft` 或换掉整页数据的动作，必须先把草稿存掉**，否则用户看到的就是
"改了半天，点一下别的条目全没了"：切条目（`selectEntry`）、切页/刷新（`load`）、关窗口。

- 统一走 `flushDraft()`：它按 `payload` 里的**旧页名**落盘（切页那一刻 `props.pageName`
  已经指向新页，用它存会把旧页草稿写进新页），并复用进行中的那一次保存（整页重写的写不能并发）。
- 存失败时**不继续**后续动作：不切条目、不切页、不关窗。脏标记还在，用户能看见报错重试。
- 新增"换草稿"入口时，别忘了 `await` 这一步——`selectEntry` 是 async 的，
  `void selectEntry(...)` 只允许出现在纯事件回调里。
- **跨视图**（切工具页）由 `ui/leaveGuard.ts` 统一兜：视图在 `onMounted` 里
  `setLeaveGuard(fn)`、`onBeforeUnmount` 里 `clearLeaveGuard(fn)`（要传 `fn`，
  否则新旧视图挂载顺序一变就会清掉别人的守卫）。导航只有一个入口 `app.setTool`，
  它 `await askLeave()` 之后才真的切。**不要在视图里自己写路由拦截**，
  也不要新开第二个导航入口——那会让守卫失效。

---

## 5. 测试与交付门

### 5.1 提交前必跑（缺一不可）

```powershell
./scripts/check.ps1
```

它等价于下面六条，任何一条红都不许交付：

```powershell
cargo test -p carre-core                 # 领域层
cargo test -p carre-tauri --lib          # 命令层
cargo test -p carre-tauri --tests        # 端到端（临时 CARRE_HOME，不碰真实数据）
cd ui; node ./node_modules/vitest/vitest.mjs run   # 前端单测（纯逻辑，不连后端）
cd ui; node ./node_modules/vue-tsc/bin/vue-tsc.js --noEmit
cd ui; node ./node_modules/vite/bin/vite.js build
```

> 没有 pnpm 在 PATH 里时，用 `node ./node_modules/...` 的调用方式，不要改成 `pnpm`。

`./scripts/check.ps1 -Fast` 会**跳过端到端**那一步（pdf 渲染要十几秒）。适用边界：

- 只改 `ui/` → `-Fast` 可以；
- 动了 `crates/` 任何一行 → 必须跑完整版。端到端用的是临时 `CARRE_HOME`，
  它才验得到「命令层 → core → 磁盘」这条链路，`-Fast` 跳过的正是这一段。

### 5.2 测试数据的规矩

- 测试用 **fixture**：`testdata/carre/…`（入库），运行时**复制到临时目录**再指过去。
  **绝对不许**把测试写进仓库里的 `testdata/`，也不许依赖 `D:\CarRe` 的真实数据。
- 进程内只有一份数据根：`paths::init_with()` 只生效一次。多个用例要用同一个临时目录，
  用 `crate::test_support::home()`（内部 `OnceLock`），不要各设各的 `CARRE_HOME`。

### 5.3 什么改动必须带测试

| 改动 | 必须新增 |
|---|---|
| 修 bug | 一条**能在这个 bug 上失败**的回归测试（先让它红，再修绿） |
| 新增纯规则（解析、校验、筛选、导出列） | 单测，输入输出各覆盖边界与错误分支 |
| 改搜索语法 / 筛选语义 | 同步 `testdata/query_cases.json` 用例，前后端都要跑 |
| 改 CATIA 宏协议 | `catia.rs` 里的解析单测 + 一个宏文件样例 |
| 只改 UI 样式 / 文案 | 常规纯样式不用新增单测；涉及下拉 / 浮层 / 滚动必须过对应源码守卫，并人工过查看态 + 编辑态与安卓清单 |

**"编译过了"不等于验证过。** 交付说明里必须写清"跑了哪几条命令、结果如何"。

---

### 5.4 前端单测（vitest）

- 位置 `ui/tests/*.test.ts`，配置在 `ui/vitest.config.ts`（jsdom，跑 `pnpm test` 或上面那条 `node … vitest.mjs run`）。
- **测两类东西**：① `ui/src/ui/*.ts` 的纯函数、`ui/src/composables/*.ts` 的 composable、
  「两张表必须一致」这类注册表；② 拆分后组件的**接线**（props 名、事件名、v-model、插槽）。
  **业务规则只在纯函数里测一份**，不要在组件冒烟里再测一遍。
  想让组件里的逻辑被测到，先把它提成 composable —— 这也是 §1.2 的拆分方向。
- **不连后端**：`invoke` 一律用 `vi.mock('../src/api/xxx')` 挡掉，不依赖 `CARRE_HOME`、不读真实数据。
- **跨语言要一致的东西，读同一份真源**，不要各写一份期望值：
  - 块类型名：`tests/blockKinds.test.ts` 直接读 `crates/carre-core/src/block.rs` 的 `BLOCK_KINDS`；
  - 搜索语法：`testdata/query_cases.json`，前端与 `crates/carre-tauri/src/query.rs` 都在跑。
- 修 bug 同样适用 §5.3：先写一条会红的用例，再修绿（本轮 `entryGroups` 的"未知组名"、
  `blobUrl` 的"没回收"都是这么钉住的）。
- **组件冒烟**（`tests/templateSections.test.ts`）只验"接线"：props 名、事件名、v-model。
  挂之前要备三样：`global.plugins: [ElementPlus, createPinia()]`（element-plus 的组件
  和 `useAppStore` 都要）、一个假的 `ResizeObserver`（`el-table` 量列宽用，jsdom 没有）、
  以及 `await vi.waitFor(...)`（表格的行不会在挂载当拍就出现）。
  不要在冒烟里测业务规则 —— 那是纯函数的事。

### 5.5 测试有效性：绿了不等于测到了

「跑过了，绿了」只说明断言没失败，不说明它**能**失败。这几轮里出现过两次假绿，
都是用例自己把唯一会失败的那条路绕过去了（pdf 的迟到渲染第一版：前一个守卫已经
把画面拦下了，删掉后一个守卫照样绿）。

规矩：

1. **先让它红**。新用例写完后，把被测的那行逻辑改坏（或删掉关键判定），确认用例
   变红，再改回来。改不红就说明用例没钉住东西。
2. **竞态按真实时序构造**。不要用「先 await A 再 await B」假装并发 —— 用
   `let resolve; new Promise(r => resolve = r)` 把两次请求卡住，按真实到达顺序
   手动放行（`tests/pdfDocument.test.ts`、`tests/pdfAttach.test.ts` 是这么写的）。
3. **断言要钉「为什么不成立」，不钉实现细节**。例外是与外部协议的约定
   （画布的 `setLineDash([5, 3])`、CSV 的表头顺序），那种要钉死并写清原因。
4. **红了的第一个动作是判断「测试错还是代码错」，不是改断言**。`panLimit` 那次
   是我的断言想当然（它留了 40% 余量），代码是对的。
5. **不许为了让测试变绿而删用例、改期望值、加 `skip`**。确要删除，在提交信息里
   写清为什么，并说明覆盖被挪到了哪里。

### 5.6 用脚本批量改文件（拆分时几乎必用）

拆大文件时靠手改会漏，所以常用 python 按文本锚点替换。这条路上的坑都踩过了：

1. **换行符是混的，别再假定统一**。同一个目录下 CRLF 和 LF 都有（`ui/src` 里
   `pages.ts` 是 CRLF、`catalog.ts` 是 LF；`specs.rs` 是 CRLF、`page.rs` 是 LF），
   历史上还出现过三种混在一个文件里的。所以铁律是**读出来什么就写回去什么**：

   ```python
   raw = io.open(p, encoding='utf-8', newline='').read()   # newline='' → 原样保留
   nl = '\r\n' if '\r\n' in raw else '\n'
   s = raw.replace('\r\n', '\n')                         # 统一成 \n 再改
   ...                                                     # 各种 replace / assert
   io.open(p, 'w', encoding='utf-8', newline='').write(s.replace('\n', nl))
   ```

   不这么做会踩两种坑，都不报错：用 `\n` 拼的匹配串在 CRLF 文件里 `in` 判断为假，
   整段替换静默跳过（脚本还打印 done）；反过来把 LF 文件写成 CRLF，`git diff`
   会把整个文件标红，看起来像改了 800 行。
2. **每个替换都要 `assert old in s`**。没有断言的话，锚点写错就等于什么都没做，
   而脚本还会打印「done」。
3. **切模板 / 切 script 时多留一个 `</div>` 或 `</script>` 不会报错**，`vue-tsc --noEmit`
   也**查不出来**（它对模板结构比 vite 宽松），只有 `vite build` 报 `Invalid end tag`。
   所以 §5.1 里的构建那一步不能省 —— tsc 绿 ≠ 能编译。
4. 改完用 `git diff --stat` 核对行数变化是否符合预期（拆 200 行进去、出来只少了 30
   行，基本可以肯定是锚点没匹配上）。

### 5.7 安卓 UI 回归门（下拉 / 浮层 / 滚动）

这三类问题在 jsdom 单测里会“假绿”，必须同时有源码守卫和真机检查：

1. **下拉**：Android 端禁止原生 `<select>` / `<datalist>`（系统弹层是黑底白字，CSS 改不了）。
   统一用 `components/common/AppSelect.vue` 或 `el-select`；`tests/appSelect.test.ts` 会扫描所有
   `.vue` 模板，出现原生控件直接红。
2. **浮层**：自定义遮罩的 `z-index` 一旦 ≥ Element Plus 的 `zIndex`（`main.ts` 当前 3000），
   里面的下拉 / 日期 / 气泡必须显式 `popper-class` 并在样式里把层级抬到遮罩之上，
   下拉再加 `:teleported="true"` + `strategy: 'fixed'`。`tests/androidUiGuard.test.ts` 会扫出来。
   - 例：显式逻辑导线弹窗 `.lw-mask` 是 4000，`.lw-select-popper` 必须 5000。
3. **滚动**：列表页容器高度链必须是 `flex: 1; min-height: 0; overflow-y: auto`，
   外层抽屉 / 页签根节点也要 `display: flex; flex-direction: column; min-height: 0; overflow: hidden`；
   抽屉里的子组件不能依赖父页面的 scoped `.pane` 才变成列布局。
   `tests/androidUiGuard.test.ts` 会检查线束导航、页签和各列表滚动容器。
4. **画布抽屉与叠层**：画布页（如 PDF 读图）的遮罩层级必须高于画布内部小地图 / 缩放条 / 提示条，抽屉本身再高于遮罩，顶栏留在最上层；安卓与窄屏默认收起侧栏并改成带遮罩的单侧抽屉，画布上的小地图要支持按住拖动。安卓触控按钮不低于 `--control-h-lg`（34px），关闭类图标按钮 36px；表格 / 列表仍按第 3 条高度链检查。
5. **真机清单**：动了 Android 下拉 / 浮层 / 滚动或打 APK / Release 前，必须按
   `docs/android-ui-checklist.md` 在竖屏、横屏、小高度窗口各过一遍；自动守卫全绿也不能省这一步。
   记录设备型号、Android / WebView 版本、APK commit 和失败截图。

### 5.8 安卓双端检查门（凡涉及安卓必须走）

只要改动满足以下任意一条，就视为「涉及安卓双端」，**Windows 与 Android 两端都要检查**，
不能只跑桌面构建或只跑前端单测就交付：

- `crates/carre-tauri/src/mobile.rs` 或带 `#[cfg(target_os = "android")]` 的分支；
- `crates/carre-tauri/gen/android/` 下的 Kotlin / Manifest / Gradle / 资源；
- 前端 `html.is-android`、安卓悬浮顶栏 / 二级胶囊 / 抽屉 / 触控布局相关样式或组件；
- 系统文件选择器、SAF、`content://`、存储权限、外部路径读写；
- 双端共用的文件 / PDF / 导入导出 / 历史记录 / 缓存路径逻辑。

必做检查（缺一不可）：

1. **Windows 回归**：同一功能入口在 Windows 端仍能正常工作，原有布局和交互不回归。
2. **Android 编译**：
   - Kotlin 至少过 `:app:compileUniversalDebugKotlin`（命令见 `docs/android-ui-checklist.md` §0）；
   - 动了 `cfg(target_os = "android")` 的 Rust 代码时，还要通过 Android debug 构建
     （`./scripts/android.ps1` 或等价 `cargo check --target` 检查）；
   - 桌面端 `cargo check -p carre-tauri`、`cargo test -p carre-tauri --lib` 照常通过。
3. **前端门**：`vue-tsc --noEmit`、`vite build`、相关单测，以及
   `tests/appSelect.test.ts`、`tests/androidUiGuard.test.ts` 全绿。
4. **文件与路径**：Android 选择器返回的 `content://`（或其它 SAF URI）不得直接交给
   `std::fs` / PDF 渲染库；必须先经 `ContentResolver` 转存到应用私有目录并返回真实路径，
   同时检查重复打开、历史记录、页码偏移、权限拒绝时的错误提示。
5. **悬浮条与遮挡**：安卓图纸页一级顶栏（`top: 8px` / 高 46）和二级胶囊（`top: 64px`）
   不得遮住页面自己的顶部 / 右上角按钮；非全屏内容要让位，全屏模式同样可点；
   竖屏、横屏、分屏 / 小高度窗口各过一遍。
6. **交付记录**：写清 Windows / Android 各自验证了什么、跑了哪些命令及结果；
   真机信息按 `docs/android-ui-checklist.md` 记录。**没做真机检查时必须明确写「未做真机验证」，
   不能写成「安卓已通过」。**

---

## 6. 双仓库同步（本项目特有，最容易出"功能没出现"）

本机有两份代码：

- `D:\CarRe` —— 用户实际运行的主仓库
- 本工作区（worktree）—— 开发在这里做

规则：

1. 开始前先 `git log --oneline -3` 看主仓库有没有别人的新提交；有就先 `rebase`，不要硬 ff。
2. 完成后：`git merge --ff-only workbuddy/...` 到 `D:\CarRe`，然后**两边都要** `vite build` + `cargo build`。
   只编译一边 = 用户跑的是旧 exe，表现为"你那些功能我这儿没有"。
3. `ui/dist` 是构建产物，改了前端就必须重新 build，否则 exe 内嵌的还是旧 chunk。
4. 工作区里 `scripts/catia/*.catvbs` 曾两次"自行消失"。宏目录现在不在仓库里（见 §7），
   若发现宏文件缺失，先 `git status` 确认是被人删了还是被忽略。

---

## 7. CATIA 宏

- **宏不进仓库、不 `include_str!`**。程序只从「设置 → CATIA 宏」配置的目录加载，
  默认 `D:\CarRe\python-3.10.2\vbscript`。
- 用户宏目录里的约定（详细版在那一侧的 `README.md`）：结果写 `%TEMP%\carre_catia_result.txt`，
  一行一个 `键=值`，协议键 `ok/err/ms/count/by/sel/cmd`，其余键按同名块回写。
- 宏文件约束：**ANSI（GBK）/ 纯 ASCII 内容、CRLF、无 BOM**，后缀只认 `.catvbs` / `.CATScript`。
  中文只能出现在注释里；写进结果文件的值必须纯 ASCII。
- 参数个数必须和 `CATMain` 形参严格一致。多传一个 → CATIA 弹模态框 → 调用方永远等不回来。
  零参宏写 `' @args 0` 显式声明。
- 新增宏能力 = 写一个带 `@param` / `@out` 的宏文件，**不要为此改 Rust**。只有协议本身变了才改 `catia.rs`。

---

## 8. 文档与提交

- 改用户可见行为 → 同步 `README.md` 与对应界面文案（`SettingsView.vue` 的说明、块的提示语）。
  同一个概念在三处叫三个名字，是这一轮返工的主要原因之一。
- commit message：`<域>: <做了什么>`（例：`CATIA 宏：支持 @param 声明`），
  **正文写清"为什么"和"影响面"**，不要只写"修复"。
- 不许 `--amend` 已推送的提交；不许 `--no-verify`。

**这份规则自己也要维护**（它已经 560 行，比任何源文件都长）：

- **只加不减会失效**。加规则前先看有没有能合并、能删的旧条目。拆完结构要同步 §1.2 的
  表；描述和代码对不上时**以代码为准改规则**，不要留两个版本（曾经有两节都在讲 PDF 取图窗口，
  说的还是两套结构，照着读的人会拆错）。
- 一条规则要么能被 `check.ps1` / 单测拦住，要么能在 diff 里一眼看出来。只能靠自觉的
  规则不要写 —— 写了也只是让文件变长。
- 规则写"为什么"是为了让人能判断**例外**，不是为了说服。做过对照实验再写（§5.5 那两条
  假绿、回收站那次误判，都是先做了实验才敢下结论）。

---

## 9. 提交前自查（逐条回答，答不出就别提交）

1. 这段逻辑放在这一层对吗？换一个入口还能复用吗？
2. 新增的块类型，§2 的 6 处都改了吗？查看态和编辑态都试过吗？
3. 重活是不是 async + spawn_blocking？有没有新的 `unwrap()`？
4. 写块值的入口，会不会覆盖掉不该动的字段？
5. 新命令登记了 `mod.rs` 和 `api/*.ts` 吗？`.vue` 里有没有直接 `invoke`？
6. `./scripts/check.ps1` 全绿了吗？红的是不是"和我无关的旧失败"？（现在应该 0 失败）
7. 这个 bug 有回归测试吗？先红后绿过吗？
8. 两边仓库都 build 了吗？`ui/dist` 是最新的吗？
9. README / 界面文案跟着改了吗？
10. 交付说明里写清改了什么、怎么验证、还剩什么风险了吗？
11. 这次改动让某个文件变得更长了吗？它超 §1.2 的上限了吗？超了就说明理由，或者先拆。
12. 新加的测试，我把被测逻辑改坏时真的会红吗？（§5.5）
13. 这份规则里有没有被这次改动推翻的条目？该删的删了吗？
14. 动了 Android 下拉 / 浮层 / 滚动或打 APK / Release，过 `docs/android-ui-checklist.md` 了吗？
    凡涉及安卓双端的改动，Windows 回归、Android 编译、悬浮条避让、SAF / `content://` 路径都检查了吗？
    交付说明里是否如实写了「已测 / 未真机验证」？

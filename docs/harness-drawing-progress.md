# 线束 / 原理图绘制路线进度

> 更新时间：2026-12-19。分支 `ui/connector-library-redesign`；工作区未提交（按用户要求最后统一提交）。
> 规则：只改 `ui/` 跑 `./scripts/check.ps1 -Fast`；动了 `crates/` 跑完整 `./scripts/check.ps1`。

## 一、本轮路线完成情况

| 编号 | 内容 | 状态 | 落地要点 |
|---|---|---|---|
| 2.3 | 分区跨页 | ✅ | `schematicPaging.ts` / `SchematicBoardPages.vue` / `schematicPaging.test.ts` |
| 2.6 | 视图边界 | ✅ | `schematicBoardCopy.ts` 的 `VIEW_SCOPE_NOTES` 进 `SchematicView.vue` |
| 2.7 | 多页 / 分页出图 | ✅ | `schematicPageExport.ts` / `useSchematicBoardExport.ts` / 工作台分页 SVG·PNG |
| 3.1 | 线束段表 | ✅ | core `harness/extras.rs` `segment_table` + CSV；命令 `harness_segment_table_csv`；走向页「工艺与附件」可预览并导出 |
| 3.2 | 固定点 / 卡扣 | ✅ | `FixedPoint` + 校验 + `harness_save_extras`；走向检查器按选中分支段可视化编辑 |
| 3.3 | 包覆 / 保护件 | ✅ | `Protection` + 校验；走向页按选中分支段编辑起止 / 材料 / 规格 / 搭接率 |
| 3.5 | 附件物料入 BOM | ✅ | `Attachment` 并入 `bom_of_with_extras`；缺件号 / 名称进 gaps |
| 4.1 | 拓扑 / 展开双模式 | ✅ | `BoardCanvas.vue` 工具栏「展开图 / 拓扑图」切换；`ExpandedBoard.vue` 与拓扑画板并列 |
| 4.2 | 长度比例 | ✅ | `expandedBoard.ts::layoutExpanded`：按统一比例缩放段长；未填长度按中位数占位并标记「不按比例」；等长示意单列模式 |
| 4.4 | 工艺约束上图 | ✅ | `expandedBoard.ts::validateNotes`：长度缺失 / 来源非实测 / 固定点间距 > 600 mm / 包覆越界 / 搭接率；导出与右侧栏逐条列出 |
| 4.5 | 固定点 / 包覆图示 | ✅ | 展开图包覆色带（按起止里程切子路径）、固定点方块 + 件号、节点与段长标注、图例；`drawingConsistency.ts` 同步做 DFM 校验 |
| 5.1 | 跨图一致性 | ✅ | `drawingConsistency.ts::checkHarnessConsistency`：原理图端点在孔位表 / 并接点是否成立、线束图节点悬空、导线引用已删段、固定点 / 包覆挂接段存在性 |
| 5.2 | DFM / 电气校验 | ✅ | 同上：同孔位多线占用（电气错误）、固定点间距 / 越界 / 缺件号、包覆起止 / 搭接率、附件缺信息；展开图右侧栏按来源图种显示 |
| 6.1 | 正式导出 | ✅ | `expandedExport.ts::buildExpandedSvg`：独立 SVG 带图框、标题栏（图号 / 版本 / 日期 / 页码 / 单位）、比例声明、图例与工艺提示；展开图栏「导出展开图 SVG」 |
| 6.2 | 报表 | ✅ | 段表 CSV（后端，带 BOM）+ `buildExpandedReportHtml`（段表 / 分支表 / 手册附件 / 工艺提示），展开图栏「导出图纸报表」 |
| 2.2 | 器件功能表达与功能回路 | ✅ | 器件页 `DeviceFunctionalPanel`（继电器联动 / 开关档位导通 / 器件端口，空导通对即断开档）；孔位表「器件功能端口」绑定；电源页「配电盒 / 保险丝盒」+ 保险丝盒体 / 槽位；符号库 `template` 参数化画法模板 + 新增二极管 / 发光二极管 / 配电盒符号；原理图画板按 `functional.kind` 优先选符号、孔行显示绑定、保险丝显示盒体与槽位，并在检查器里校验端口悬空 / 重复 / 未绑定；命令层 `save_device` / `save_pins` / `save_power_with_boxes` 挡非法定义 |

### 暂不做（用户指定）

4.9、3.4、3.6、4.3、5.3、6.4。（2.2 已由用户改为要做并完成）

### 明确假设（原路线中 4.x–6.x 无逐字说明，按 `docs/harness-drawing-standard.md` 对应）

- 4.4「工艺约束」本轮落地为：固定点最大间距 600 mm 提醒、包覆起止越界 / 起止倒置 / 搭接率 0–100%、长度缺失或非实测来源提示、附件信息完整性；
- 5.1 跨图一致性以「原理图导线端点 ↔ 孔位表 / 并接点 ↔ 走向树 ↔ 展开图 extras」为闭环；
- 6.1 正式导出本轮覆盖**展开图 SVG + 图纸报表 HTML**；原理图 / 拓扑图既有 SVG / PNG 导出沿用 `schematicExport.ts` / `boardExport.ts`。

## 二、检查记录（命令与结果）

| 完成项 | 运行命令 | 结果 |
|---|---|---|
| 2.3 | `./scripts/check.ps1 -Fast` | 全绿（core 499、command 224、前端 146 文件 1611 项、vue-tsc、vite build） |
| 2.6 | `./scripts/check.ps1 -Fast` | 全绿（EXIT=0） |
| 2.7 | `./scripts/check.ps1 -Fast` | 全绿（EXIT=0） |
| 3.1–3.5（含 3.2/3.3） | `cargo test -p carre-tauri --lib`；`vue-tsc --noEmit`；完整 `./scripts/check.ps1` | command 224 passed；完整检查六段全绿：core 28.6s、command 4.8s、e2e 39.5s、前端单测 166.6s、类型检查 34.7s、构建 14.5s，EXIT=0 |
| 4.1/4.2/4.4/4.5、5.1/5.2、6.1/6.2 | `vitest run tests/expandedBoard.test.ts tests/drawingConsistency.test.ts`；`vue-tsc --noEmit`；`./scripts/check.ps1 -Fast` | 新增 14 项测试全过；`-Fast` 全绿（core、command、前端单测、vue-tsc、vite build），EXIT=0 |
| 2.2 | `cargo test -p carre-core`；`cargo test -p carre-tauri --lib`；`cargo test -p carre-tauri --tests`；`vitest run`；`vue-tsc --noEmit`；`vite build`；`./scripts/build.ps1 -DebugBuild` | core 510 passed；command 227 passed；e2e 全绿；前端 151 文件 1636 项全过（新增 `deviceFunctional.test.ts` 6 项、`symbolLibrary.test.ts` 断言更新到 20/21 个内置 + 1 个自定义）；类型检查 EXIT=0；构建成功（`dist` index 1,186.49 kB gzip 389.96 kB）；debug 构建见下方记录 |

### 2.2 边界说明

- 本轮 2.2 只做「对外功能接口」：继电器是线圈端子 → 触点端子联动，开关是按档位声明哪些端口导通，配电盒是盒体 + 上游 + 槽位；**不画器件内部电路**。
- 补充（同日下午）：功能回路已画到原理图节点卡片里——`SchematicBoardNode.vue` 在孔位行下方新增「功能回路」块：继电器画线圈 + 公共端 / 常开 / 常闭触点并标端口号与线圈绑定孔位，开关按档位画触点并列出导通对，配电盒列出对外端口；节点高度由 `functionalBlockHeight` 自动扩展（布局 / 走线按 `node.height` 计算，不受影响）。SVG / PNG / 分页导出是序列化画布 DOM，因此功能回路块与孔位绑定文本会一并带出。
- 仍未做：图例面板与报告 HTML 里还没有把功能回路符号单列成图例项；器件内部的线圈 / 触点级完整电路仍按约定不画（仅对外接口级）。
- debug 构建记录（2026-12-19）：`./scripts/build.ps1 -DebugBuild` EXIT=0，产物 `D:\CarRe\target\debug\carre-tauri.exe`（60.5 MB）与 `D:\CarRe\target\debug\bundle\nsis\CarRe_1.30.27_x64-setup.exe`（11.23 MB）。

> 规模盘点：`BoardCanvas.vue`、`TreeEditor.vue` 等存量超限文件本轮继续承接了少量接线（为保持双模式切换与检测器接线在同一交互面），后续重构优先把展开图与工艺面板从画板主文件继续外移。新增 `expandedBoard.ts`（450 行）与 `drawingConsistency.ts`（403 行）略超 400 行软上限：前者把布局算法与工艺校验放在同一纯函数文件内便于对照，后者为一次性一致性规则表，后续有增量规则时再按「布局 / 校验」拆分。

### 功能分页原理图（2026-12-19 补充，网表驱动）

- **背景**：整束画板在接插件多时自动走线会形成密集线束，读图困难；改为按“网表 → 功能分页 → 短线 + 网络标号 + 跨页引用”生成。
- **新增**：
  - `ui/src/ui/electricalModel.ts`：由线束 / 导线 / 配电 / 器件四份数据并查集合并端点（孔、并接点、保险丝、搭铁、器件端口），生成统一电气连通模型并分类 `power` / `ground` / `signal`；画板、功能分页与网络表共用这一份模型。
  - `ui/src/ui/schematicPagePlanner.ts`：`planFunctionalPages()` 规划电源分配页、搭铁页、按模块分组的信号页、接插件针脚表页；支持单卡续页、每页 8 符号 / 46 行上限、跨页引用 `P<n>`。
  - `ui/src/components/schematic/FunctionalSchematicView.vue`：分页标签、SVG 卡片（复用 `SchematicSymbol`）、网络 chip 点击高亮、跨页引用可点击、当前页 SVG / PNG 导出（复用图框与图例）。
  - `ui/src/views/SchematicView.vue`：新增 `functional` 模式并设为默认；原“A3 图纸 / 模块 / 泳道 / 接线图”全部保留，整束画板作为物理连通视图。
  - `ui/src/api/boardWindow.ts`：独立窗口模式类型加入 `functional`。
  - `ui/tests/netlistPagePlanner.test.ts` + `schematicBoard.test.ts`：网表分类、分页 / 跨页引用、默认入口与旧模式入口测试。
- **检查**：`vitest run tests/netlistPagePlanner.test.ts tests/schematicBoard.test.ts` 15 项全过；`vue-tsc --noEmit` EXIT=0；`./scripts/check.ps1 -Fast` 全绿（core、command、前端单测 166.4s、类型检查、vite build）；`./scripts/build.ps1 -DebugBuild` EXIT=0，产物 `target\debug\carre-tauri.exe`（60.6 MB）与 `target\debug\bundle\nsis\CarRe_1.30.27_x64-setup.exe`（11.28 MB）。
- **边界**：本轮仍为“对外接口级”功能表达，不画器件内部线圈 / 触点级完整电路；物理线束走向仍在原整束画板 / 泳道 / 展开图里编辑。

### 左上角项目切换器稳定性修复（2026-12-19 补充）

- `ProjectPicker.vue`：项目按钮固定宽度，名称截断不再让标题栏宽度跳动；列表行改为固定两行网格（统计在左下、改名 / 删除常驻右下），取消悬停替换内容的 `display:none`，行高 / 列宽不再随鼠标移动跳动；面板随窗口缩放重算位置并限制在视口内。
- 操作守卫：选择 / 新建 / 改名 / 删除在 `busy` 时统一禁用；删除被离开守卫拦下时不再误报「已删除」也不会关闭面板；改名与新建提交前 trim；`app.createProject` 在真正建项目前过离开守卫，成功后直接应用新项目；`app.deleteProject` 删除当前项目时停在原位置（末尾退回前一个），不再跳回清单第一项。
- 测试：新增 `ui/tests/projectPicker.test.ts` 4 项；`./scripts/check.ps1 -Fast` 全绿；`./scripts/build.ps1 -DebugBuild` EXIT=0（`target\debug\carre-tauri.exe` 60.6 MB）。

### 端子代号表新建 / JSON 导入格式修复（2026-12-19 补充）

- **新建失败修复**：`createBook` 不再先调用后端保存“只有空白条目”的空册（会被 normalize 丢弃后触发 `这册一条代号都没有`），改为先在前端建立本地草稿（`newBookDraft()`），第一条代号填好点「保存这一册」时才落盘；保存新册后自动设为当前代号表；未保存草稿禁止导出。
- **新建 id 修复**：`carre_core::terminal::Store::save` 返回实际落盘的 `(id, warnings)`；`terminal_book_save` 不再误返回 `current_id()`，前端保存新册后能正确回读新 id。
- **导出格式统一**：`TerminalPane.vue` 导出改用 `bookToJson()` 输出中文键（`格式版本 / id / 名称 / 来源 / 备注 / 条目`，条目字段 `代号 / 名称 / 别名 / 分组 / 类型 / 方向 / 线径 / 备注`），导出文件可直接再导入；新增 `docs/terminal-codes-json.md` 与可导入样例 `docs/terminal-codes-example.json`。
- **测试**：core 新增 `save_generates_id_and_returns_the_actual_id`、`import_accepts_the_documented_chinese_json_format`；前端 `terminalBook.test.ts` 新增 3 项；完整 `./scripts/check.ps1` 全绿；`./scripts/build.ps1 -DebugBuild` EXIT=0（`target\debug\carre-tauri.exe` 60.6 MB）。

### 线束代号册 / 线束号可重复 / 接插件新编号（2026-12-19 补充）

- **线束代号书（按公司分册）**：新增 `carre_core::harness_code`（`data/harness-codes/<id>.json` + `config/harness-code.json`），首启内置吉利册（CA / EN / EO / IP / SO / DR / RF）；支持新建、编辑、切当前、导出 / 导入中文键 JSON、复制最小示例，删册进 `.trash/`。新增命令 `harness_code_books` / `harness_code_book` / `harness_code_book_save` / `harness_code_book_delete` / `harness_code_book_import` / `harness_code_current` / `harness_code_set_current`。
- **设置页入口**：设置左栏新增「线束代号」；`HarnessCodePane.vue` 维护公司册与条目。新建线束面板（`HarnessNav.vue`）的下拉读当前册（可手输），选中代号时自动带出名称与备注提示。
- **线束号可重复**：`harness::store::create` 去掉同项目查重，同号多条线束共用列表展示，唯一性由内置 `h-xxxx` id 区分（新增 core 用例 `same_harness_code_is_allowed_twice_in_one_project`）。
- **接插件编号**：`harness::rules::connector_code` 改为「线束代号 + 两位序号」（如 `EN03`、`EN35`），兼容旧 `.C03` / `CN1` 尾号续排；接插件仍以 `c-xxxx` 内置 id 区分唯一。更新 `ConnectorDialog` 占位提示与相关测试。
- **文档与样例**：新增 `docs/harness-codes-json.md`、`docs/harness-codes-example.json`。
- **测试**：core `harness_code` 7 项 + `connector_code` 新格式用例 + 同号线束用例；command 层 `catalog_sees_connectors_of_every_harness` 适配新编号；前端 `tests/harnessCode.test.ts` 5 项。完整 `./scripts/check.ps1` 全绿，`./scripts/build.ps1 -DebugBuild` 通过。
- **补充（同日晚）**：「设为当前」后同步把下方编辑区切到该册（`switchTo` 后调用 `edit(id)`）；设置页操作栏新增「复制最小示例」按钮，点击调用剪贴板写入 `minimalBookJson()`；`terminalBook.test.ts` 增至 18 项，`./scripts/check.ps1 -Fast` 全绿并重新完成 debug 构建。

## 三、后续待办（未在本轮路线内）

- 3.7 / 3.8 及 4.6–4.8、6.3 等未在用户本轮点名路线中的条目，需按 `docs/harness-drawing-standard.md` §3.4 继续拆分排期；
- 原理图 / 拓扑图导出的正式图框与新版报表如要与展开图统一，下一步把 `expandedExport.ts` 的图框标题栏抽成共用模块；
- 分支段 / 固定点拖拽上图、孔位视图、工装板图（4.9）等仍保持不做。
### 接插件代号册 / 设置页（2026-12-19 补充）

- **后端**：新增 `carre_core::connector_code`（`data/connector-codes/<id>.json` + `config/connector-code.json`），按公司分册、代号册内去重（不分大小写）、删册进 `.trash/`、支持中文键 JSON 导入（id 撞了自动加序号）。首启落内置吉利册 `assets/connector-codes/geely.json`：共 **238** 条，按用户原始清单完整录入 —— CA 27、EN 33、EO 32、IP 50、RF 8、SO 60、DR 28（用户标题写 CA 26 / DR 22，但清单实际列出 27 / 28 行，按完整清单落库）。
- **命令层**：新增 `connector_code_books` / `connector_code_book` / `connector_code_book_save` / `connector_code_book_delete` / `connector_code_book_import` / `connector_code_current` / `connector_code_set_current`，DTO 字段为 camelCase，文件仍为中文键。
- **设置页**：设置左栏新增「接插件代号」；`ConnectorCodePane.vue` 支持公司册新建 / 编辑 / 切换当前 / 删除 / 导入导出中文键 JSON / 复制最小示例；条目表带「线束前缀筛选（CA / EN / EO / IP / RF / SO / DR）+ 关键词搜索」，显示筛选计数；线束分组由代号前缀自动识别；备注列承载「三厢 / 两厢 / 带天窗」等限定。
- **接插件弹窗联动**：`ConnectorDialog.vue` 的「编号」改为可搜索下拉（读当前接插件代号册，也允许手输新编号），选中代号后若名称还空着自动带出用途名称；已有自定义名称不覆盖；显示所选代号的车型 / 配置备注。
- **测试**：core `connector_code_tests.rs` 7 项（吉利种子 238 条与 7 组计数、幂等保留用户改动、保存去重、空册拒绝、中文 JSON 导入、删册进回收站、切换当前）；前端 `tests/connectorCode.test.ts` 8 项。
- **检查与构建**：完整 `./scripts/check.ps1` 全绿（core 527 passed、command 227 passed、e2e 全绿、前端 155 文件 1663 项全过、类型检查 EXIT=0、vite build 成功）；`./scripts/build.ps1 -DebugBuild` EXIT=0，产物 `target\debug\carre-tauri.exe`（60.9 MB）与 `target\debug\bundle\nsis\CarRe_1.30.27_x64-setup.exe`（11.3 MB）。


### 接插件代号改为多级分类选择（2026-12-19 补充）

- **接插件属性弹窗**：`ConnectorDialog.vue` 的「编号」从扁平下拉改为 `el-cascader` 两层级联选择 —— 第一层按线束代号分组（优先显示线束代号册里的名称，如「CA 发动机舱线束」；缺名称时退回「SO 线束」），第二层显示该线束下的接插件代号与用途（如「CA01 · 接仪表线束 1 线束连接器」）。支持关键词搜索、清空与 hover 展开，选中后仅回填接插件代号本身。
- **手动输入兜底**：新增「手动输入新编号 / 从代号册选择」切换；编辑已有但不在代号册里的自定义编号时自动落到手动输入模式，不丢值。
- **纯逻辑与测试**：`ui/src/ui/connectorCode.ts` 新增 `codeCascaderOptions()`（按 `PREFIX_ORDER` 分组、优先读线束代号册名称）；`ui/tests/connectorCode.test.ts` 增至 9 项。
- **检查与构建**：仅改 `ui/`，`./scripts/check.ps1 -Fast` 全绿（core 527、command 227、前端 155 文件 1664 项、类型检查、vite build）；`./scripts/build.ps1 -DebugBuild` EXIT=0。


### 接插件编号改为方案 C 大选择器弹窗（2026-12-19 补充）

- **交互**：`ConnectorDialog.vue` 的「编号」去掉会跳动的 `el-cascader`，改为固定高度的只读触发器（代号胶囊 + 名称 +「选择」+ 清除按钮）；点击打开固定 720×468 的 `ConnectorCodePicker.vue` 模态选择器：左侧线束分类（`ConnectorCodeGroupList.vue`：CA / EN / EO / IP / RF / SO / DR，带线束名称与条数），右侧搜索默认跨全库匹配代号 / 名称 / 车型配置，三列表格（代号 / 名称 / 车型 / 配置），底部显示已选预览与「取消 / 确定选择」。
- **键盘与稳定性**：支持 ↑↓ 切行、Enter 确认（搜索时默认选首条）、双击行确认、Esc 只关选择器（window capture 拦下，不连带关闭接插件属性弹窗）。编号字段结构固定（触发器 24px + 模式行 18px + 备注占位 16px），展开/搜索/切分类/选号不再影响底下的接插件弹窗高度。
- **名称回填**：区分「自动带出的名称」与「用户手改名称」：自动带出或名称为空时换代号跟随更新；用户手改后不再覆盖。
- **纯逻辑与测试**：`ui/src/ui/connectorCode.ts` 用 `codeGroups()` / `codeGroupLabel()` 替换 `codeCascaderOptions()`（固定分组顺序、线束名称优先、缺省 `XX 线束`、无前缀归「其他 / 未分组」排最后，`sortedEntries()` 同步把无字母前缀排到末尾）；`ui/tests/connectorCode.test.ts` 增至 10 项。
- **检查与构建**：仅改 `ui/`，`./scripts/check.ps1 -Fast` 全绿（core 527、command 227、前端 155 文件 1665 项、类型检查、vite build）；`./scripts/build.ps1 -DebugBuild` EXIT=0（`target\debug\carre-tauri.exe` 61 MB、安装包 11.36 MB）。

### 线束领域颜色设置页（2026-12-19 补充）

- **统一颜色注册**：新增 `ui/src/ui/domainColorDefaults.ts`（默认值 / 校验 / 归一化）、`domainColors.ts`（reactive 运行态 + `ui_extra.harnessDomainColors` 持久化 + 导线色解析）、`domainColorMeta.ts`（字段说明）。只管线束领域语义色，界面主题仍走 `styles/tokens.css` / 配色方案。
- **设置页入口**：设置左栏新增「线束颜色」，`HarnessColorPane.vue` 分四组：导线颜色（15 色）、线束图纸（16 项 × 浅 / 深两套纸）、图框标题栏（11 项 × 浅 / 深两套）、回路图（23 项 × 浅 / 深两套）；支持单项恢复默认、恢复本组默认、全部恢复默认（删除 `ui_extra` 键）。
- **接线**：
  - `harnessBoard/boardPalette.ts`、`boardChrome.ts`、`schematicStyle.ts` 全部从 `domainColors` 取当前值，默认值保持原样；
  - 导线色统一：`boardPalette.wire`、`WireRowCells` 色点、`PinTableView` 色点、`schematicStyle.wireColor` 共用 `wireColorHex`；色名 / BK 等字母代号 / 黄绿别名走同一张表；未自定义时深色纸仍用提亮默认色，自定义后浅 / 深纸统一；
  - `BoardCanvas` 监听 `domainColorRevision` 重画；`app.boot` 启动时加载；`BoardWindow` / `SchematicWindow` 挂载时加载，窗口重新获得焦点时重读颜色并刷新；
  - `SchematicBoardSheetChrome.vue` 图例色、`schematicExport.ts` 导出图框、`sheetHtml.ts` / `sheetStyle.ts` 导出 HTML 的图例与纸面改用当前领域色。
- **测试**：新增 `ui/tests/domainColors.test.ts` 7 项（坏值回落、导线别名 / 浅深纸解析、持久化与恢复默认、各渲染读取）；`settingsView.test.ts` 新增线束颜色页四组切换用例（共 9 项）。
- **检查与构建**：仅改 `ui/` + 文档，`./scripts/check.ps1 -Fast` 全绿（core 527、command 227、前端 156 文件 1673 项、类型检查、vite build）；`./scripts/build.ps1 -DebugBuild` 通过，产物 `D:\CarRe\target\debug\carre-tauri.exe`（61 MB）与 `D:\CarRe\target\debug\bundle\nsis\CarRe_1.30.27_x64-setup.exe`（11.31 MB）。

### 接插件代号支持连接符与显式分组（2026-12-19 补充）

- **背景**：部分公司的接插件代号写成 `CA-01`、`CA_01` 这类中间带连接符的格式；同时前缀不一定等于实际分组（如 `XH-01` 归到 `CA` 或中文自定义分组），仅靠「代号开头字母」不可靠。
- **JSON 结构（兼容旧文件，格式版本仍为 1）**：`条目` 每条新增可选字段 `分组`（Rust `CodeEntry.group`，命令层 DTO 为 `group`）；导入 / 保存自动去两端空格，旧版没有该字段时默认为空。设置页导出始终写出 `"分组"`，最小示例改为 `CA-01` + `"分组": "CA"`。说明文档同步到 `docs/connector-codes-json.md`。
- **分组规则**：`ui/connectorCode.ts` 新增 `entryGroup()`：显式 `分组` 优先（大小写不敏感），留空才按代号前缀自动识别；`CA-01` / `CA_01` 都能识别为 `CA`。筛选、排序、设置页筛子、大选择器分类 / 选中定位 / 搜索小标签全部改用 `entryGroup()`；`CA-01` 的尾部序号按 `01` 参与排序。
- **界面**：设置 → 接插件代号编辑表把只读「线束」列改为可编辑的「分组」列（占位提示自动识别结果如 `自动（CA）`），筛子改为「全部分组」；大选择器左栏支持中文自定义分组名（代号式分组仍优先显示线束代号册里的中文名）。
- **测试**：core `connector_code_tests.rs` 增至 8 项（新增 `分组` / `CA-01` 落盘读回与旧 JSON 兼容断言）；前端 `tests/connectorCode.test.ts` 增至 12 项（连接符前缀、显式分组覆盖、自定义分组、导出 / 最小示例字段）。
- **检查与构建**：完整 `./scripts/check.ps1` 全绿（core 528、command 227、端到端 227、前端 156 文件 1675 项、类型检查、vite build）；`./scripts/build.ps1 -DebugBuild` 通过，产物 `D:\CarRe\target\debug\carre-tauri.exe`（61 MB）与 `D:\CarRe\target\debug\bundle\nsis\CarRe_1.30.27_x64-setup.exe`（11.3 MB）。

### 代号册「设为当前」后旧数据回写修复（2026-12-20 补充）

- **原因**：`useTerminalBooks` / `useHarnessCodes` / `useConnectorCodes` 三套模块级缓存里，`reload()` 直接清掉 `pending` 并另起一次加载；设置页挂载时又会各触发一次 `ensure` + `reload`。若旧的读取（如 `api.book(旧册)`）比「设为当前」后的新读取晚返回，就会把旧的 `currentId` / `currentBook` / `summaries` 写回去，表现为部分页面仍显示旧册。
- **修复**：三套 composable 统一改为「串行队列 + 请求序号」：所有加载 / 切换按调用顺序排队执行，旧请求即使晚返回也会因序号过期被丢弃；`switchTo` 把写当前册与重读放在同一项队列任务里，避免中间插入的 `reload` 读到旧当前册；`summaries` / `currentId` / `currentBook` 在数据全部到位后一次写入。
- **测试**：新增 `ui/tests/codeBookSwitch.test.ts` 3 项（三套代号册分别覆盖「慢的旧加载晚回来不覆盖刚切好的新册」）。
- **检查与构建**：仅改 `ui/` + 文档，`./scripts/check.ps1 -Fast` 全绿（core 528、command 227、前端 157 文件 1678 项、类型检查、vite build）；`./scripts/build.ps1 -DebugBuild` 通过，产物 `D:\CarRe\target\debug\carre-tauri.exe`（61 MB）与 `D:\CarRe\target\debug\bundle\nsis\CarRe_1.30.27_x64-setup.exe`（11.31 MB）。

### 代号册设置页改为方案 A：左册架 + 右工作台（2026-12-20 补充）

- **三页统一骨架**：新增 `components/settings/CodebookWorkbench.vue`（240px 左栏 + 右工作区、标题/备注内联编辑、动作栏、状态 pill、筛选条、告警块、紧凑行内编辑表格与底栏说明，全部走语义 token 并适配深色）、`CodebookRail.vue`（代号册搜索、册数、卡片列表、当前在用标记、设为当前/删除、新建/导入）、`CodebookAliasesInput.vue`（逗号/顿号/分号分隔，输入时保留尾分隔符，失焦去重归一）。
- **端子代号**：`TerminalPane.vue` 改为工作台表格，加入分组胶囊筛选（含「未分组」）、覆盖代号/名称/分组/类型/方向/备注/线径/别名的搜索；加条按当前分组落位，空代号保存时清筛选并定位聚焦；线径 `@change` 才转数字，避免输入 `1.` 被吃小数点。
- **线束代号**：`HarnessCodePane.vue` 改为工作台表格，加入搜索，每行显示 `EN03` / `EN35` 两个自动编号预览 chip，底栏保留示例。
- **接插件代号**：`ConnectorCodePane.vue` 改为工作台表格，保留排序、显式/自动分组与「自动（CA）」占位，加入分组胶囊、计数、搜索与加条对齐当前分组。
- **测试与验证**：新增 `ui/tests/codebookPanes.test.ts` 3 项（端子筛选/加条/别名尾逗号；线束预览与切册；接插件分组筛选与左栏设为当前）；`./scripts/check.ps1 -Fast` 全绿（core 528、command 227、前端 157 文件 1678 项、vue-tsc、vite build），新增 3 项单测单独通过、`vue-tsc --noEmit` 通过；`cargo build -p carre-tauri` 通过并重建 `target/debug/carre-tauri.exe`。端子页首版桌面截图核对后微调了工作台高度（`calc(100vh - 170px)`）与端子表 `min-width: 780px`，消除删除列被挤出与外层纵向滚动。

### 器件页方案 A+：符号库接入 + 端口映射图 + 绑定明细（2026-12-20 补充）

- **后端**：`Device` 新增可选 `symbol_id`（JSON 键 `"符号"`，空 = 自动匹配）；新增 `carre_core::harness::device_view::device_bindings()`，遍历全部线束的接插件孔位（`device_id` 匹配且 `device_port` 非空）与导线表，汇总端口 / 线束 / 接插件 / 孔号 / 信号 / 线号 / 主色 / 条色 / 线径 / 对端；`harness_device_doc` 与 `connections` 的 `DeviceConnRow` 透传 `symbolId` 与 `bindings`。绑定 / 解绑仍以线束孔位表为唯一写入入口，器件页只读。
- **符号库接入**：器件只存 `symbolId`，图形永远取符号库当前版本；空值按 `classifyDevice` 自动分类，引用已删标记失效、已停用标记停用并回退自动分类。新增 `ui/deviceSymbols.ts`、`DeviceSymbolPicker.vue`、`SymbolGlyph.vue`；器件页可搜索选择内置 / 自定义符号并跳转符号库新建；原理图 `buildBoardModel` 携带 `symbols` 解析 `symbolDef`，`SchematicBoardNode.vue` 优先用 `SymbolGlyph` 渲染显式符号。
- **前端 A+ 工作台**：`DeviceView.vue` 保留左目录 + 右详情，头部显示符号头像 / 位号 / 名称 / 脏标记，下设四个页签 —— 概览（四张就绪卡 + 基本属性 + 器件符号 + 关联接插件）、引脚与连接（关联接插件胶囊 + 固定行高 SVG 符号映射图 + 当前端口条 + 绑定明细表，图 / 表选中联动，未绑定虚线警告，可筛选全部 / 未绑定，改绑 / 去绑定跳回孔位表）、功能定义（原 `DeviceFunctionalPanel`）、使用位置（按线束列出接插件）。新增 `ui/devicePins.ts`、`DeviceOverviewPanel.vue`、`DevicePinsPanel.vue`（样式拆到 `DevicePinsPanel.css`）、`DeviceUsagePanel.vue`。
- **测试**：后端 `harness_tests.rs` 新增 `device_doc_carries_symbol_and_pin_bindings`；前端新增 `tests/devicePins.test.ts` 4 项、`tests/deviceSymbols.test.ts` 6 项，`deviceView.test.ts` 增至 6 项（引脚页签映射图 / 明细 / 未绑定跳转、打开符号库走 `setTool`）。
- **检查**：完整 `./scripts/check.ps1` 全绿（core 528、command 228、端到端 228、前端 160 文件 1693 项、类型检查、vite build）。规模盘点非空：这轮只给 `ui/schematicBoard.ts` 增量加了可选的 `symbols` / `symbolDef` 解析，没有拆它，避免在器件页改造中牵动原理图布局；其余新增组件均在软上限内。

### 原理图模块重整：统一接地模型、入口分层与工作台拆分（2026-12-25 补充）

- **统一电气连通模型**：`ui/src/ui/netlistModel.ts` 更名为 `ui/src/ui/electricalModel.ts`（类型 `ElectricalModel` / `ElectricalNet`，入口 `buildElectricalModel`）。`SchematicView` 只算一次模型，同时喂给功能接口图、画板（`BoardInput.electrical` + `boardNetsFromElectrical` 投影）与网络表；画板网络直接带 `kind`，不再从线号正则猜类型。删除 `schematicBoardNets.ts` 里重复的 `buildBoardNets`，只保留走线追踪辅助。
- **入口与命名**：顶部改为四个并列板块「原理图 / 接线图 / 线束图 / 出图」；原理图内只保留「功能接口图 / A3 图纸 / 泳道」三个视图，接线图从原理图模板中独立出来。范围提示写明「功能接口级原理图：只表达端口/网络连接，不画器件内部电路」，并补齐接线图/原理图/线束图边界。
- **工作台拆分**：`SchematicBoardWorkbench.vue` 由 998 行降到 584 行（低于 600 行软上限）；版面、选中、右键菜单、导航、指针与导出各自成 composable：`useSchematicBoardLayout`、`useBoardSelection`、`useBoardContextMenu`、`useBoardNavigation`、`useBoardPointer`。舞台（SVG、标尺、框选层、搜索、小地图、对齐条）抽成 `SchematicBoardStage.vue`，父组件 scoped CSS 通过 `:deep()` 适配子组件内部。
- **测试**：前端全量 193 文件 1942 项通过；`vue-tsc --noEmit` 通过；`vite build` 通过；`carre-core` 全绿；`carre-tauri --lib` 253 项、端到端全绿。

### 器件级电路模型与器件原理图（2026-12-25 补充）

- **问题**：原「器件」只是挂在接插件上的功能说明，不是电气网络节点，电源、开关、保险丝之间没有可连通的端口关系。本轮把器件功能端口升级为正式节点 `devicePort`（`electricalModel.ts` 的 `devicePortKey(deviceId, portId)`），孔位同时带 `deviceId` 与 `devicePort` 时把孔位网络与端口并网；端口角色 `supply` 归电源网络、`ground` 归搭铁网络，网络默认标签与 `deviceIds` 也纳入端口。
- **器件级模型**：新增 `ui/src/ui/deviceCircuit.ts`（拆分为 `deviceCircuit.ts` 编排 331 行 + `deviceCircuitTypes.ts` 类型 177 行 + `deviceCircuitParts.ts` 摘要/内部导通/连接关系 295 行）。按器件生成端口、网络、对端与绑定状态，输出电源链路（按 `BAT` / `IG` / `ACC` 上游聚合保险丝及下游网络/端口）、器件内部导通（开关档位 `positions[].closed`、继电器 `links[]` 线圈/常开/常闭、保险丝 `IN ↔ OUT`、二极管 `A → K`）、外部连接（`wire` 物理线、`supply` 电源链路、`ground` 搭铁）与内部导通 `internal` 连接；检查提示覆盖功能定义问题、未定义功能、无功能端口、按器件聚合的端口未绑定孔位（最多列 6 个）、端口悬空、孔位指向不存在器件。
- **视图与入口**：新增 `components/schematic/DeviceCircuitView.vue` + `DeviceCircuitView.css`（只读），展示统计、电源链路、器件卡与内部导通、连接关系筛选（全部 / 物理连线 / 电源链路 / 搭铁 / 内部导通）、搭铁汇总与检查提示；点网络标号可高亮并淡化无关器件，点检查项可定位器件卡。`SchematicView.vue` 新增 `device` 模式并设为默认，入口顺序为「器件原理图 / 功能接口图 / A3 图纸 / 泳道」；`SchematicWindow.vue`、`api/boardWindow.ts` 与 `commands/board_window.rs` 的窗口模式白名单同步加入 `device` / `functional`。
- **已知边界**：`power.json` 的保险丝上游只有 `BAT` / `IG` / `ACC` 标签，没有与源器件端口建立显式串联；当前链路按上游标签把电源轨接到保险丝 `IN`，再接到下游网络端口。器件的 `IN → OUT` 内部导通规则已支持，后续要表达「电池 B+ → 保险丝 → 开关」需在器件数据中补充电源端口串联字段或用导线/孔位绑定接入。
- **测试**：新增 `ui/tests/deviceCircuit.test.ts` 7 项（端口并网、电源→保险丝→开关→负载→搭铁、内部导通规则、问题聚合、器件级保险丝 `IN→OUT`、视图渲染/筛选/高亮、空态）；`schematicBoard.test.ts` 默认视图断言改为 `device` 并验证可切到功能接口图。6 个相关测试文件共 55 项通过，`vue-tsc --noEmit` 通过。

### 原理图显式逻辑导线（2026-12-25 补充）

- **数据结构**：`carre-core` 新增 `harness/logical_wire.rs` 的 `LogicalWire`（`id / code / fromDevice / fromPort / toDevice / toPort / remark`），落盘在项目 `devices.json` 的「逻辑导线」数组里，和器件一起走项目派生 / 回收；`save_devices` 与 `save_logical_wires` 互不覆盖对方的数据。
- **校验**：保存时后端自动补 `lw-0001` 起的 id；`logical_wire_problems` 校验两端器件存在、端口在该器件 `functional.ports` 中存在、不能自己连自己、不能重复连接同一对端口（方向不敏感）；`harness_device_doc` 的问题列表也会带上逻辑导线问题。只读模式下只放行 `harness_logical_wires`，`harness_save_logical_wires` 按写命令拦截。
- **电气并网与原理图**：`buildElectricalModel` 接收 `logicalWires`，把两端器件端口 `devicePort` 直接并网（即使端口未绑孔位也会出现在网络里）；`deviceCircuit` 生成新的 `logical` 连接类型，在器件原理图连接关系里单独显示「显式导线」并带编号 / 备注，同一对端口不再重复画普通物理连线。
- **界面**：`SchematicView` 读取逻辑导线并喂给电气模型；`DeviceCircuitView` 头部新增「显式逻辑导线」入口（2026-12-28 起统一跳到「电气 → 导线」的显式逻辑导线页签），增删改起点 / 终点器件端口、编号与备注，保存成功后重读模型并重绘；连接关系筛选新增「显式导线」。
- **测试**：core 新增 `logical_wire_checks_endpoints_ports_self_and_duplicates`；命令层新增 `logical_wires_round_trip_validate_and_survive_device_save`（id 分配、读回、再存器件不丢线、坏端口拒存且旧数据不变）；前端 `deviceCircuit.test.ts` 新增显式导线并网 / 视图显示用例。

### 显式导线全视图 / fuseBox 槽位级绑定 / 槽位网格拖拽与空槽新建（2026-12-25 补充）

- **显式逻辑导线全视图**：`schematicBoard.ts` 接入 `logicalWires`，参与显式导线的孔位绑定接插件会进入 A3 图纸节点；`logicalEnd` 依次按「端口绑定孔位 → fuseBox 器件端口槽位对应保险丝 → fuse 器件同编号保险丝」解析端点，落不到图上时给出告警；A3 / 泳道新增 `logical` 边（紫色虚线 `10 4 2 4`、始终带编号标签）。`schematicPagePlanner.ts` 生成「显式逻辑导线」功能接口页（每条导线一张卡，列出起止端口与网络），器件卡补充 `显式导线 <编号>` 与 `devicePort` 端点；`FunctionalPagePaper.vue` / `FunctionalSchematicView.vue` / `FunctionalPageThumb.vue` 增加 `logical` 图标、色调与文案。`PowerView` 与 `DeviceView` 头部新增「显式逻辑导线」入口（2026-12-28 起统一跳到「电气 → 导线」的显式逻辑导线页签）。
- **fuseBox 槽位级绑定**：`FunctionalPort` 新增可选 `slot`（camelCase），后端 `DeviceFunctional::normalize` 对非 `fuseBox` 清空槽位；`problems` 校验正整数、同器件端口不重复、绑定槽位前必须先绑定配电盒；`box_binding_problems` 再校验槽位号不超过绑定盒的 `slot_count`。前端 `deviceFunctional.ts` 同口径校验，`DeviceFunctionalPanel.vue` 在 `fuseBox` 端口行增加「槽位」输入；`ElectricalBox` 透传 `slotCount`，`buildDeviceCircuit` 把端口槽位解析到盒内同槽保险丝（`slotFuseId` / `slotFuseCode`、计入已连接），空槽 warn、越界 error；`DeviceCircuitView.vue` 端口行显示 `槽 N · 保险丝编号`（空槽标黄），盒卡片标题显示绑定器件的槽位绑定摘要。
- **槽位网格拖拽与空槽新建**：`PowerSlotBoard.vue` 支持把保险丝（格内 / 未指定槽位 / 未进配电盒）拖到任意盒体的格子调整槽位（跨盒时清掉旧盒的显式馈电），拖动时目标格高亮；空槽显示「＋新建」按钮，点击后在当前草稿 `fuses` 中按 `emptyFuse` 生成保险丝并写入 `boxId` / `slot`（单馈电盒自动归属馈电），随后跳到保险丝详情编辑，未保存盒体（无 id）禁用新建。
- **测试**：core 新增 `fusebox_port_slot_validation`、`fusebox_port_slot_round_trips_json`、`box_binding_checks_port_slot_range`；前端新增 `logicalWireViews.test.ts`（3 项）、`deviceFunctional.test.ts` 槽位校验用例、`deviceCircuit.test.ts` 槽位解析与空槽 / 越界提示用例、`powerView.test.ts` 空槽新建 + 拖拽调槽 + 保存带回槽位用例。

### 电源链路结构化上游端口与原理图显式电源边（2026-12-25 补充）

- **字段与落盘**：保险丝新增可选 `upstreamPort`（`power.json` 中文键 `"上游端口"`）；配电盒每路馈电 `BoxFeed` 同样新增 `upstreamPort`（`feeds` 内 camelCase，旧数据缺省为空串）。格式统一为 `器件id:端口id`（如 `d-0001:B+`）；老 `upstream` 字段完整保留，只作常量 / 上游保险丝 / 标签兜底。
- **校验**：`carre-core` 新增 `split_port_ref` 与 `upstream_port_problems`，保存电源时校验引用格式、器件存在、端口在该器件功能定义里存在；格式或引用不存在挡保存，端口角色不合适（非供电 / 输出 / 双向）只在界面与原理图提示、不硬挡，避免先填后改被卡死。
- **解析优先级**：器件原理图与电气模型执行「保险丝自身显式端口 > fuseBox 槽位端口（槽位保险丝 IN 的直接上游）> 盒内馈电显式端口 > 同网 supply 源端口兜底 > 文字标签」。槽位端口与盒内馈电上游来源不同时给出「来源不同；原理图按槽位端口画」提示；显式端口解析不到时退回标签并提示。
- **电源页**：`PowerInspector` 新增「上游端口」下拉（列出器件端口，非电源端标注「非电源端」并可选中提示），显示已选端口标签与链路提示；`PowerBoxDialog` 每路馈电新增「上游端口」下拉并在 `commitFeeds` 保留 / 清理该字段；`PowerView` 首屏并行加载器件清单传给检查器与配电盒对话框。
- **原理图**：`buildDeviceCircuit` 输出 `upstreamSourceKind / upstreamSourceKey / upstreamSourceLabel / upstreamSourceDeviceId / upstreamSourceDeviceTag / upstreamSourcePortId / upstreamNote`，来源为端口时按端口成轨；连接关系里 `supply` 边改为「器件端口 → 保险丝 IN」的显式端口端子，不再只从文字电源轨出发；器件卡显示「上游来源 + 解析方式 + 提示」。A3 图纸 / 泳道 / 模块视图的 `buildBoardModel` 在保险丝显式端口或 fuseBox 槽位端口绑定了孔位时，从孔位接插件节点追加 `supply` 边到保险丝，并将保险丝节点名显示为「端口 器件.端口」。
- **测试**：core 新增 `upstream_port_refs_validation`、`split_port_ref_handles_bad_input`；命令层新增 `upstream_port_round_trip_and_validation`（落盘往返、`power.json` 读回、非法引用拒存）；前端新增 `tests/powerPorts.test.ts`（4 项）、`tests/schematicSupplyEdge.test.ts`（1 项），`deviceCircuit.test.ts` 增至 18 项（显式端口优先与电源边、同网兜底、槽位端口优先与来源不同提示、盒内馈电端口），`powerView.test.ts` 增至 10 项（首屏加载器件并传给检查器）。


### 导线模块：物理导线与显式逻辑导线统一入口（2026-12-28 补充）

- **入口合并、数据模型不合并**：新增一级模块「电气 → 导线」（`views/WireView.vue`），顶部两个页签承载两类导线：**物理导线** 属于单条线束（`WireDoc`，端点为接插件孔位 / 并接点，有编号 / 线径 / 颜色 / 长度来源 / 线组，继续参与线束图、BOM、线径与保险丝校核、长度对账、三维走向）；**显式逻辑导线** 属于整个项目（`LogicalWire`，端点为器件功能端口，仅编号 / 备注，服务器件原理图、电气连通模型和 A3 / 泳道逻辑连接，不进 BOM）。两者保留原有存储、校验与归属。
- **物理页签搬迁**：原线束清单里的导线表、并接点、线组编辑区搬入「导线 → 物理导线」，顶部先选线束，再分导线 / 并接点 / 线组子页；保留草稿、历史恢复、撤销重做、完成度回跳与整束历史恢复。线束清单页头保留只读导线统计，新增「管理导线」入口带 `harnessId` 跳到新模块；旧导航意图中的 `wires/splices/groups` 也自动转到新模块。
- **显式逻辑导线页签**：新增 `components/wires/LogicalWirePanel.vue` + `LogicalWireCard.vue` 与纯规则 `ui/logicalWires.ts`，支持加载器件与逻辑导线、单行编号 / 起止器件端口 / 备注编辑、逐行校验提示（与后端 `logical_wire_problems` 同口径）、关键字 / 按器件 / 只看异常筛选、删除确认、放弃修改与脏状态保护；器件页、电源接地页、原理图视图的入口统一改为跳到本模块（器件页带当前器件过滤），旧 `LogicalWireDialog.vue` 移除。
- **测试与验证**：新增 `logicalWires.test.ts`（纯规则）与 `wireModule.test.ts`（逻辑页加载 / 保存失败与成功 / 筛选 / 跳转、导线模块按意图切换页签与线束加载、空态引导），并同步 `registryLayout` / `fontSize` / `deviceView` / `powerView` / `schematicView` / `harnessTabs` / `androidUiGuard` 测试；相关 11 个文件 82 项通过，`vue-tsc --noEmit` 通过。


## 原理图画板质量修复（`fix/schematic-board-quality`）

- **统一画板节点模型**：`BoardNodeKind` 增加 `device` 独立器件节点；没有挂载接插件的器件（电源 / 开关 / 继电器 / 配电盒 / 负载等）按功能端口生成带端口行的器件卡片直接上板，挂了接插件的器件仍由接插件承载避免重复。`buildBoardModel` 从未画接插件出发也会把显式逻辑导线两端器件及其上游来源 / 配电盒纳入版面；`logicalEnd` 对独立器件端口落点，保险丝上游 supply 边可直接从独立器件拉出；校核问题 target 指向真实节点（含 `device:<id>`），检查器可「定位到元件」。自动布局（图纸 / 四区模块 / 泳道）、走线锚点、目录分组、搜索、检查器、小地图与网络表同步支持 `device`。
- **版面存储统一**：线束图版面（坐标 / 并接锚点 / 出线方向 / 出线口）从 `ui_extra` 迁入 `harness_layout.layout_json` 的 `harnessBoard` 字段，与 A3 图纸 / 泳道版面同一记录；新增 `harness_get_board_layout` / `harness_save_board_layout` 命令，保存 A3 或线束图版面互不覆盖；派生项目、导入导出、删除自动跟随，老 `ui_extra` 键首次读到自动迁入并清理。
- **共享拓扑口径**：新增 `ui/src/ui/schematicTopology.ts` 统一 `devicePortKey` / `parseDevicePortKey` / `logicalWirePortKeys` / `logicalWireDeviceIds`，电气连通模型与 A3 画板共用。

## 逻辑导线点选追踪与绘制模式顶栏避让（`fix/schematic-logical-trace`）

- **逻辑导线点选追踪**：A3 图纸 / 四区模块 / 泳道（非网络表）默认绘制显式逻辑导线（紫色虚线 + 编号标签），不再只在网络聚焦或导出时出现。`BoardLink` 补充 `logical` 元数据（逻辑导线 id、编号、备注、两端器件与端口、器件位号）；画板边 `RenderedBoardEdge.wireId` 对逻辑边记录 link id。新增 `traceLogicalChain` 沿相同落点（同一接插件孔位 / 器件端口 / 保险丝或搭铁节点）展开整条显式逻辑链，不混入物理导线与供电 / 搭铁归属边。点逻辑线或其编号标签可选中并高亮整条逻辑链，检查器显示编号、起点、终点、备注与「去导线修改」入口；选中物理导线或聚焦网络时逻辑线保留但置淡，拖动元件时追踪中的逻辑链实时重算。
- **绘制模式顶栏避让**：安卓端图纸页一级顶栏与二级视图胶囊是悬浮层，`SchematicEditorWorkbench.css` 为 `html.is-android .ed-shell:not(.fullscreen)` 增加 `padding-top: 112px`（`box-sizing: border-box`），让工具栏与状态条整体落到悬浮层下方；全屏时不加，保持原满屏布局。
- **测试**：`logicalWireViews.test.ts` 增至 5 项（逻辑边元数据 / link 标识、逻辑链追踪、挂载工作台默认绘制逻辑线并点击线与标签选中 / 取消、检查器显示两端端口与备注）；`androidUiGuard.test.ts` 增加绘制工作台顶部留空守卫；`docs/android-ui-checklist.md` 增加真机验收项。
- **拓扑节点新建上级**：`NodeCreateForm` 新增 `preferredParentId`，新建节点时优先把当前主视图选中的节点作为上级；表单打开期间切换选中节点，上级也会跟随当前选中节点，只有未选中或选中项失效时才退回第一个候选。`nodeModule.test.ts` 增至 15 项（新建默认上级、打开表单期间切换选中节点）。

## 电路端点统一模型第一阶段（`feat/circuit-endpoint-model`）

- **统一端点 key**：`schematicTopology.ts` 增加 `pinEndpointKey` / `spliceEndpointKey` / `groundEndpointKey` / `fuseTerminalKey` / `normalizeFuseTerminal`，`ElectricalEndpoint.kind` 复用 `CircuitEndpointKind`；器件端口、孔位、并接点、保险丝端子、搭铁点走同一套 key。
- **只读绑定派生**：新增 `ui/src/ui/circuitBindings.ts` 的 `buildEndpointBindings({ harness, power, devices })`，生成 `pin-device-port / pin-fuse / pin-ground / fuse-device-port / ground-device-port` 绑定，带 `bound / dangling`、`reason`（`missing-device / missing-port / missing-fuse / missing-ground`）与可读 `detail`；不改后端落盘格式。
- **并网与内部导通共用**：`ElectricalModel` 新增 `bindings` 与 `internalLinks`；`buildElectricalModel` 改为按绑定并网，旧顺序与悬空并网行为保持不变；开关档位 / 继电器 / 保险丝 / 二极管内部导通规则从 `deviceCircuitParts.ts` 抽到 `circuitBindings.ts` 的 `buildDeviceInternalLinks`，器件原理图直接消费 `model.internalLinks`。
- **检查消费**：`deviceCircuit` 消费悬空绑定，新增「孔位绑定指向不存在的器件端口 / 保险丝 / 接地点」问题；器件缺失仍由原聚合检查负责，不重复告警。
- **测试与验证**：新增 `ui/tests/circuitBindings.test.ts` 3 项；`deviceCircuit.test.ts` 23 项、`logicalWireViews.test.ts` 5 项、`netlistPagePlanner.test.ts` 4 项、`functionalSchematicView.test.ts` 4 项通过；`vue-tsc --noEmit` 与 `vite build` 通过。设计 / 后续阶段见 `docs/schematic-editor/endpoint-model.md`。

## 电路端点统一模型第二阶段：物理导线端点扩展（`feat/circuit-endpoint-model`）

- **端点协议**：物理导线继续用 `fromNode / toNode` 表达非孔位落点，新增 `port:<器件id>:<端口id>`（直接落器件功能端口）与 `fuse:<保险丝id>:IN|OUT`（直接落保险丝端子）两种前缀；`gnd:<搭铁点id>` 与裸 id 并接点保持原约定。不新增数据库字段，SQLite schema 仍为 v2，旧数据零迁移。
- **后端校验与统计**：`WireEnd` 新增 `device_port / fuse_terminal / external_endpoint_label` 与 `has_external_prefix`；`wire_end_problems / wire_stats / wire_problems` 增加 `devices`、`fuses` 入参，校验端口格式 / 器件与端口存在 / 保险丝存在 / 端子只能 IN 或 OUT；命令层 `collect_wire_doc` 与保存校验统一加载 `power` 和 `devices`。
- **图纸读取同步**：接线图 `schematic.rs`、器件视图 `device_view.rs`、快照差异 `snapshot_diff.rs` 使用统一外部端点文案；并接点统计与拓扑分支只认裸 id，外部端点不再被误当并接点或「已删除」。
- **前端**：`harnessWire.ts` 增加端口 / 保险丝端点 key、解析与可读标签，端点下拉新增「器件端口」「保险丝端子」两组；`WireView` 加载器件并传入 `power.fuses`；`electricalModel` 将物理导线的 `gnd: / port: / fuse:` 端点归一成与绑定层相同的 key；`schematicBoard` 能把外部端点画到搭铁 / 保险丝 / 器件节点；`harnessCheck / drawingConsistency / schematicSearch / pinTable / schematicModel` 同步识别外部端点，避免误报。
- **测试**：core 新增器件端口 / 保险丝端子端点校验与统计用例；前端 `harnessWire.test.ts`、`circuitBindings.test.ts`、`schematicBoard.test.ts` 新增用例，`vue-tsc --noEmit` 通过。设计和后续阶段见 `docs/schematic-editor/endpoint-model.md`。

## 电路端点统一模型第三阶段：接插件配对与中间接插件显式化（`feat/circuit-endpoint-model`）

- **用途派生**：不新增落盘字段，按 `deviceId / mate` 派生「器件端 / 中间对接 / 未挂器件」；Rust `MateEntry::purpose()` 与前端 `connectorPurpose(row)` 同口径。
- **配对归一**：Rust `mate_pairs(&MateCatalog)` 与前端 `connectorPairs(rows)` 都把互指的两行收成一对、只输出一次，按 key 排序；单向 / 悬空 / 自指保留。`inline` 仅用于双方状态 `已配对` 且都不挂器件的中间接插件。
- **孔号映射校验**：`pin_map_issue_with_mate` 按对方孔数校验目标孔，新增重复目标校验；`pin_map_symmetry_issue` 检查两端都填映射时反向一致；`mate_problems` 统一接入。
- **连接分区**：接插件表新增「用途」列；孔号映射改为可就地编辑的 `el-input`（占位 `如 1-2,2-1`），改动走原草稿 `markDirty`；头部显示「N 对 / N 对中间对接」，配对计数只统计与本束有关的配对。
- **器件面板**：器件接插件按线束分组展示「N 个插头 · 跨 N 条线束」；新增「中间对接」分组显示 `A ↔ B`、两端线束与映射，并把两端从「未挂器件（悬空端 / 失效引用）」中剔除。
- **测试**：Rust `harness::mates::tests` 18 项通过，`cargo test -p carre-core --lib -- --test-threads=1` 全量 638 项通过；前端 `harnessMate.test.ts` 12 项（含用途与中间对接 3 项）、`deviceList.test.ts` 5 项、`androidUiGuard.test.ts` 10 项通过；`vue-tsc --noEmit` 与 `vite build` 通过。设计见 `docs/schematic-editor/endpoint-model.md` 第 7 节。

## 电路端点统一模型第四阶段：逻辑导线的物理实现路径（`feat/circuit-endpoint-model`）

- **纯前端推导**：新增 `ui/src/ui/logicalWirePath.ts`（`buildPhysicalPathGraph / deriveLogicalWirePath / deriveLogicalWirePaths / logicalWirePathSummary`），不新增后端 API / schema，读取已保存的器件、全部线束 / 物理导线与电源主数据。
- **图规则**：节点为器件端口 / 保险丝端子 / 搭铁点（沿用统一 key）与按线束限定的孔位 / 并接点；边来自 `buildEndpointBindings` 的 bound 绑定、物理导线（含 `gnd:` / `port:` / `fuse:` 直接端点）、接插件配对（孔号映射优先，否则按同信号名已用孔；单向配对按物理插合双向可走，悬空不建边）；不沿器件内部导通边展开。无向图 BFS 取最短路径。
- **结果状态**：`complete`（物理贯通，steps 输出 端口 → 孔位 → 导线 → 并接点 → 配对 → … → 端口，统计导线 / 并接点 / 配对数与跨线束数）、`partial`（两端各有物理连接但物理图不连通）、`logical`（至少一端未绑定物理孔位 / 导线，仅逻辑连接）；未贯通时 `notes` 说明原因。
- **界面**：`LogicalWirePanel` 加载全部线束 / 导线 / 电源建立物理图，草稿逻辑导线实时推导；`LogicalWireCard` 底部显示「物理实现路径」汇总、链路标签与未贯通原因。
- **测试**：新增 `logicalWirePath.test.ts` 7 项；`wireModule.test.ts` 9 项、`androidUiGuard.test.ts` 10 项通过；`vue-tsc --noEmit`、`vite build` 通过。设计见 `docs/schematic-editor/endpoint-model.md` 第 8 节。
- **跨模块审计修复**：连接页器件面板改传全量 `connectorPairs`（器件视角跨线束，之前只传本束配对会漏掉其他线束的中间对接并把它们留在「未挂器件」）；孔号映射占位避免清空后仍显示旧映射；外部保险丝端点格式校验与 Rust 对齐（必须 `fuse:<id>:IN|OUT`，不能缺端子或多段冒号），`drawingConsistency` / `schematicBoard` / `electricalModel` 同步；`harnessCheck` 的 `fuse-match` 把物理导线直落 `fuse:` 端子的情况纳入保险丝保护范围；`LogicalWirePanel` 物理侧读取失败时不再阻塞主数据，也不按残缺物理图输出路径结论。补充 `harnessCheck` 直接保险丝端点与 `harnessWire` 格式校验用例。


## 电路端点统一模型第五阶段：接线图逻辑投影（`feat/circuit-endpoint-model`）

- **投影模型**：新增 `ui/src/ui/schematicProjection.ts`，只读派生当前接插件孔位的绑定标记（器件端口 / 保险丝 / 搭铁）与经过该接插件的显式逻辑导线；完整路径按 `steps` 归孔，`partial / logical` 按端点端口绑定归孔并保留原因。
- **图纸渲染**：接线图导线行与备用 / 悬空孔行在孔位列旁画逻辑关联小标，端子正视图对应孔位右上角画同色圆点；表格下方新增「逻辑投影」区，显示逻辑导线编号、两端端口、物理路径 chips、状态与未贯通说明；`buildSchematicSheet` 将投影区计入图纸高度并顺延标题栏，导出 SVG / PNG 一并带出。
- **检查器与数据加载**：右侧检查器选中导线 / 孔位时显示「逻辑关联」；`SchematicView` 接线图视图异步读取器件 / 电源 / 逻辑导线 / 全部线束物理图，读取不全时只关闭路径投影、不挡主图，线束图保持纯物理。
- **测试与验证**：新增 `schematicProjection.test.ts` 6 项；`schematicSheet.test.ts`、`schematicView.test.ts`（共 20 项）增补用例；定向 vitest 133 项通过，`vue-tsc --noEmit`、`vite build` 通过。设计见 `docs/schematic-editor/endpoint-model.md` 第 9 节。
- **审计修复**：端口 id 带冒号兼容 `parseDevicePortKey`；多绑定小标补 `+N`；导线行 / 备用孔描述列让小标宽度；备用 / 空置 / 悬空孔检查器补齐路径卡；线束列表 / 逻辑导线读取失败不输出残缺「仅逻辑连接」结论。
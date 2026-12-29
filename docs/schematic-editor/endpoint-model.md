# 电路端点统一模型（Endpoint Model）

> 分支：`feat/circuit-endpoint-model`  
> 目标：器件功能端口、接插件孔位、保险丝端子、搭铁点共用一套“电路端点”口径，但保持原有分表存储，不把物理孔位合并进器件；第一阶段只做只读派生层，第二阶段在不新增数据库字段的前提下扩展物理导线端点。

## 1. 数据边界

- **电气层**：`devices.json` 的器件功能端口、显式逻辑导线、电源链路 / 搭铁关系。
- **物理层**：线束接插件孔位、物理导线、并接点、走向树、线束图。
- **连接方式**：`EndpointBinding` 只读绑定关系，把器件端口与孔位 / 保险丝 / 搭铁点连起来；`buildElectricalModel` 消费绑定并网，器件内部导通由 `DeviceInternalLink` 单独表达，不强行并网。
- **存储不合并**：器件端口、孔位、保险丝、搭铁仍然各自落原表；绑定关系当前由现有字段派生，不新增持久化字段，老项目零迁移即可读。

## 2. 统一端点类型

`ui/src/ui/circuitBindings.ts`：

- `CircuitEndpointKind`：`pin` / `splice` / `fuse` / `ground` / `devicePort`
- 端点 key 统一放在 `ui/src/ui/schematicTopology.ts`：
  - 器件端口 `port:<deviceId>:<portId>`
  - 接插件孔位 `pin:<connectorId>:<pinNo>`
  - 并接点 `splice:<nodeId>`
  - 保险丝端子 `fuse:<fuseId>:<IN|OUT>`
  - 搭铁点 `ground:<groundId>`
- `ElectricalEndpoint.kind` 直接复用 `CircuitEndpointKind`，不再由各视图各写一套字符串。

## 3. 绑定关系

`EndpointBinding` 字段：

- `kind`：`pin-device-port` / `pin-fuse` / `pin-ground` / `fuse-device-port` / `ground-device-port`
- `fromKey / fromKind`、`toKey / toKind`
- `status`：`bound` / `dangling`
- `reason`：`missing-device` / `missing-port` / `missing-fuse` / `missing-ground`
- `detail`：可读说明，直接可用于检查提示

`buildEndpointBindings({ harness, power, devices })` 覆盖：

- 孔位 → 器件端口（含器件不存在 / 端口不存在两类悬空）
- 孔位 → 保险丝 IN/OUT
- 孔位 → 搭铁点
- 保险丝器件端口 → 电源页保险丝 IN/OUT
- 搭铁器件主端口 → 电源页接地点

`ElectricalModel` 新增：

- `bindings: EndpointBinding[]`
- `internalLinks: CircuitInternalEdge[]`

并网规则仍保持原行为：器件 / 搭铁目标主数据不存在时不并网但保留 `dangling` 绑定；孔位悬空引用保留端点，交给 `deviceCircuit` 统一报「孔位绑定指向不存在的…」问题。

## 4. 器件内部导通

`buildDeviceInternalLinks(device)` 统一生成开关档位、继电器线圈/触点、保险丝 IN↔OUT、二极管 A→K 内部边，附带：

- `fromKey` / `toKey`（规范化端口 key）
- 原有 `from / to / kind / label / condition`

`deviceCircuit` 不再自己重复实现规则，直接消费 `ElectricalModel.internalLinks`。

## 5. 第一阶段已完成

- 统一端点 key 与 `CircuitEndpointKind`。
- 新增只读绑定派生 `buildEndpointBindings`，接入 `buildElectricalModel`。
- 内部导通规则从 `deviceCircuitParts` 抽到 `circuitBindings`，电气模型与器件原理图共用。
- 器件原理图消费绑定悬空状态，新增「孔位绑定指向不存在的器件端口 / 保险丝 / 接地点」检查。
- 测试：`ui/tests/circuitBindings.test.ts` 3 项 + `deviceCircuit.test.ts` 23 项，`vue-tsc`、`vite build` 通过。

## 6. 物理导线端点扩展（第二阶段已完成）

### 6.1 存储格式：延续 `from_node / to_node` 前缀约定，不新增数据库列

物理导线仍然只存 `fromConnector / fromPin / fromNode`（终点同理），一个端点只有一个落点：

- 接插件孔位：`fromConnector + fromPin`（不变）。
- 并接点：`fromNode = <节点 id>`（裸 id，不变）。
- 搭铁点：`fromNode = gnd:<接地点 id>`（沿用 §48 约定）。
- 器件功能端口：`fromNode = port:<器件 id>:<端口 id>`（新增，如蓄电池 `port:d-bat:B+`）。
- 保险丝端子：`fromNode = fuse:<保险丝 id>:IN|OUT`（新增，直接压在保险丝 / 配电盒端子上）。

因此 SQLite schema 仍为 v2，无需升库迁移；旧数据零改动。前端写回时外部端点整串落到 `fromNode / toNode`，不重复套 `node:` 前缀。

### 6.2 校验与统计

- Rust `junction::WireEnd` 新增 `device_port()` / `fuse_terminal()` / `external_endpoint_label()`；`has_external_prefix` 统一识别 `gnd:` / `port:` / `fuse:`，并接点判断只认裸 id。
- `wire_end_problems` / `wire_stats` / `wire_problems` 增加 `devices` 与 `fuses` 入参：
  - `port:` 校验格式、器件存在、端口在该器件 `functional.ports` 中存在；
  - `fuse:` 校验格式（必须 `IN` 或 `OUT`）、保险丝存在；
  - 悬空统计与保存硬校验同口径；搭铁点校验保持原样。
- 命令层 `collect_wire_doc` 加载 `power` 与 `devices` 统一传入统计与保存校验；并接点换号只改裸 id 端点，不碰外部前缀端点。

### 6.3 电气模型与前端消费

- `electricalModel.ts` 的物理导线端点归一化：`gnd:` → `ground:<id>`、`port:` → `port:<device>:<port>`、`fuse:` → `fuse:<id>:<IN|OUT>`、裸 id → `splice:<id>`，与绑定层 key 完全一致；物理导线直接落器件端口 / 保险丝端子时可直接与绑定后的网络并网。
- `harnessWire.ts` 新增 `portEndpointKey / fuseEndpointKey / isExternalEndpoint / externalEndpointLabel`；导线端点下拉新增「器件端口」「保险丝端子」两组（接插件 / 并接点 / 搭铁点之后）；二级菜单第一列给前缀、第二列给去掉前缀的 id / `device:port`；失效标签区分搭铁点 / 器件端口 / 保险丝端子。
- `WireView.vue` 加载 `listDevices()` 并把 `devices` 与 `power.fuses` 传给 `useWireEndpoints`；`WireTable` 的并接点记号不再把外部端点算成并接点。
- 图纸读取侧同步：`schematicBoard.ts` 能把 `gnd:` / `fuse:` / `port:` 端点映射到搭铁节点 / 保险丝节点 / 器件节点端口行（直接落端口的器件即使已挂接插件也补独立器件卡片）；接线图 `schematic.rs`、器件视图 `device_view.rs`、快照差异 `snapshot_diff.rs`、前端 `pinTable / schematicModel / schematicSearch / drawingConsistency / harnessCheck` 均改用统一外部端点文案，不再把外部端点误报成“并接点不存在”。

### 6.4 测试与验证

- Rust：`junction_tests.rs` 新增器件端口 / 保险丝端子读取、缺失与格式错误、并接点计数用例；`harness_tests.rs` 新增 `wire_stats_accepts_device_port_and_fuse_terminal`；`cargo test -p carre-core --lib` 定向用例通过。
- 前端：`harnessWire.test.ts` 新增 3 项（前缀与路径、候选分组与二级菜单、悬空与失效标签）；`circuitBindings.test.ts` 新增物理导线外部端点并网用例；`schematicBoard.test.ts` 新增外部端点上板用例；`vue-tsc --noEmit` 通过。

## 7. 接插件配对与中间接插件显式化（第三阶段已完成）

### 7.1 用途与配对关系：全部从现有字段派生，不新增落盘字段

- **用途（`ConnectorPurpose`）**：不新增数据库列，按既有字段派生：
  - `deviceId` 非空 → **器件端**；
  - `deviceId` 为空且 `mate` 非空 → **中间对接**（两条线束之间不挂器件的对插件）；
  - 其余为空 → **未挂器件**（悬空端）。
  - Rust `harness::mates::MateEntry::purpose()` 与前端 `ui/harnessMate.ts` 的 `connectorPurpose(row)` 同口径，UI 显示「器件端 / 中间对接 / 未挂器件」。
- **配对关系收成一对一对**：
  - Rust `mate_pairs(&MateCatalog)` 把互指的两行收成 `MatePair { a, b, state, inline }`，只输出一次，按两端 key 排序；单向 / 悬空 / 自指保留，`inline` 仅当状态 `Ok` 且双方 `device_id` 均为空。
  - 前端 `connectorPairs(rows)` 按 `mate` 目标 key（`<harnessId>/<connectorId>`）解析，互指只输出一次；`missing / self` 输出 `b = null`；`pinMap` 取 A 端非空值，否则取 B 端。
  - `ConnectionPanel.vue` 只展示与本束有关的配对（`pair.a.harnessId === 当前线束 || pair.b?.harnessId === 当前线束`），避免把其他线束的中间对接混进当前束计数。

### 7.2 孔号映射校验增强

- `pin_map_issue_with_mate(pin_map, cavities, mate_cavities)`：本端 `from` 按本端孔数校验，目标 `to` 按对方孔数校验；对方孔数未知时退回按本端孔数校验。`pin_map_issue` 保持原签名与原提示，已有调用方不变。
- 新增「两个孔都映射到对方同一个孔」的重复目标校验。
- 新增 `pin_map_symmetry_issue(a_map, b_map)`：两端都填映射时检查反向一致（如 A 端 `1-2` 必须对应 B 端 `2-1`），不一致直接报「孔号映射对不上…」。
- `mate_problems` 接入以上校验，保留原有角色同向提醒。

### 7.3 前端显式化与器件侧多接插件分组

- **连接分区（`ConnectionPanel.vue`）**：
  - 接插件表新增「用途」列，显示当前草稿或已保存行派生出的用途标签。
  - 孔号映射由只读文本改为可就地编辑的 `el-input`（占位 `如 1-2,2-1`），改动走原草稿 `markDirty`；头部计数增加「N 对 / N 对中间对接」。
  - 保存仍沿用原连接文档保存流程，不新增 API / schema 字段；修改用途与映射的提示统一标注「按已保存数据计算」。
- **器件面板（`DevicePanel.vue`）**：
  - 每个器件的接插件按线束（`groupConnectors`）分组展示，标题显示「N 个插头 · 跨 N 条线束」，解决一个器件跨多条线束挂多个接插件时混在一起的问题。
  - 单独新增「中间对接」分组：列出 `A ↔ B`、两端线束与孔号映射，并把这两端从「未挂器件」中剔除。器件视角是跨线束的，传入的是**全量配对**；只有本束表头计数按当前线束过滤。
  - 「没挂器件」更名为「未挂器件」，仅保留悬空端 / 失效引用，并提示「中间对接已单独成组」。

### 7.4 测试与验证

- Rust：`harness::mates::tests` 18 项全部通过（含新增用途、互指/单向/悬空/自指配对、对方孔数/重复目标、映射对称冲突）；`cargo test -p carre-core --lib -- --test-threads=1` 全量 638 项通过。
- 前端：`harnessMate.test.ts` 增至 12 项（新增用途与中间对接 3 项），`deviceList.test.ts` 5 项、`androidUiGuard.test.ts` 10 项通过；`npx vue-tsc --noEmit` 与 `npx vite build` 通过。
- 说明：云主机缺少 GTK `gdk-3.0`，`carre-tauri` 命令层无法在此编译；本阶段未改 Rust 命令层与 API。

## 8. 逻辑导线的物理实现路径推导（第四阶段已完成）

### 8.1 纯函数模块 `ui/src/ui/logicalWirePath.ts`

不新增后端命令、API 或数据库字段：由前端读取已保存的器件、全部线束、物理导线与电源主数据，构建只读物理图并推导每条显式逻辑导线的实际经过路径。

- **图节点**
  - 器件端口 / 保险丝端子 / 搭铁点：沿用统一 key（`port:<device>:<port>` / `fuse:<id>:IN|OUT` / `ground:<id>`）。
  - 接插件孔位与并接点：按线束限定（`pin|<harnessId>|<connectorId>|<pin>` / `splice|<harnessId>|<spliceId>`）。原因是接插件 id 只在单条线束内唯一，跨线束推导必须带线束，不能直接复用不带线束的 `pin:` key。
- **图的边**
  - `buildEndpointBindings` 的 `bound` 绑定：孔位 ↔ 器件端口 / 保险丝 / 搭铁；`dangling` 不建边。
  - 物理导线：端点规则与 `electricalModel.ts` 一致，支持接插件孔位、并接点、`gnd:` 搭铁点、`port:` 器件端口、`fuse:` 保险丝端子（含直接落在器件端口 / 保险丝端子上的导线）。
  - 接插件配对：`mate` 为 `<harnessId>/<connectorId>`；孔号映射优先（两端 `pinMap` 按「本端孔 → 对方孔」解析并双向建边），没有显式映射的孔按同信号名的「已用」孔匹配；单向只填一头按物理插合处理，反向也可推导；悬空 / 自指 / 指向不存在接插件不建边。
  - 不沿器件内部导通边（开关档位 / 继电器 / 二极管 / 保险丝内部通路）继续展开：逻辑导线本身端点就是器件功能端口，跨器件内部属于另一条逻辑连接或器件原理图范围。
- **搜索**
  - 无向图 BFS，取最短路径；同端子多导线 / 一个器件端口绑多个孔 / 并接点多分支都按连通关系处理。
  - 只有图搜索成功才输出完整 `steps`；否则按原因给出状态和 `notes`。
- **状态**
  - `complete`：物理贯通；`steps` 按方向包含端口、孔位、导线、并接点、配对、保险丝、搭铁；`wireCount / spliceCount / mateCount / harnessIds` 由路径统计。
  - `partial`：起点与终点各自都有物理边，但不在同一物理连通分量（缺导线 / 并接点，或配对孔号映射 / 信号名没对上）。
  - `logical`：至少一端没有绑定任何物理孔位 / 保险丝 / 搭铁点，也没有物理导线直落端口；或端口不存在 / 同一端口 / 端点未选完。

### 8.2 界面接入（`LogicalWirePanel.vue` + `LogicalWireCard.vue`）

- `LogicalWirePanel` 加载时并行读取 `listHarness`、`loadHarness`、`harnessWires`、`harnessPower`。主数据（器件 / 显式逻辑导线）照常显示；物理侧任一来源读取失败（线束列表、任一束、电源主数据）时整张物理图置空，不拿残缺图硬推「完整 / 仅逻辑连接」结论；草稿里的逻辑导线改动（新增 / 改端点）实时重新推导路径。
- 每张 `LogicalWireCard` 底部显示「物理实现路径」：
  - 汇总：`物理贯通 · N 根导线 · N 个并接点 · N 对配对 · 跨 N 条线束` / `物理图不连通` / `仅逻辑连接`。
  - 链路：`端口 → 孔位 → 导线 → 并接点 → … → 配对 A ↔ B → … → 端口`，按节点类型着色（导线 / 配对单独区分，长标签自动换行）。
  - 未贯通时逐条显示 `notes`，说明哪一端没绑物理孔位或物理图哪里不连通。
- 显示的是**已保存**的物理数据；线束配对 / 导线草稿未保存时，路径不会提前变化，与连接分区页「按已保存数据」的口径一致。

### 8.3 测试与验证

- 新增 `ui/tests/logicalWirePath.test.ts` 7 项：完整跨线束路径（含导线 / 并接点 / 孔号映射 / 单向配对反向）、信号名兜底、物理不连通、仅逻辑连接、物理导线直落器件端口、保险丝端子绑定、批量顺序与空行。
- `wireModule.test.ts` 9 项、`androidUiGuard.test.ts` 10 项通过；`vue-tsc --noEmit` 与 `vite build` 通过。

## 9. 图纸投影（第五阶段已完成）

不新增后端命令、API 或落盘字段；只在前端接线图读取链路里叠加只读投影，线束图保持纯物理。

### 9.1 纯函数模块 `ui/src/ui/schematicProjection.ts`

- 输入：当前接插件所属线束、当前孔位表、器件、电源主数据、显式逻辑导线与第四阶段推导出的 `LogicalWirePath[]`。
- **孔位绑定标记**：每个孔位旁边标出绑定的器件端口 / 保险丝端子 / 搭铁点；引用失效时走悬空告警样式。`power` 没读出来时跳过保险丝 / 搭铁绑定，不误报失效。
- **逻辑导线关联**：完整路径按 `steps` 里的当前线束 + 当前接插件孔位归到对应孔位；`partial / logical` 路径虽无完整 `steps`，但端点端口若绑在当前孔位上也归到该孔位并保留未贯通原因，方便直接看到「缺哪一段」。
- 缺路径的导线不强行显示，避免把数据读取失败当成「仅逻辑连接」。

### 9.2 接线图渲染

- `SchematicWireRow` / `SchematicExtrasSvg` 在孔位行左侧信号列旁画逻辑关联小标（`ECU.A1` / `F01 OUT` / `G1` / `L01`，多个用 `+N` 收口），完整说明放 SVG `<title>`；`SchematicTerminalViewSvg` 在对应孔位右上角画同色圆点，悬停同样带详情。
- `SchematicProjectionSvg` 在接线表下方画「逻辑投影」区：每条相关逻辑导线一张卡，含编号、两端端口、状态胶囊与物理路径 chips；未贯通卡片保留 `notes`。`buildSchematicSheet` 把该区纳入图纸高度与标题栏顺延计算，因此画布、导出 SVG / PNG 都包含投影。
- 右侧检查器选中导线或孔位时新增「逻辑关联」区，列出孔位绑定与经过该孔位的逻辑导线及路径 / 原因。
- `SchematicView` 的接线图视图单独异步加载投影所需数据（器件 / 电源 / 显式逻辑导线 / 全部线束与物理导线）；任一读取失败只关闭路径投影，主接线图照常显示，不按残缺物理图输出结论。

### 9.3 测试与验证

- 新增 `ui/tests/schematicProjection.test.ts` 6 项：完整路径与孔位绑定标记、终点接插件反向投影、未贯通逻辑导线按端点绑定投影、失效保险丝告警、电源主数据缺失不误报、端口 id 带冒号与多绑定 `+N`。
- `schematicSheet.test.ts` 新增逻辑投影区几何与标题栏顺延用例；`schematicView.test.ts` 新增接线图投影 + 检查器链接、备用孔检查器路径卡、线束列表读取失败不误报「仅逻辑连接」用例。
- 定向 `vitest` 133 项通过（`schematicProjection` / `schematicSheet` / `schematicView` / `schematic` / `schematicDark` / `androidUiGuard` / `schematicPageExport` / `logicalWirePath` / `logicalWireViews` / `harnessWire` / `pinTable` / `functionalSchematicView`）；`npx vue-tsc --noEmit`、`npx vite build` 通过。
- 读取失败保护：投影主数据（器件）读取失败时整块投影关闭；电源 / 逻辑导线 / 线束列表读取失败时只保留已确认的孔位绑定，不把保险丝 / 搭铁误报成悬空，也不输出残缺路径结论。
- 审计修复：端口 id 带冒号时改用 `parseDevicePortKey` 完整解析（避免标签被截断）；多绑定 + 逻辑同存时小标补 `+N`；导线行 / 备用孔描述列在有小标时收窄，避免文字伸到小标下；备用 / 空置 / 悬空孔的检查器补齐逻辑路径卡与未贯通原因；逻辑导线为空时跳过加载全部线束物理图。

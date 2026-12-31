# MCP 接入

AutoKit 作为 **MCP Server**：默认只读，外部 AI 客户端可以查询线束、导线、器件、电源分配与接地、
节点、标准件编号解析/标准件与接插件库/标准符号库/代号册、接插件在线补全（DJ / AMP）与 Windows 专属数据模板/数据页。用户可以在「设置 → MCP 接入」
手动开启**受控写入（第一、二、三批）**：先预览变更计划、再提交，并支持变更集撤销；不提供 SQL 或脚本执行。

## 架构

| 层 | 位置 | 职责 |
|---|---|---|
| 共享 MCP 服务 | `crates/carre-mcp/` | 工具清单与 schema、平台过滤、只读查询 DTO、受控写入计划/变更集、MCP 调用日志、JSON-RPC 分发、stdio 与 HTTP |
| 领域读取 | `crates/carre-core/` | 既有 `harness` / `catalog` / `connector_library` / `terminal` / `harness_code` / `connector_code` / `page` / `template` 读取接口 |
| Windows 入口 | `autokit-mcp`（`crates/carre-mcp/src/bin/autokit-mcp.rs`） | 独立 stdio 进程；由 MCP 客户端直接拉起；也可在应用内开启局域网 HTTP 服务 |
| Android 入口 | `crates/carre-tauri/src/commands/mcp.rs` | 应用内 `0.0.0.0:<固定端口>` HTTP（Streamable HTTP 的 JSON 响应子集），同时提供本机与局域网地址 |
| 设置页 | `ui/src/components/settings/McpPane.vue` 等 | 「设置 → MCP 接入」页签：状态、接入配置、能力清单、自检诊断 |

MCP 层不提供 `invoke_command(name, args)` 透传；业务读取与受控写入全部复用 `carre-core`。
MCP 层直接读写的只有 `<数据根>/carre/config/mcp/settings.json`（写入开关、固定端口与访问 Token）、`changes.json`（变更记录）以及应用日志目录下的 MCP 调用日志；线束等业务数据全部经由 `carre-core` 接口读写。
core 类型多数没有 `Serialize`，由 `carre-mcp` 手工映射成稳定的 camelCase JSON。

## 只读保障

- 默认 `allowWrites=false`：`write` 分组工具不出现在 `tools/list`，直接调用返回
  `CAPABILITY_UNAVAILABLE`。开关保存在 `<数据根>/carre/config/mcp/settings.json`，应用内服务与
  Windows `autokit-mcp.exe` 读同一个文件。写入还要求本机注册状态有效（与业务命令的只读闸门一致），
  未注册或注册码无效时即使开关文件为 `true` 也按只读处理。
- 只读工具及 `plan_*`、`list_change_sets` 标注 `readOnlyHint: true`；真正写数据的
  `apply_change_plan`、`undo_change_set` 标注 `readOnlyHint: false`、`destructiveHint: true`；
  `write` 分组工具 `idempotentHint: false`。
- 每次数据工具调用前执行 `carre_core::db::check_ready_readonly()`：用 `SQLITE_OPEN_READ_ONLY`
  检查 `user_version` 与一次性导入标记（`legacy_imported` 等）。任何一项不满足直接返回
  `DATA_NOT_READY`，不会建库、建表、升级 schema 或触发旧 JSON 导入。
- 数据页 / 模板工具只调 `list_templates` / `load_template` / `list_pages` / `load_page`，
  不调会补 ID / 回写页面的界面辅助函数。
- 不暴露 raw SQL、shell、任意文件路径、附件二进制、脚本 / CATIA 宏执行；CATIA / Python /
  打印等桌面集成暂不暴露。

## 平台差异

- 双端通用：线束项目、接插件与孔位、导线查询与单线详情、BOM、器件、电源分配与接地分配、
  逻辑导线、节点与走向、线束校验、标准件目录与编号解析、接插件库（含 DJ / AMP 在线补全）、标准符号库（内置 + 自定义只读）、
  三类代号册。
- Windows 专属：数据模板与数据页只读工具（`list_templates`、`get_template`、`list_pages`、
  `get_page`、`list_page_entries`、`get_page_entry`）。
- Android 的 `tools/list` 不返回上述工具；直接调用返回 `CAPABILITY_UNAVAILABLE`。

## Windows 接入（stdio）

`scripts/build.ps1` 会先构建 `autokit-mcp.exe`，复制成带目标三元组后缀的 sidecar 到
`crates/carre-tauri/binaries/`，再由 Tauri `externalBin` 打进安装包（装好后与 `AutoKit.exe`
同目录）。客户端配置示例（设置页可直接复制）：

```json
{
  "mcpServers": {
    "autokit": {
      "command": "C:\\Program Files\\AutoKit\\autokit-mcp.exe",
      "args": ["--data-root", "C:\\Users\\you\\AppData\\Roaming\\com.carre.toolbox\\data"]
    }
  }
}
```

- 未传 `--data-root` 时按以下顺序解析数据根：`--data-root` → `%APPDATA%\com.carre.toolbox\bootstrap.json`
  的 `dataRoot` → `CARRE_HOME` / 可执行文件自动探测。
- 默认模式下 stdout **只输出 JSON-RPC**（每行一条紧凑 JSON）；日志走 stderr。
- `autokit-mcp --doctor [--data-root <DIR>]` 输出诊断 JSON；数据库未就绪退出码为 1。
- `autokit-mcp --version` / `--help`。

## HTTP 接入（Android 应用内 / Windows 可选局域网服务）

- 设置 → MCP 接入 → 启用服务：绑定 `0.0.0.0:<固定端口>`，默认端口 `17890`，并生成 Bearer Token。
  端口与 Token 持久化在 `<数据根>/carre/config/mcp/settings.json`：重启应用、停止再启用服务都不会变化，
  只有点击「重新生成」才会更换对应端口或 Token。默认端口被其他程序占用时启动会报错，不会自动漂移，
  由用户点击「重新生成」显式换端口。
  同一设备可用 `http://127.0.0.1:<port>/mcp`（本机地址），同一 Wi-Fi / 以太网内的其他设备
  可用 `http://<本机局域网 IPv4>:<port>/mcp`（局域网地址，页面显示并支持复制；局域网 IP 随网络环境变化）。
- 请求：`POST /mcp`，`Authorization: Bearer <token>`，`Content-Type: application/json`；
  请求返回 `200 application/json`，通知返回 `202 Accepted`。
- 存在 `Origin` 头时只允许 `localhost` / `127.0.0.1` / `[::1]` / `tauri.localhost` / `null`，
  其他来源返回 403；Token 错误返回 401；GET 等非 POST 返回 405。原生 MCP 客户端通常不带 Origin。
- Token 可在页面重新生成（旧 Token 立即失效）和复制；窄屏下 Token 显示自动省略，复制始终为完整值。
- Android 17+ 首次开放局域网服务时会申请系统「附近的设备」本地网络权限，拒绝后无法启用；
  Windows 首次开启时如弹出防火墙提示，需要允许专用网络访问。局域网内调用方需能访问设备 IP 与固定端口。
- 服务只在本应用进程内有效，退出应用后停止，下次启动默认关闭。桌面端仍默认推荐 stdio 方式，
  局域网 HTTP 为可选能力；Android 设置页同时展示本机地址、局域网地址和可复制的 HTTP 客户端配置。

## 写入后界面刷新

MCP 每次成功提交或撤销都会原子写入变更通知 `<数据根>/carre/config/mcp/last_change.json`，内含递增序号与最近一段事件队列（范围、项目、线束、变更集摘要），宿主按序号逐条消费，短时间连续提交多个范围也不会漏。AutoKit 宿主发现变化后刷新接插件库等内存缓存，并向界面广播 `carre:mcp-changed`：当前已打开的接插件库 / 器件 / 电源接地 / 线束 / 节点 / 导线（含显式逻辑导线）/ 图纸 / 符号库 / 反查页会自动重读，代号册模块缓存也会失效重载；当前页有未保存草稿时只更新列表并提示，不覆盖草稿。

## 受控写入（第一批 + 第二批 + 第三批）

开启写入后共有 34 个工具（`write` 分组）：

| 工具 | 作用 |
|---|---|
| `plan_create_harness` | 在已有项目下新建线束，校验线束号唯一；不传 `code` 时自动生成不重复的 `HX-xxxx` |
| `plan_update_harness` | 修改线束号 / 名称 / 备注（只改传入字段） |
| `plan_add_tree_node` | 在指定父节点下新增分支点 / 过孔 / 固定点，并原子新增父分支段（需要已有父节点；空走向树需先在界面铺一版结构） |
| `plan_update_tree_node` | 修改节点名称 / 备注 |
| `plan_update_tree_segment` | 修改分支段长度、长度来源、方向、包扎方式（不自动改写已有导线长度；界面会提示按走向计算的导线过期） |
| `plan_create_connector` | 新增接插件并按孔数初始化孔位表（标准配置、1..N 号空置孔）；`code` 留空按线束代号生成两位序号，编号查重；校验器件、图页格式 |
| `plan_update_connector` | 修改接插件编号 / 名称 / 型号 / 角色 / 孔数 / 所属器件 / 备注 / 图页；改孔数同步扩缩孔位表，缩孔裁到有内容或导线引用的孔时拒绝 |
| `plan_add_pin` | 在已有孔数范围内新增孔位并填字段；接插件还没有孔位表时先按孔数初始化整表；孔号必须在 `1..cavities` 且该孔尚不存在 |
| `plan_update_pin` | 修改孔位字段（状态仅限 已用 / 空置 / 预留）；线径按 mm² 转内部百分之一存储，描述改动记为「手动」，校验保险丝 / 接地 / 器件端口引用 |
| `plan_create_wire` | 新增导线（线号留空自动生成 `W0001`）；端点支持接插件孔或节点 / 外部端点（并接点、`gnd:` 搭铁、`port:` 器件端口、`fuse:` 保险丝端子）；自动补 `w-xxxx` id |
| `plan_update_wire` | 修改导线字段；端点仍遵循单落点约束（接插件孔切到节点时需把接插件字段传 `null` 清空）；线径、长度、长度来源、经过分支段、线号、颜色、线组、备注均可改 |
| `plan_create_device` | 新增器件（id / 位号可自动生成）；校验功能定义、位号重复、symbolId 存在性，以及器件绑定 / 上游端口 / 逻辑导线不引入新问题 |
| `plan_update_device` | 修改器件字段（只改传入字段，functional 整体覆盖）；同样校验位号、符号引用，且改 / 删功能端口时检查物理导线 `port:` 端点不会悬空 |
| `plan_delete_device` | 删除器件；仍被接插件、孔位、导线端点、逻辑导线或电源上游端口引用时拒绝 |
| `plan_save_fuse` | 新增或修改保险丝（`fuseId` 留空新增、传已有 id 修改）；校验电源问题、绑定、上游端口与删除阻断 |
| `plan_delete_fuse` | 删除保险丝；仍被器件绑定、孔位或物理导线 `fuse:` 端点引用时拒绝 |
| `plan_save_ground` | 新增或修改接地点（`groundId` 留空新增、传已有 id 修改） |
| `plan_delete_ground` | 删除接地点；仍被器件绑定、孔位或物理导线 `gnd:` 端点引用时拒绝 |
| `plan_save_box` | 新增或修改配电盒（`boxId` 留空新增、传已有 id 修改）；`feeds` 整体替换，校验槽位与上游端口 |
| `plan_delete_box` | 删除配电盒；仍被器件绑定、保险丝引用或产生电源问题时拒绝 |
| `plan_save_code_book` | 新增或修改代号册（`terminal` / `harness` / `connector`）；不传 id 新建，传已有 id 整体替换条目并更新名称 / 备注；按核心规则去重；缺代号的条目跳过并在 warnings 提示，整册没有有效条目时拒绝 |
| `plan_delete_code_book` | 删除代号册；当前正在使用的册不能删 |
| `plan_set_current_code_book` | 切换当前代号册（按三类分别切换） |
| `plan_save_symbol` | 新增或修改自定义符号（不传 id 自动生成；传内置 id 创建 / 更新覆盖记录）；内存中完成规范化、校验与图元检查，至少 1 个图元 |
| `plan_delete_symbol` | 删除自定义符号 / 覆盖记录（内置符号本身不可删）；仍有器件引用该符号时在 warnings 提示会回退为按功能 / 类别自动匹配 |
| `plan_save_housing` | 新增或修改护套（件号大小写不敏感匹配；已存在按补丁更新）；只接受护套字段 `cavities`（必填 >0）、`gender`、`sealing`；拒绝其它类别字段和用本工具修改非护套件号 |
| `plan_save_terminal` | 新增或修改端子；只接受 `gender`、`wireMin`（必填 >0）、`wireMax`、`ratedCurrentMa`、`fits`；拒绝护套 / 防水栓 / 盲堵专属字段 |
| `plan_save_seal` | 新增或修改防水栓；只接受 `wireMin`（必填 >0）、`wireMax`、`fits`；拒绝孔数、公母、额定电流、防护等级 |
| `plan_save_plug` | 新增或修改盲堵；只接受 `fits`（按分组 + 系列适配护套）；拒绝孔数、线径、电流、防护等级 |
| `plan_save_other_connector_part` | 新增或修改「其它」类别接插件库条目；只接受公共字段 `code`、`name`、`group`、`series`、`remark`，不启用专属规格字段 |
| `plan_delete_connector_part` | 删除接插件库中的指定件号；仍有接插件型号引用时在 warnings 提示断引用与物料清单影响 |
| `apply_change_plan` | 提交计划：锁内重读、比对内容指纹防过期、重新校验、保存并记录变更集 |
| `list_change_sets` | 列出最近 MCP 变更记录（可按项目/线束筛选），含提交时的 `result` 修改结果与 `diff` 差异 |
| `undo_change_set` | 撤销变更集：校验当前数据仍是写入后状态，冲突时拒绝覆盖（需按变更栈从新到旧撤销） |

`plan_*` 只返回内存计划（10 分钟过期），包含 `diff`、校验结果、导线统计/完成度/BOM 影响，预览阶段不落盘；
有阻塞错误时返回 `VALIDATION_FAILED`，不生成可提交计划。第二批写入在内存中同时改 `meta + 孔位 + 导线`，
预览与提交使用同一套内容指纹（`Harness::fingerprint_with`），提交通过 `save` / `save_pins` / `save_wires`
分别落盘后再以磁盘重读指纹登记变更集。校验口径与界面保存一致：只拦本次新增问题（导线端点 / 线号 / 长度来源、
保险丝与接地点引用、器件端口绑定、物理导线 `port:` / `fuse:` / `gnd:` 端点、孔位裁切、图页格式、经过分支段存在性），既有历史问题保留为 warnings / impact；按稳定问题 key 比较，只改位号 / 编号不会把旧问题误判为新增。
提交成功后复用整束历史快照，撤销会整束恢复 meta、孔位与导线；同一线束有后续变更时，跨变更撤销会被 `UNDO_CONFLICT` 拒绝。
第三批（器件 / 电源分配与接地 / 代号册 / 符号库 / 接插件库）不按线束存储，使用对象级写入前 / 后快照登记撤销：
`ChangeRecord` 增加 `scope`（`device` / `power` / `codebook` / `symbol` / `connector_library`）、`target`、`before`、`after` 字段（旧记录缺省为空）；
撤销时先校验当前对象仍等于 `after` 再恢复 `before`，对象在写入后又被修改会返回 `UNDO_CONFLICT`；器件 / 电源数组按原索引原位恢复，更新对象不会挪到列表末尾。
器件 / 电源与既有界面共用项目文件并保留全部校验；代号册、符号库、接插件库是应用级数据，计划中 `projectId` 为空，不出现在按项目筛选的变更列表里。
标准件目录是应用内置只读数据源，不开放写入。
变更记录持久化在 `<数据根>/carre/config/mcp/changes.json`（最多保留 200 条；`result` / `diff` / 第三批快照字段对旧记录可缺省）。
Windows 独立进程直接通过 `carre-core` 的 SQLite 事务写入；若 AutoKit 界面同时打开，
写入完成后需刷新界面。同一数据根建议只运行一个执行写入的 MCP 进程（计划缓存和变更记录按进程写入）。
开关与变更记录位于 `carre/config/`，会随整库备份一起保留；它们是本机配置，不参与双端同步。

### MCP 调用日志

- 每次 MCP 工具调用（只读 / 写入 / `plan_*` / 失败调用）都会写入应用日志
  `<数据根>/carre/logs/app-YYYY-MM-DD.log`，与设置页「最近日志」读取的是同一目录。
- 行格式：`[HH:MM:SS.mmm] INFO  [MCP] tool=<工具名> ok=true project=<项目> harness=<线束> durationMs=<耗时> args=<参数摘要> outcome=<结果摘要>`；
  失败调用为 `WARN` 且 `ok=false outcome=errorCode=... message=...`。
- 写入类调用的 `outcome` 包含 `status` / `planId` / `changeSetId` / `summary` / `result` / `diff`（影响只记 `impactCounts`），
  提交后可以直接在日志里核对修改结果；`list_change_sets` 也会返回同样的 `result` 与 `diff`。
- `args` / `outcome` 会做单行化、长度截断；`token` / `secret` / `password` / `authorization` / `apiKey` 等字段一律打码为 `***`，不写入访问令牌。
- 日志写入失败不影响工具返回。

## 工具清单

| 分组 | 工具 |
|---|---|
| 线束项目 | `get_server_info`、`list_projects`、`get_project_summary`、`list_harnesses`、`get_harness_overview`、`check_harness` |
| 接插件与导线 | `list_connectors`、`list_pins`、`list_wires`（导线查询）、`get_wire_detail`、`get_wire_bom` |
| 器件与电源 | `list_devices`、`get_device_detail`、`list_logical_wires`、`get_power_summary`、`get_power_allocation`（电源分配）、`get_ground_allocation`（接地分配） |
| 节点与走向 | `list_nodes`、`get_node_detail` |
接插件库写入的 `wireMin` / `wireMax` 与全项目导线字段一致，均为 mm²×100 的整数（如 0.35 mm² 传 35）；`ratedCurrentMa` 单位为 mA。查询 `search_connector_parts` 的每条结果输出公共字段 `code` / `name` / `kind` / `group` / `series` / `remark`、按类别生成的 `spec` 对象（护套：`cavities` / `gender` / `sealing`；端子：`gender` / `wireMin` / `wireMax` / `wireMinMm2` / `wireMaxMm2` / `ratedCurrentMa` / `fits`；防水栓：`wireMin` / `wireMax` / `wireMinMm2` / `wireMaxMm2` / `fits`；盲堵：`fits`；其它：`{}`），以及该条目按类别校验的问题列表 `issues`（旧库中跨类别残留字段按类别忽略，不参与校验）。
| 标准件、接插件库、符号库与代号册 | `search_standard_parts`、`lookup_standard_part`（标准件编号查询）、`search_connector_parts`、`list_symbols`、`get_symbol`、`list_code_books`、`get_code_book` |
| 接插件在线补全（只读） | `lookup_dj_connector_part`（DJ / 中线网）、`lookup_amp_connector_part`（AMP / TE） |
| 工具模板与数据页（Windows） | `list_templates`、`get_template`、`list_pages`、`get_page`、`list_page_entries`、`get_page_entry` |
| 受控写入（默认关闭） | `plan_create_harness`、`plan_update_harness`、`plan_add_tree_node`、`plan_update_tree_node`、`plan_update_tree_segment`、`plan_create_connector`、`plan_update_connector`、`plan_add_pin`、`plan_update_pin`、`plan_create_wire`、`plan_update_wire`、`plan_create_device`、`plan_update_device`、`plan_delete_device`、`plan_save_fuse`、`plan_delete_fuse`、`plan_save_ground`、`plan_delete_ground`、`plan_save_box`、`plan_delete_box`、`plan_save_code_book`、`plan_delete_code_book`、`plan_set_current_code_book`、`plan_save_symbol`、`plan_delete_symbol`、`plan_save_housing`、`plan_save_terminal`、`plan_save_seal`、`plan_save_plug`、`plan_save_other_connector_part`、`plan_delete_connector_part`、`apply_change_plan`、`list_change_sets`、`undo_change_set` |


### 接插件在线补全（只读）

- `lookup_dj_connector_part`：查询中线网公开接口 `get_search_data`，`keyword` 先用 AES-128-CBC + Base64 加密再请求；
  `mode=exact`（默认）按 `标准型号` 完全一致过滤，最多串行翻 3 页；`mode=fuzzy` 返回候选（每页固定 10 条，自动翻页到 `limit`）。
  只读取 `view_type=1` 的数据库资料，忽略供应商报价；`count` 是含供应商报价的接口合计条数，会随结果返回说明。
- `lookup_amp_connector_part`：按 TE / AMP 料号并行请求中文（`language=zh&limit=20`）和英文（`language=en&limit=1`）推荐接口，
  返回主产品 `item` 与最多 10 条相似产品 `similar`；只用英文响应配对参数英文名，英文请求失败不影响主查询；
  `related-products` 的对配 / 配套 / 关联接口已忽略，不发起请求。
- 两个工具共用浏览器 User-Agent 与 25 秒超时；映射到接插件库现有字段（件号、名称、类别、分组、系列、孔数、公母、防护等级、
  线径、额定电流等），**没有对应字段的内容统一写入 `remark`**（原厂其余字段、详情页、图片链接、文档、未映射参数等）。
  每条结果带 `suggestedTool`、`planArgs` 与 `issues`；补全保存仍走既有受控写入 `plan_save_housing` / `plan_save_terminal` /
  `plan_save_seal` / `plan_save_plug` / `plan_save_other_connector_part` → `apply_change_plan`，不会绕过预览与撤销。
- 上游 HTTP 非 200、DJ 返回 `status=0` 或响应不是 JSON 时返回 `UPSTREAM_ERROR`，错误信息包含 HTTP 状态码与响应原文（过长截断）。

列表类工具支持 `limit`（默认 100，最大 500）与 `offset`，返回 `{ total, offset, limit, hasMore, nextOffset, items }`。

补充查询口径：

- **标准件编号解析**：`lookup_standard_part`（以及 `search_standard_parts` 在 query 是单段编号/型号时附带的 `lookup`）
  复用 `carre-core` 的标准件规则：`catalog_code_of` 取目录最长前缀、`parse_code` 拆企业/特征/品种/规格/机械性能/表面处理/分型字段、
  `specs::attach_to` 挂规格明细与核对结果、`auto_diameter` 解析公称直径，并返回是否命中目录与命中的目录条目。
- **标准符号库**：`list_symbols` / `get_symbol` 合并内置符号（`ui/src/ui/symbolLibraryBuiltins.json`，GB/T 4728 / IEC 60617 / DIN 72552 摘编，前端与 core 共用同一份数据）
  和项目自定义符号（`symbol_library.json`），自定义同 id 覆盖内置；`get_symbol` 返回端子列表与 24×24 图形数据（内置为 SVG 片段，自定义为 template + elements）。符号库写入通过 `plan_save_symbol` / `plan_delete_symbol` 开放，只写自定义层；内置符号本身不可删除。
- **电源分配 / 接地**：`get_power_allocation` 按保险丝汇总下游孔位成员、负载合计（mA）、是否过载、上游链路与所属馈电/配电盒；
  `get_ground_allocation` 按搭铁点汇总压接孔位、按固定形式计算的容量与是否超限。两者均跨全部线束汇总，结果带 `barePower` / `bareGround`、`problems`、`notes`、`unreadable`。
- **导线查询**：`list_wires` 支持 `keyword`（线号/线色/备注/接插件编号名称/端点信号/节点/外部端点）、`connectorId`（id 或编号）、`nodeId`、`signal`、`color`、`lengthSource`；
  `get_wire_detail` 按 `wireId` 或 `wireNo` 返回单根导线、起终点解析（接插件与孔位信号/器件绑定、并接点/走向节点、搭铁/保险丝/器件端口外部端点）与经过分支段。
业务错误通过 MCP 工具结果 `isError: true` + `structuredContent.error: { code, message }` 返回；
错误码包括 `INVALID_ARGS`、`NOT_FOUND`、`CAPABILITY_UNAVAILABLE`、`DATA_NOT_READY`、`TOOL_NOT_FOUND`、`VALIDATION_FAILED`、`STALE_PLAN`、`PLAN_EXPIRED`、`UNDO_CONFLICT`、`UNDO_UNAVAILABLE`、`ALREADY_UNDONE`、`UPSTREAM_ERROR`、`INTERNAL_ERROR`。

## 资源

- `autokit://server/info`
- `autokit://projects`
- `autokit://projects/{projectId}/summary`

## 暂未开放

- 工艺附件 / 图纸属性 / 标准件目录的写入工具；
- 删除线束、删除接插件 / 孔位 / 导线、移动节点等影响面较大的结构操作，以及批量修改、组合多步计划；
- 写入后自动刷新已打开的 AutoKit 界面、同一数据根多进程并发写入协调；
- 项目级权限范围限制与 Windows / Android 独立工具组配置；
- CATIA / COM / Python / 打印等桌面集成工具组；
- 跨端 MCP 工具模板共享（Windows 工具模板当前只提供只读查询）。

## 排查

1. 设置页「自检与诊断」看数据根、数据库只读检查、MCP 程序 / 服务、工具数。
2. Windows：`autokit-mcp --doctor --data-root "<数据根>"`；确认 `autokit-mcp.exe` 与 `AutoKit.exe` 同目录。
3. 应用内 HTTP 服务：确认服务处于「运行中」且客户端 Token 未被重新生成；同设备用本机地址，跨设备用局域网地址。
   Android 检查「附近的设备」权限，Windows 检查防火墙是否放行专用网络；跨设备还需处于同一网段且路由器未开启 AP 隔离。
4. 数据库未就绪：先正常打开一次汽车工具箱完成初始化 / 迁移，再使用 MCP。

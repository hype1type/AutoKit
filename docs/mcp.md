# MCP 接入（第一版）

AutoKit 第一版作为**只读 MCP Server**：外部 AI 客户端可以查询线束、器件、电源、节点、
标准件/电器库/代号册与 Windows 专属数据模板/数据页，不能写入、删除、执行 SQL 或脚本。

## 架构

| 层 | 位置 | 职责 |
|---|---|---|
| 共享 MCP 服务 | `crates/carre-mcp/` | 工具清单与 schema、平台过滤、只读查询 DTO、JSON-RPC 分发、stdio 与 loopback HTTP |
| 领域读取 | `crates/carre-core/` | 既有 `harness` / `catalog` / `electric` / `terminal` / `harness_code` / `connector_code` / `page` / `template` 读取接口 |
| Windows 入口 | `autokit-mcp`（`crates/carre-mcp/src/bin/autokit-mcp.rs`） | 独立 stdio 进程；由 MCP 客户端直接拉起 |
| Android 入口 | `crates/carre-tauri/src/commands/mcp.rs` | 应用内 `127.0.0.1:<随机端口>` loopback HTTP（Streamable HTTP 的 JSON 响应子集） |
| 设置页 | `ui/src/components/settings/McpPane.vue` 等 | 「设置 → MCP 接入」页签：状态、接入配置、能力清单、自检诊断 |

MCP 层不直接访问 SQLite 或文件，也不提供 `invoke_command(name, args)` 透传；业务读取复用
`carre-core`。core 类型多数没有 `Serialize`，由 `carre-mcp` 手工映射成稳定的 camelCase JSON。

## 只读保障

- 所有工具标注 `readOnlyHint: true`、`destructiveHint: false`。
- 每次数据工具调用前执行 `carre_core::db::check_ready_readonly()`：用 `SQLITE_OPEN_READ_ONLY`
  检查 `user_version` 与一次性导入标记（`legacy_imported` 等）。任何一项不满足直接返回
  `DATA_NOT_READY`，不会建库、建表、升级 schema 或触发旧 JSON 导入。
- 数据页 / 模板工具只调 `list_templates` / `load_template` / `list_pages` / `load_page`，
  不调会补 ID / 回写页面的界面辅助函数。
- 不暴露 raw SQL、shell、任意文件路径、附件二进制、脚本 / CATIA 宏执行；CATIA / Python /
  打印等桌面集成第一版不暴露。

## 平台差异

- 双端通用：线束项目、接插件与孔位、导线、BOM、器件与电源、逻辑导线、节点与走向、
  线束校验、标准件目录、电器件库、三类代号册。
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

## Android 接入（本机 loopback HTTP）

- 设置 → MCP 接入 → 启用本机服务：绑定 `127.0.0.1:0`，随机端口；生成随机 Bearer Token。
- 请求：`POST http://127.0.0.1:<port>/mcp`，`Authorization: Bearer <token>`，
  `Content-Type: application/json`；请求返回 `200 application/json`，通知返回 `202 Accepted`。
- 存在 `Origin` 头时只允许 `localhost` / `127.0.0.1` / `[::1]` / `tauri.localhost` / `null`，
  其他来源返回 403；Token 错误返回 401；GET 等非 POST 返回 405。
- Token 可在页面重新生成（旧 Token 立即失效）和复制；服务只在本应用进程内有效，
  退出应用后停止，下次启动默认关闭。不申请局域网权限，不监听 `0.0.0.0`。

## 工具清单

| 分组 | 工具 |
|---|---|
| 线束项目 | `get_server_info`、`list_projects`、`get_project_summary`、`list_harnesses`、`get_harness_overview`、`check_harness` |
| 接插件与导线 | `list_connectors`、`list_pins`、`list_wires`、`get_wire_bom` |
| 器件与电源 | `list_devices`、`get_device_detail`、`list_logical_wires`、`get_power_summary` |
| 节点与走向 | `list_nodes`、`get_node_detail` |
| 标准件、电器库与代号册 | `search_standard_parts`、`search_electric_parts`、`list_code_books`、`get_code_book` |
| 工具模板与数据页（Windows） | `list_templates`、`get_template`、`list_pages`、`get_page`、`list_page_entries`、`get_page_entry` |

列表类工具支持 `limit`（默认 100，最大 500）与 `offset`，返回 `{ total, offset, limit, hasMore, nextOffset, items }`。
业务错误通过 MCP 工具结果 `isError: true` + `structuredContent.error: { code, message }` 返回；
错误码包括 `INVALID_ARGS`、`NOT_FOUND`、`CAPABILITY_UNAVAILABLE`、`DATA_NOT_READY`、`TOOL_NOT_FOUND`、`INTERNAL_ERROR`。

## 资源

- `autokit://server/info`
- `autokit://projects`
- `autokit://projects/{projectId}/summary`

## 第一版边界（留到第二阶段）

- 写入 / 修改类工具、访问模式切换与工具组开关；
- 调用记录、项目范围限制、Windows 与 Android 独立的工具组配置；
- 草稿并发冲突与 revision 校验、批量事务、回收站；
- CATIA / COM / Python / 打印等桌面集成工具组（默认关闭）；
- 跨端 MCP 工具模板共享（Windows 工具模板当前只提供只读查询）。

## 排查

1. 设置页「自检与诊断」看数据根、数据库只读检查、MCP 程序 / 服务、工具数。
2. Windows：`autokit-mcp --doctor --data-root "<数据根>"`；确认 `autokit-mcp.exe` 与 `AutoKit.exe` 同目录。
3. Android：确认服务处于「运行中」且客户端 Token 未被重新生成；客户端与 AutoKit 在同一设备。
4. 数据库未就绪：先正常打开一次汽车工具箱完成初始化 / 迁移，再使用 MCP。

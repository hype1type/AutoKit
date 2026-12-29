//! MCP 工具清单与输入 schema（只读）。
//!
//! 工具定义集中在这里：`tools/list`、设置页能力清单、平台过滤共用一份，避免
//! 文档、界面、服务端各写一遍名字。

use carre_core::platform::PlatformCapabilities;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolGroup {
    pub id: &'static str,
    pub label: &'static str,
    pub requires_data_tools: bool,
}

pub const GROUPS: &[ToolGroup] = &[
    ToolGroup {
        id: "project",
        label: "线束项目",
        requires_data_tools: false,
    },
    ToolGroup {
        id: "harness",
        label: "接插件与导线",
        requires_data_tools: false,
    },
    ToolGroup {
        id: "electrical",
        label: "器件与电源",
        requires_data_tools: false,
    },
    ToolGroup {
        id: "nodes",
        label: "节点与走向",
        requires_data_tools: false,
    },
    ToolGroup {
        id: "libraries",
        label: "标准件、电器库与代号册",
        requires_data_tools: false,
    },
    ToolGroup {
        id: "data",
        label: "工具模板与数据页（Windows 专属）",
        requires_data_tools: true,
    },
];

#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

fn obj(required: &[&str], properties: Value) -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": required,
        "properties": properties,
    })
}

fn s(desc: &str) -> Value {
    json!({ "type": "string", "description": desc })
}

fn opt_limit() -> Value {
    json!({ "type": "integer", "minimum": 1, "maximum": 500, "description": "每页条数，默认 100，最大 500" })
}

fn opt_offset() -> Value {
    json!({ "type": "integer", "minimum": 0, "description": "分页偏移，默认 0" })
}

fn project_id() -> Value {
    s("项目 id（如 p-0001），先用 list_projects 查")
}

fn harness_id() -> Value {
    s("线束 id（如 h-0001），先用 list_harnesses 查")
}

pub fn all_tools() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "get_server_info",
            group: "project",
            description: "返回 AutoKit MCP 服务信息：平台、只读状态、数据根、schema 版本和当前可用能力。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "list_projects",
            group: "project",
            description: "列出所有线束项目（项目 id、代号、名称、备注、建立日期）。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "get_project_summary",
            group: "project",
            description: "读取单个项目的概览：线束数量、器件数量、电源对象数量和线束清单摘要。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "list_harnesses",
            group: "project",
            description: "列出项目下的线束（id、线束号、名称、接插件数、备注）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_harness_overview",
            group: "project",
            description: "读取单条线束的完整概览：接插件数、孔位完成度、导线统计与问题摘要，并列出节点/器件/电源计数。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "check_harness",
            group: "project",
            description: "校验单条线束并返回结构化问题列表：完成度缺项、导线端点/线号/长度问题、电源引用问题。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "list_connectors",
            group: "harness",
            description: "列出线束内的接插件及孔位数、型号、角色、配对件和已用孔数。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "list_pins",
            group: "harness",
            description: "列出孔位（可按 connectorId / 状态 / 信号关键词筛选），带用于连接端点查询的孔位、信号、线径与器件绑定。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "connectorId": s("可选：只查某个接插件 id（如 c-0001）"),
                    "state": { "type": "string", "description": "可选：孔状态（已用 / 空置 / 预留）" },
                    "signal": s("可选：按信号名 / 功能描述 / 孔号模糊筛选"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "list_wires",
            group: "harness",
            description: "列出线束的物理导线（线号、两端接插件孔/并接点、线径、颜色、长度与来源），支持分页和按线号或接插件筛选。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "keyword": s("可选：按线号 / 颜色 / 备注关键词筛选"),
                    "connectorId": s("可选：只看起点或终点接到这个接插件的导线"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "get_wire_bom",
            group: "harness",
            description: "按孔位、导线与固定点/包覆/附件推导线束物料清单（BOM），返回物料行和缺项提示。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "list_devices",
            group: "electrical",
            description: "列出项目内的器件（id、位号、名称、类别、系统、位置、类别摘要）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_device_detail",
            group: "electrical",
            description: "读取单个器件的完整信息：基础属性、功能端口定义、绑定的接插件孔位位置。",
            schema: obj(
                &["projectId", "deviceId"],
                json!({ "projectId": project_id(), "deviceId": s("器件 id（如 d-0001）") })
            ),
        },
        ToolDef {
            name: "list_logical_wires",
            group: "electrical",
            description: "列出项目内原理图显式逻辑导线（器件端口之间的逻辑连接）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_power_summary",
            group: "electrical",
            description: "读取项目电源分配与接地：保险丝、配电盒/馈电、接地点以及电源引用问题列表。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "list_nodes",
            group: "nodes",
            description: "列出线束走向树的全部节点与分支段（节点类型、名称、关联接插件、下级节点、分支段长度）。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "get_node_detail",
            group: "nodes",
            description: "读取单个走向节点的详情：属性、上级/下级节点、关联分支段及长度。",
            schema: obj(
                &["projectId", "harnessId", "nodeId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "nodeId": s("节点 id（如 n-0001）")
                })
            ),
        },
        ToolDef {
            name: "search_standard_parts",
            group: "libraries",
            description: "按关键词搜索标准件目录（编号、名称、标准、备注、页次），只读查询。",
            schema: obj(
                &["query"],
                json!({
                    "query": s("搜索关键词（编号或名称）"),
                    "limit": opt_limit(),
                })
            ),
        },
        ToolDef {
            name: "search_electric_parts",
            group: "libraries",
            description: "按关键词搜索电器件库（护套/端子/防水栓/盲堵），可按类型过滤，只读查询。",
            schema: obj(
                &["query"],
                json!({
                    "query": s("搜索关键词（件号、名称、系列等；空串表示浏览）"),
                    "kind": s("可选：护套 / 端子 / 防水栓 / 盲堵 / 其它"),
                    "limit": opt_limit(),
                })
            ),
        },
        ToolDef {
            name: "list_code_books",
            group: "libraries",
            description: "列出代号册：kind = terminal（端子代号） / harness（线束代号） / connector（接插件代号）。",
            schema: obj(
                &["kind"],
                json!({
                    "kind": { "type": "string", "enum": ["terminal", "harness", "connector"], "description": "代号册类型" }
                })
            ),
        },
        ToolDef {
            name: "get_code_book",
            group: "libraries",
            description: "读取一册代号册的完整条目：kind 同 list_code_books，id 从列表结果获取。",
            schema: obj(
                &["kind", "id"],
                json!({
                    "kind": { "type": "string", "enum": ["terminal", "harness", "connector"], "description": "代号册类型" },
                    "id": s("代号册 id（如 geely）"),
                })
            ),
        },
        ToolDef {
            name: "list_templates",
            group: "data",
            description: "（Windows 数据工具）列出数据模板摘要（名称、标题、块数、是否有表、是否锁定、错误信息）。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "get_template",
            group: "data",
            description: "（Windows 数据工具）读取单个数据模板的完整定义（块、表列等）。",
            schema: obj(
                &["name"],
                json!({ "name": s("模板文件名主干，先从 list_templates 查") })
            ),
        },
        ToolDef {
            name: "list_pages",
            group: "data",
            description: "（Windows 数据工具）列出工具数据页摘要（页名、标题、模板、条目数、修改时间）。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "get_page",
            group: "data",
            description: "（Windows 数据工具）读取一个数据页的元信息与条目摘要（不返回完整块值，条目详情用 get_page_entry）。",
            schema: obj(
                &["name"],
                json!({
                    "name": s("数据页名（文件名主干）"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "list_page_entries",
            group: "data",
            description: "（Windows 数据工具）列出一个数据页的条目摘要（id、标题、更新时间、有值的块数）。",
            schema: obj(
                &["name"],
                json!({
                    "name": s("数据页名"),
                    "query": s("可选：按标题或块文本筛选"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "get_page_entry",
            group: "data",
            description: "（Windows 数据工具）读取数据页里单条目的全部块值与表数据。",
            schema: obj(
                &["name", "entryId"],
                json!({
                    "name": s("数据页名"),
                    "entryId": s("条目 id，先从 list_page_entries 查"),
                })
            ),
        },
    ]
}

pub fn group_of(tool_name: &str) -> Option<&'static ToolGroup> {
    let tool = all_tools().into_iter().find(|tool| tool.name == tool_name)?;
    GROUPS.iter().find(|group| group.id == tool.group)
}

pub fn visible_tools(caps: &PlatformCapabilities) -> Vec<ToolDef> {
    all_tools()
        .into_iter()
        .filter(|tool| {
            let requires_data_tools = GROUPS
                .iter()
                .find(|group| group.id == tool.group)
                .map(|group| group.requires_data_tools)
                .unwrap_or(false);
            caps.data_tools || !requires_data_tools
        })
        .collect()
}

pub fn tool_allowed(caps: &PlatformCapabilities, name: &str) -> bool {
    visible_tools(caps).iter().any(|tool| tool.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use carre_core::platform::{PlatformCapabilities, PlatformKind};

    #[test]
    fn android_hides_windows_only_data_tools() {
        let android = PlatformCapabilities::for_platform(PlatformKind::Android);
        let names: Vec<&str> = visible_tools(&android).iter().map(|t| t.name).collect();
        assert!(names.contains(&"list_projects"));
        assert!(!names.contains(&"list_templates"));
        assert!(!names.contains(&"get_page"));

        let windows = PlatformCapabilities::for_platform(PlatformKind::Windows);
        assert!(tool_allowed(&windows, "list_templates"));
        assert!(tool_allowed(&windows, "get_page_entry"));
    }

    #[test]
    fn every_tool_belongs_to_a_known_group() {
        for tool in all_tools() {
            assert!(GROUPS.iter().any(|group| group.id == tool.group), "{}", tool.name);
        }
    }
}

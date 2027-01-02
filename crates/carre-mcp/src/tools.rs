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
    pub requires_write: bool,
}

pub const GROUPS: &[ToolGroup] = &[
    ToolGroup {
        id: "project",
        label: "线束项目",
        requires_data_tools: false,
        requires_write: false,
    },
    ToolGroup {
        id: "harness",
        label: "接插件与导线",
        requires_data_tools: false,
        requires_write: false,
    },
    ToolGroup {
        id: "electrical",
        label: "器件与电源",
        requires_data_tools: false,
        requires_write: false,
    },
    ToolGroup {
        id: "nodes",
        label: "节点与走向",
        requires_data_tools: false,
        requires_write: false,
    },
    ToolGroup {
        id: "libraries",
        label: "标准件、接插件库、符号库与代号册",
        requires_data_tools: false,
        requires_write: false,
    },
    ToolGroup {
        id: "online",
        label: "接插件在线补全",
        requires_data_tools: false,
        requires_write: false,
    },
    ToolGroup {
        id: "data",
        label: "工具模板与数据页（Windows 专属）",
        requires_data_tools: true,
        requires_write: false,
    },
    ToolGroup {
        id: "write",
        label: "受控写入（默认关闭）",
        requires_data_tools: false,
        requires_write: true,
    },
];

#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: &'static str,
    /// 设置页能力清单使用的中文名称；工具协议里仍以 `name` 作为唯一标识。
    pub label: &'static str,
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


fn functional_schema() -> Value {
    json!({
        "type": "object",
        "description": "器件功能定义（整体覆盖；不传 / null 表示黑盒器件）。kind 可选值：relay / switch / fuseBox / fuse / ground / load / motor / lamp / horn / heater / valve / source / module / sensor / diode。绑定字段仅对对应类型生效，其它类型会被规范化清空。",
        "properties": {
            "kind": s("功能类型；空串 = 未定义"),
            "boxId": s("仅 fuseBox：绑定的配电盒 id"),
            "fuseId": s("仅 fuse：绑定的保险丝 id"),
            "groundId": s("仅 ground：绑定的接地点 id"),
            "ports": {
                "type": "array",
                "description": "对外功能端口（最多 64 个）",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": s("端口代号（器件内唯一，如 86 / 30 / 87）"),
                        "name": s("显示名"),
                        "role": s("角色：coil+ / coil- / common / no / nc / in / out / supply / load"),
                        "slot": s("仅 fuseBox：绑定配电盒的槽位号（正整数，空 = 未指定）"),
                    },
                },
            },
            "links": {
                "type": "array",
                "description": "继电器联动（最多 16 个）",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": s("联动 id"),
                        "coilA": s("线圈 A 端端口 id"),
                        "coilB": s("线圈 B 端端口 id"),
                        "common": s("公共端端口 id，可空"),
                        "no": s("常开端端口 id，可空"),
                        "nc": s("常闭端端口 id，可空"),
                    },
                },
            },
            "positions": {
                "type": "array",
                "description": "开关档位（最多 16 个）",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": s("档位 id"),
                        "name": s("档位名"),
                        "closed": {
                            "type": "array",
                            "items": { "type": "array", "items": { "type": "string" }, "minItems": 2, "maxItems": 2 },
                            "description": "本档导通的端口 id 对列表",
                        },
                    },
                },
            },
        },
    })
}

fn power_feed_schema() -> Value {
    json!({
        "type": "array",
        "description": "盒内馈电 / 虚拟母线列表；空数组表示按旧版 supply 合成一路",
        "items": {
            "type": "object",
            "properties": {
                "code": s("馈电代号（盒内唯一，如 BAT / IG / ACC）"),
                "upstream": s("上游来源：BAT / IG / ACC、上游保险丝 id 或上游配电盒 id"),
                "upstreamPort": s("结构化上游端口引用：器件id:端口id；填了优先于 upstream"),
                "ratingMa": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "可选：这一路馈电 / 母线的额定电流（mA，如 15A = 15000）；不填不判总通道过载",
                },
            },
        },
    })
}

fn symbol_pin_schema() -> Value {
    json!({
        "type": "array",
        "description": "符号引脚列表",
        "items": {
            "type": "object",
            "properties": {
                "code": s("引脚号"),
                "name": s("引脚名"),
                "defaultTarget": s("默认目标类型（如 fuse / ground / connector）"),
            },
        },
    })
}

fn symbol_element_schema() -> Value {
    json!({
        "type": "array",
        "minItems": 1,
        "maxItems": 600,
        "description": "符号图元列表（至少 1 个、最多 600 个）",
        "items": {
            "type": "object",
            "properties": {
                "kind": { "type": "string", "enum": ["line", "polyline", "rect", "circle", "arc", "text"], "description": "图元类型" },
                "x": { "type": "number", "description": "起点 / 圆心 x" },
                "y": { "type": "number", "description": "起点 / 圆心 y" },
                "x2": { "type": "number", "description": "终点 x" },
                "y2": { "type": "number", "description": "终点 y" },
                "w": { "type": "number", "description": "矩形宽" },
                "h": { "type": "number", "description": "矩形高" },
                "r": { "type": "number", "description": "圆 / 圆弧半径" },
                "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }, "description": "折线点列表" },
                "text": { "type": "string", "description": "文字内容" },
                "size": { "type": "number", "description": "字号" },
                "sweep": { "type": "number", "description": "圆弧方向参数" },
            },
        },
    })
}

fn code_book_entries_schema() -> Value {
    json!({
        "type": "array",
        "description": "整册条目（完整替换）。terminal 条目字段：代号 / 名称 / 别名 / 分组 / 类型 / 方向 / 线径 / 备注；harness 条目字段：代号 / 名称 / 备注；connector 条目字段：代号 / 分组 / 名称 / 备注。代号大小写不敏感去重；代号为空的条目会被跳过并在 warnings 里提示，整册没有有效条目会被拒绝。",
        "items": {
            "type": "object",
            "properties": {
                "代号": s("代号（必填）"),
                "名称": s("名称"),
                "别名": { "type": "array", "items": { "type": "string" }, "description": "仅 terminal：别名列表" },
                "分组": s("分组（terminal / connector 使用）"),
                "类型": s("类型（仅 terminal）"),
                "方向": s("方向（仅 terminal，如 公 / 母）"),
                "线径": { "type": ["number", "null"], "description": "仅 terminal：适用线径（mm²），可为空" },
                "备注": s("备注"),
            },
        },
    })
}

fn project_id() -> Value {
    s("项目 id（如 p-0001），先用 list_projects 查")
}

fn harness_id() -> Value {
    s("线束 id（如 h-0001），先用 list_harnesses 查")
}

fn change_note() -> Value {
    s("可选：本次修改说明（仅用于变更记录，不写入业务数据）")
}

fn nullable_len() -> Value {
    json!({
        "type": ["integer", "null"],
        "minimum": 0,
        "maximum": 4294967295u64,
        "description": "分支段长度（mm）。传 null 表示清空长度；不传表示不修改"
    })
}

fn length_src() -> Value {
    json!({
        "type": ["string", "null"],
        "enum": ["实测", "计算", "估算", null],
        "description": "长度来源。有长度时必须填：实测 / 计算 / 估算；传 null 清理"
    })
}

fn dir_field() -> Value {
    json!({
        "type": ["string", "null"],
        "enum": ["", "上", "下", "右", null],
        "description": "分支从上级走出的方向：上 / 下 / 右；空或 null 表示自动"
    })
}

fn optional_text(desc: &str) -> Value {
    json!({
        "type": ["string", "null"],
        "description": desc
    })
}

/// 在已有 properties 对象上追加字段（写工具共享孔位 / 导线字段，不重复抄 schema）。
fn with_props(base: Value, extra: Value) -> Value {
    let mut map = match base {
        Value::Object(map) => map,
        other => return other,
    };
    if let Value::Object(extra) = extra {
        for (key, value) in extra {
            map.entry(key).or_insert(value);
        }
    }
    Value::Object(map)
}

fn pin_patch_props() -> Value {
    json!({
        "state": { "type": "string", "enum": ["已用", "空置", "预留"], "description": "可选：孔状态" },
        "signal": optional_text("可选：信号名（如 KL30 / CAN_H）；null 清空"),
        "code": optional_text("可选：规范代号；null 清空"),
        "desc": optional_text("可选：功能描述；修改后描述来源记为「手动」，null 清空"),
        "kind": optional_text("可选：孔类型（如 电源 / 接地 / 信号）；null 清空"),
        "dir": optional_text("可选：方向；null 清空"),
        "currentMa": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "可选：额定电流（mA）；null 清空" },
        "wireMm2": { "type": ["number", "null"], "minimum": 0, "maximum": 1000, "description": "可选：线径要求（mm²，0.35 这类小数）；null 清空" },
        "terminalSeries": optional_text("可选：端子系列（2.8 / 4.8 / 6.3）；null 清空"),
        "fuse": optional_text("可选：供电保险丝 id（如 f-0001）；状态为已用时校验存在性；null 清空"),
        "fuseTerminal": { "type": ["string", "null"], "enum": ["IN", "OUT", "", null], "description": "可选：保险丝虚拟端子 IN / OUT；null 清空" },
        "ground": optional_text("可选：接地点 id（如 gp-0001）；状态为已用时校验存在性；null 清空"),
        "deviceId": optional_text("可选：绑定的器件 id；null 清空"),
        "devicePort": optional_text("可选：器件功能端口 id；null 清空"),
        "remark": optional_text("可选：备注；null 清空"),
    })
}

fn with_pin_patch(base: Value) -> Value {
    with_props(base, pin_patch_props())
}

fn wire_endpoint_props() -> Value {
    json!({
        "fromConnectorId": optional_text("可选：起点接插件 id；null 清空"),
        "fromPin": optional_text("可选：起点孔号；null 清空"),
        "fromNode": optional_text("可选：起点节点/外部端点；null 清空"),
        "toConnectorId": optional_text("可选：终点接插件 id；null 清空"),
        "toPin": optional_text("可选：终点孔号；null 清空"),
        "toNode": optional_text("可选：终点节点/外部端点；null 清空"),
    })
}


pub fn all_tools() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "get_server_info",
            label: "服务信息",
            group: "project",
            description: "返回 AutoKit MCP 服务信息：平台、只读状态、数据根、schema 版本和当前可用能力。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "list_projects",
            label: "项目列表",
            group: "project",
            description: "列出所有线束项目（项目 id、代号、名称、备注、建立日期）。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "get_project_summary",
            label: "项目概览",
            group: "project",
            description: "读取单个项目的概览：线束数量、器件数量、电源对象数量和线束清单摘要。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "list_harnesses",
            label: "线束列表",
            group: "project",
            description: "列出项目下的线束（id、线束号、名称、接插件数、备注）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_harness_overview",
            label: "线束概览",
            group: "project",
            description: "读取单条线束的完整概览：接插件数、孔位完成度、导线统计与问题摘要，并列出节点/器件/电源计数。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "check_harness",
            label: "线束校验",
            group: "project",
            description: "校验单条线束并返回结构化问题列表：完成度缺项、导线端点/线号/长度问题、电源引用问题。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "list_connectors",
            label: "接插件列表",
            group: "harness",
            description: "列出线束内的接插件及孔位数、型号、角色、配对件和已用孔数。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "list_pins",
            label: "孔位列表",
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
            label: "导线查询",
            group: "harness",
            description: "查询线束的物理导线（线号、两端接插件孔/并接点、线径、颜色、长度与来源），支持分页、关键词（线号/线色/备注/接插件编号名称/端点信号/节点/外部端点）以及接插件、节点、信号、线色、长度来源筛选。查单根完整详情用 get_wire_detail。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "keyword": s("可选：关键词模糊筛选（线号 / 颜色 / 备注 / 起终点接插件编号名称 / 端点信号 / 节点 / 外部端点）"),
                    "connectorId": s("可选：只看起点或终点接到这个接插件的导线（支持接插件 id 或编号）"),
                    "nodeId": s("可选：只看起点或终点落在这个节点（并接点 / 走向节点）上的导线"),
                    "signal": s("可选：按端点孔的信号名 / 代号 / 功能描述模糊筛选"),
                    "color": s("可选：按线色筛选（主色或条色，如 红 / 红白）"),
                    "lengthSource": s("可选：长度来源筛选（实测 / 计算 / 估算 / 未填）"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "get_wire_detail",
            label: "导线详情",
            group: "harness",
            description: "读取单根物理导线的完整信息：导线属性、起终点解析（接插件与孔位/信号/器件绑定、并接点或走向节点、搭铁/保险丝/器件端口外部端点）、经过的分支段。wireId 与 wireNo 至少提供一个。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "wireId": s("可选：导线 id（如 w-0001）；与 wireNo 至少提供一个"),
                    "wireNo": s("可选：线号（如 W0001）；与 wireId 至少提供一个"),
                })
            ),
        },
        ToolDef {
            name: "get_wire_bom",
            label: "导线物料清单",
            group: "harness",
            description: "按孔位、导线与固定点/包覆/附件推导线束物料清单（BOM），返回物料行和缺项提示。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "list_devices",
            label: "器件列表",
            group: "electrical",
            description: "列出项目内的器件（id、位号、名称、类别、系统、位置、类别摘要）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_device_detail",
            label: "器件详情",
            group: "electrical",
            description: "读取单个器件的完整信息：基础属性、功能端口定义、绑定的接插件孔位位置。",
            schema: obj(
                &["projectId", "deviceId"],
                json!({ "projectId": project_id(), "deviceId": s("器件 id（如 d-0001）") })
            ),
        },
        ToolDef {
            name: "list_logical_wires",
            label: "逻辑导线列表",
            group: "electrical",
            description: "列出项目内原理图显式逻辑导线（器件端口之间的逻辑连接）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_power_summary",
            label: "电源概览",
            group: "electrical",
            description: "读取项目电源与接地原始清单（保险丝、配电盒/馈电、接地点以及电源引用问题列表）；需要每条保险丝下挂了哪些孔、负载与上游链路用 get_power_allocation，需要每个搭铁点压了哪些孔用 get_ground_allocation。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_power_calc",
            label: "电源分配核算",
            group: "electrical",
            description: "读取项目电源分配核算结果（与电源分配页「核算结果」同一套 core 规则）：按负载率 70% 算每条保险丝本路/含下游累计负载、必要额定、推荐标准保险丝档位、额定利用率与状态；按配电盒馈电汇总并判总通道过载；按搭铁点判容量拥挤；返回端子/导线载流、缺电流、缺额定、未分配电源/接地等问题清单（带稳定 key 与对象引用）。",
            schema: obj(&["projectId"], json!({ "projectId": project_id() })),
        },
        ToolDef {
            name: "get_power_allocation",
            label: "电源分配",
            group: "electrical",
            description: "跨线束汇总电源分配：每条保险丝下游挂载孔位成员、负载合计（mA）、额定、是否过载、上游链路、所属配电盒/馈电，配电盒馈电列表、未指定保险丝的电源孔以及问题/提示。可按 fuse（id 或编号）只看一条保险丝。",
            schema: obj(
                &["projectId"],
                json!({
                    "projectId": project_id(),
                    "fuse": s("可选：只看某条保险丝（id 或编号，如 f-0001 / F02）"),
                })
            ),
        },
        ToolDef {
            name: "get_ground_allocation",
            label: "接地分配",
            group: "electrical",
            description: "跨线束汇总接地：每个搭铁点压接的孔位成员、成员数、按固定形式（螺栓/螺纹孔/穿孔螺栓/快插/接地夹/编织带）算出的容量与是否超限、电流合计，以及未指定搭铁点的接地孔。可按 ground（id 或编号）只看一个搭铁点。",
            schema: obj(
                &["projectId"],
                json!({
                    "projectId": project_id(),
                    "ground": s("可选：只看某个搭铁点（id 或编号，如 gp-0001 / G1）"),
                })
            ),
        },
        ToolDef {
            name: "list_nodes",
            label: "节点列表",
            group: "nodes",
            description: "列出线束走向树的全部节点与分支段（节点类型、名称、关联接插件、下级节点、分支段长度）。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({ "projectId": project_id(), "harnessId": harness_id() })
            ),
        },
        ToolDef {
            name: "get_node_detail",
            label: "节点详情",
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
            label: "搜索标准件",
            group: "libraries",
            description: "搜索标准件目录（编号、名称、标准、备注、页次）。query 是单段编号/型号时按标准件编号规则解析：取目录最长前缀、拆企业/特征/品种/规格/性能/表面处理等字段、挂规格明细并解析公称直径，结果附带 lookup（同 lookup_standard_part）。",
            schema: obj(
                &["query"],
                json!({
                    "query": s("搜索关键词（编号 / 完整型号 / 名称 / 标准号），如 Q2580825F61、Q32012 或 螺栓"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "lookup_standard_part",
            label: "标准件编号查询",
            group: "libraries",
            description: "按标准件编号规则解析一条编号或完整型号：解析出的目录编号与目录条目（是否命中）、自动公称直径、逐字段解析结果（企业代号/特征代号/品种/尺寸规格/机械性能/表面处理/分型等）、规格视图与核对结果。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("标准件编号或完整型号，如 Q2580825F61、HGQ32012T13F61"),
                })
            ),
        },
        ToolDef {
            name: "list_symbols",
            label: "符号库列表",
            group: "libraries",
            description: "查询标准符号库（GB/T 4728 / IEC 60617 / DIN 72552 内置摘编 + 项目自定义符号，自定义同 id 覆盖内置）。支持关键词（名称/英文名/id/分类/标准/说明/关键词）、分类、状态、来源筛选；返回符号摘要，查端子与图形用 get_symbol。",
            schema: obj(
                &[],
                json!({
                    "query": s("可选：搜索名称 / 英文名 / id / 关键词 / 标准号 / 说明"),
                    "category": s("可选：按分类筛选，如 保护器件 / 接地与电源 / 控制与开关 / 负载执行 / 控制单元 / 传感器 / 电子元件 / 连接器件 / 通信与总线 / 图纸辅助 / 自定义"),
                    "status": s("可选：按状态筛选（启用 / 待审核 / 草稿 / 已停用）"),
                    "source": { "type": "string", "enum": ["内置", "自定义"], "description": "可选：按来源筛选" },
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "get_symbol",
            label: "符号详情",
            group: "libraries",
            description: "读取单个符号的完整定义：属性、关键词、端子列表（代号/功能名/默认去向）与图形数据（内置为 24×24 SVG 片段，自定义为 template 与 elements 图元）。id 先用 list_symbols 查。",
            schema: obj(
                &["id"],
                json!({ "id": s("符号 id（如 connector、fuse、relay、custom-...）") })
            ),
        },
        ToolDef {
            name: "search_connector_parts",
            label: "搜索接插件物料",
            group: "libraries",
            description: "按关键词搜索接插件库（护套/端子/防水栓/盲堵/其它），可按类型过滤，只读查询。返回每条公共字段 + 按类别生成的 spec 对象 + 该类别的校验问题 issues。",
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
            name: "lookup_dj_connector_part",
            label: "在线查询 DJ 接插件",
            group: "online",
            description: "通过中线网公开资料查询 DJ 接插件并映射到接插件库现有字段，其余字段写入 remark。mode=exact（默认）按标准型号精确匹配（最多翻 3 页），mode=fuzzy 返回候选列表；只读取 view_type=1 的数据库资料，忽略供应商报价。每条结果带 suggestedTool / planArgs，可直接传给对应的 plan_save_* 预演保存；查询失败返回 UPSTREAM_ERROR 并附原始响应。",
            schema: obj(
                &["keyword"],
                json!({
                    "keyword": s("型号或关键词（如 DJ7021-6.3-21 / DJ621）"),
                    "mode": {
                        "type": "string",
                        "enum": ["exact", "fuzzy"],
                        "description": "exact（默认）只返回标准型号完全一致的条目，最多翻 3 页；fuzzy 返回候选（每页 10 条，自动翻页直到 limit）",
                    },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "最多返回条数；exact 默认 10，fuzzy 默认 20，最大 50" },
                })
            ),
        },
        ToolDef {
            name: "lookup_amp_connector_part",
            label: "在线查询 AMP 接插件",
            group: "online",
            description: "通过 TE（AMP）公开接口按料号查询产品资料：并行请求中文（20 条）与英文（1 条）参数，返回主产品 item 与最多 10 条相似产品 similar；对配/配套/关联接口已忽略。结果映射到接插件库现有字段，其余字段写入 remark，每条带 suggestedTool / planArgs 可直接传给对应 plan_save_*；主查询失败返回 UPSTREAM_ERROR 并附状态码与原始响应。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("TE / AMP 料号（如 1-1734592-1）"),
                })
            ),
        },
        ToolDef {
            name: "list_code_books",
            label: "代号册列表",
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
            label: "代号册详情",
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
            label: "模板列表",
            group: "data",
            description: "（Windows 数据工具）列出数据模板摘要（名称、标题、块数、是否有表、是否锁定、错误信息）。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "get_template",
            label: "模板详情",
            group: "data",
            description: "（Windows 数据工具）读取单个数据模板的完整定义（块、表列等）。",
            schema: obj(
                &["name"],
                json!({ "name": s("模板文件名主干，先从 list_templates 查") })
            ),
        },
        ToolDef {
            name: "list_pages",
            label: "数据页列表",
            group: "data",
            description: "（Windows 数据工具）列出工具数据页摘要（页名、标题、模板、条目数、修改时间）。",
            schema: obj(&[], json!({})),
        },
        ToolDef {
            name: "get_page",
            label: "数据页详情",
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
            label: "数据页条目列表",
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
            label: "数据页条目详情",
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
        // ---- 受控写入（默认关闭）----
        ToolDef {
            name: "plan_create_harness",
            label: "预演新建线束",
            group: "write",
            description: "预演新建线束：校验项目与线束号后返回 change plan（不直接写入）；确认后调用 apply_change_plan 提交。",
            schema: obj(
                &["projectId", "name"],
                json!({
                    "projectId": project_id(),
                    "code": s("可选：线束号（如 HX-0101）；留空自动生成不重复的 HX-0001 形式编号"),
                    "name": s("线束名称"),
                    "remark": s("可选：备注"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_update_harness",
            label: "预演修改线束",
            group: "write",
            description: "预演修改线束基础信息（线束号 / 名称 / 备注，只改传入字段），返回 change plan；确认后用 apply_change_plan 提交。",
            schema: obj(
                &["projectId", "harnessId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "code": optional_text("可选：新的线束号；不能为空"),
                    "name": optional_text("可选：新的线束名称；不能为空"),
                    "remark": optional_text("可选：新的备注；传空串或 null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_add_tree_node",
            label: "预演新增节点",
            group: "write",
            description: "预演在走向树中新增一个节点及其父分支段（原子一体：不会留下孤立节点）。仅支持分支点 / 过孔 / 固定点，返回 change plan。",
            schema: obj(
                &["projectId", "harnessId", "parentNodeId", "kind"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "parentNodeId": s("上级节点 id（先用 list_nodes 查；不能是并接点）"),
                    "kind": { "type": "string", "enum": ["分支点", "过孔", "固定点"], "description": "新节点类型" },
                    "name": s("可选：节点名称"),
                    "remark": s("可选：节点备注"),
                    "lengthMm": { "type": "integer", "minimum": 0, "maximum": 4294967295u64, "description": "可选：新分支段长度（mm）；填了长度必须同时填 lengthSrc" },
                    "lengthSrc": { "type": "string", "enum": ["实测", "计算", "估算"], "description": "可选：长度来源（有 lengthMm 时必填）" },
                    "dir": { "type": "string", "enum": ["", "上", "下", "右"], "description": "可选：分支方向，空 = 自动" },
                    "wrap": s("可选：包扎方式"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_update_tree_node",
            label: "预演修改节点",
            group: "write",
            description: "预演修改走向节点名称或备注（不修改节点类型与连接关系），返回 change plan。",
            schema: obj(
                &["projectId", "harnessId", "nodeId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "nodeId": s("节点 id（如 n-0001）"),
                    "name": optional_text("可选：新的节点名称；传空串或 null 清空"),
                    "remark": optional_text("可选：新的节点备注；传空串或 null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_update_tree_segment",
            label: "预演修改分支段",
            group: "write",
            description: "预演修改分支段长度 / 长度来源 / 方向 / 包扎方式（走向距离修改入口），返回 change plan 与校验、导线统计影响；不会自动改写已有导线长度，按走向计算的导线需在界面重新应用。",
            schema: obj(
                &["projectId", "harnessId", "segmentId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "segmentId": s("分支段 id（如 s-0001，先用 list_nodes 查）"),
                    "lengthMm": nullable_len(),
                    "lengthSrc": length_src(),
                    "dir": dir_field(),
                    "wrap": optional_text("可选：新的包扎方式；传空串或 null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_create_connector",
            label: "预演新增接插件",
            group: "write",
            description: "预演新增一个接插件并按孔数初始化孔位表（标准配置、1..N 号空置孔）；code 留空自动生成，返回 change plan。",
            schema: obj(
                &["projectId", "harnessId", "name", "cavities"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "name": s("接插件名称（如 蓄电池插头）"),
                    "code": s("可选：接插件编号（如 HX-010101）；留空按线束代号自动生成两位序号"),
                    "model": s("可选：护套型号/件号；空 = 未绑定型号"),
                    "role": { "type": "string", "enum": ["", "插头", "插座", "无线"], "description": "公母/角色；空 = 未填" },
                    "cavities": { "type": "integer", "minimum": 1, "maximum": 1000, "description": "孔数（1..1000），会据此生成孔位表" },
                    "deviceId": s("可选：所属器件 id（先用 list_devices 查）；空 = 对接件/悬空端"),
                    "remark": s("可选：备注"),
                    "sheets": { "type": "array", "items": { "type": "string" }, "description": "可选：所在图页，格式「图号/页次」" },
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_update_connector",
            label: "预演修改接插件",
            group: "write",
            description: "预演修改接插件字段（编号 / 名称 / 型号 / 角色 / 孔数 / 所属器件 / 备注 / 图页）。改孔数会同步扩缩孔位表；缩孔若裁到有内容或导线引用的孔会被拒绝。",
            schema: obj(
                &["projectId", "harnessId", "connectorId"],
                json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "connectorId": s("接插件 id（如 c-0001，先用 list_connectors 查）"),
                    "code": optional_text("可选：新的接插件编号（不能为空）"),
                    "name": optional_text("可选：新的名称；null 清空"),
                    "model": optional_text("可选：新的护套型号；null 清空"),
                    "role": { "type": ["string", "null"], "enum": ["", "插头", "插座", "无线", null], "description": "可选：角色；空或 null 清空" },
                    "cavities": { "type": "integer", "minimum": 1, "maximum": 1000, "description": "可选：新的孔数；会同步扩缩孔位表" },
                    "deviceId": optional_text("可选：所属器件 id；null 清空"),
                    "remark": optional_text("可选：备注；null 清空"),
                    "sheets": { "type": ["array", "null"], "items": { "type": "string" }, "description": "可选：整份图页列表；null 或 [] 清空" },
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_add_pin",
            label: "预演新增孔位",
            group: "write",
            description: "预演在接插件已有孔数范围内新增一个孔位并填写字段；若该接插件还没有孔位表会先按孔数初始化整表。孔号必须等于 1..cavities，已存在请改用 plan_update_pin。",
            schema: obj(
                &["projectId", "harnessId", "connectorId", "pin"],
                with_pin_patch(json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "connectorId": s("接插件 id（先用 list_connectors 查）"),
                    "pin": s("孔号（1..cavities 的整数，如 \"1\"）"),
                    "note": change_note(),
                }))
            ),
        },
        ToolDef {
            name: "plan_update_pin",
            label: "预演修改孔位",
            group: "write",
            description: "预演修改接插件某个孔位的字段（只改传入字段）；状态仅限 已用 / 空置 / 预留，保险丝/接地/器件端口引用会校验。",
            schema: obj(
                &["projectId", "harnessId", "connectorId", "pin"],
                with_pin_patch(json!({
                    "projectId": project_id(),
                    "harnessId": harness_id(),
                    "connectorId": s("接插件 id（先用 list_connectors 查）"),
                    "pin": s("孔号（如 \"1\"，先用 list_pins 查）"),
                    "note": change_note(),
                }))
            ),
        },
        ToolDef {
            name: "plan_create_wire",
            label: "预演新增导线",
            group: "write",
            description: "预演新增一根导线（wireNo 留空自动生成 W0001 形式线号）。端点支持接插件孔（fromConnectorId+fromPin）或节点/外部端点（fromNode：并接点 id、gnd:搭铁点id、port:器件id:端口id、fuse:保险丝id:IN/OUT），一个端点只能一种落点。",
            schema: obj(
                &["projectId", "harnessId"],
                with_props(json!({
                        "projectId": project_id(),
                        "harnessId": harness_id(),
                        "wireNo": s("可选：线号；留空自动生成"),
                        "wireMm2": { "type": ["number", "null"], "minimum": 0, "maximum": 1000, "description": "可选：线径（mm²，0.35 这类小数；null = 未填）" },
                        "color": optional_text("可选：主色代号"),
                        "color2": optional_text("可选：条色代号"),
                        "lengthMm": nullable_len(),
                        "lengthSource": length_src(),
                        "group": optional_text("可选：线组"),
                        "segments": { "type": ["array", "null"], "items": { "type": "string" }, "description": "可选：经过的分支段 id 列表（需存在于当前线束走向树）" },
                        "remark": optional_text("可选：备注"),
                        "note": change_note(),
                    }), wire_endpoint_props())
            ),
        },
        ToolDef {
            name: "plan_update_wire",
            label: "预演修改导线",
            group: "write",
            description: "预演修改导线字段（只改传入字段）。改端点时一个端点仍只能一种落点：从接插件孔改成节点时，把接插件字段传 null 清空；从节点改成接插件孔时，把对应的 node 字段传 null 清空。清空长度可用 lengthMm:null（lengthSource 会一并清空）。",
            schema: obj(
                &["projectId", "harnessId", "wireId"],
                with_props(json!({
                        "projectId": project_id(),
                        "harnessId": harness_id(),
                        "wireId": s("导线 id（如 w-0001，先用 list_wires 查）"),
                        "wireNo": optional_text("可选：新的线号（不能为空）"),
                        "wireMm2": { "type": ["number", "null"], "minimum": 0, "maximum": 1000, "description": "可选：线径（mm²）；null 清空" },
                        "color": optional_text("可选：主色代号；null 清空"),
                        "color2": optional_text("可选：条色代号；null 清空"),
                        "lengthMm": nullable_len(),
                        "lengthSource": length_src(),
                        "group": optional_text("可选：线组；null 清空"),
                        "segments": { "type": ["array", "null"], "items": { "type": "string" }, "description": "可选：整份经过分支段 id 列表；null 或 [] 清空" },
                        "remark": optional_text("可选：备注；null 清空"),
                        "note": change_note(),
                    }), wire_endpoint_props())
            ),
        },
        ToolDef {
            name: "plan_create_device",
            label: "预演新增器件",
            group: "write",
            description: "预演新增一个器件（id 留空自动分配；tag 留空按功能类型自动生成位号）。functional 会先规范化再校验，symbolId 必须存在于自定义符号库或内置符号库；新增后会校验器件绑定、上游端口与逻辑导线，不能引入新的校验问题。",
            schema: obj(
                &["projectId"],
                json!({
                    "projectId": project_id(),
                    "id": s("可选：指定器件 id（如 d-0001）；留空自动生成"),
                    "tag": s("可选：位号（如 K1 / X01）；留空按功能类型自动生成"),
                    "name": s("可选：器件名称"),
                    "category": s("可选：分类"),
                    "systemTag": s("可选：所属系统代号"),
                    "location": s("可选：安装位置"),
                    "coord": s("可选：坐标/布置信息"),
                    "functional": functional_schema(),
                    "symbolId": s("可选：符号 id（先用 list_symbols 查）；留空自动匹配"),
                    "remark": s("可选：备注"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_update_device",
            label: "预演修改器件",
            group: "write",
            description: "预演修改器件字段（只改传入字段）。functional 为整体覆盖；修改位号不能与同项目其它器件重复；symbolId 必须存在；保存前校验器件问题、绑定、上游端口与逻辑导线，不能引入新问题。",
            schema: obj(
                &["projectId", "deviceId"],
                json!({
                    "projectId": project_id(),
                    "deviceId": s("器件 id（先用 list_devices 查）"),
                    "tag": optional_text("可选：位号；不能为空"),
                    "name": optional_text("可选：名称；null 清空"),
                    "category": optional_text("可选：分类；null 清空"),
                    "systemTag": optional_text("可选：所属系统代号；null 清空"),
                    "location": optional_text("可选：安装位置；null 清空"),
                    "coord": optional_text("可选：坐标/布置信息；null 清空"),
                    "functional": functional_schema(),
                    "symbolId": optional_text("可选：符号 id；null 清空"),
                    "remark": optional_text("可选：备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_device",
            label: "预演删除器件",
            group: "write",
            description: "预演删除器件。仍被接插件、孔位（deviceId）、导线端点（port:器件:端口）、逻辑导线或电源上游端口引用时拒绝删除；需先解除引用。",
            schema: obj(
                &["projectId", "deviceId"],
                json!({
                    "projectId": project_id(),
                    "deviceId": s("器件 id（先用 list_devices 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_fuse",
            label: "预演新增或修改保险丝",
            group: "write",
            description: "预演新增或修改电源保险丝（fuseId 留空自动生成并新增；传已有 fuseId 则只改传入字段，code 不能为空）。会校验电源问题、器件绑定、上游端口，以及删除性修改是否仍被器件或孔位引用，不能引入新问题。",
            schema: obj(
                &["projectId"],
                json!({
                    "projectId": project_id(),
                    "fuseId": s("可选：保险丝 id；留空新增，传已有 id 修改"),
                    "code": s("编号（新增必填，如 F01）"),
                    "ratingMa": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "额定电流（mA）；null 清空" },
                    "kind": optional_text("可选：型式（片式 / 方体 / MEGA / 主保险等）；null 清空"),
                    "upstream": optional_text("可选：上游（BAT / IG / ACC，或上游保险丝 id）；null 清空"),
                    "upstreamPort": optional_text("可选：结构化上游端口（器件id:端口id）；null 清空"),
                    "place": optional_text("可选：安装位置（如 IP-1）；null 清空"),
                    "boxId": optional_text("可选：所属配电盒 id；空或 null = 未挂结构化盒体"),
                    "feed": optional_text("可选：所属盒内馈电代号（BAT / IG / ACC）；null 清空"),
                    "slot": optional_text("可选：盒内槽位号（如 12 / A3）；null 清空"),
                    "remark": optional_text("可选：备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_fuse",
            label: "预演删除保险丝",
            group: "write",
            description: "预演删除保险丝。仍被器件 functional.fuseId 绑定或被接插件孔位引用时拒绝删除。",
            schema: obj(
                &["projectId", "fuseId"],
                json!({
                    "projectId": project_id(),
                    "fuseId": s("保险丝 id（先用 get_power_summary 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_ground",
            label: "预演新增或修改接地点",
            group: "write",
            description: "预演新增或修改电源接地点（groundId 留空自动生成并新增；传已有 groundId 则只改传入字段，code 不能为空）。会校验电源问题、器件绑定，以及删除性修改是否仍被器件或孔位引用，不能引入新问题。",
            schema: obj(
                &["projectId"],
                json!({
                    "projectId": project_id(),
                    "groundId": s("可选：接地点 id；留空新增，传已有 id 修改"),
                    "code": s("编号（新增必填，如 G1）"),
                    "place": optional_text("可选：安装位置；null 清空"),
                    "kind": optional_text("可选：型式（车身搭铁 / 发动机搭铁 / 蓄电池负极 / 模块内部）；null 清空"),
                    "mount": optional_text("可选：固定形式（螺栓搭铁 / 螺纹孔搭铁 / 穿孔螺栓搭铁 / 快插搭铁 / 接地夹 / 编织带）；null 清空"),
                    "remark": optional_text("可选：备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_ground",
            label: "预演删除接地点",
            group: "write",
            description: "预演删除接地点。仍被器件 functional.groundId 绑定或被接插件孔位引用时拒绝删除。",
            schema: obj(
                &["projectId", "groundId"],
                json!({
                    "projectId": project_id(),
                    "groundId": s("接地点 id（先用 get_ground_allocation 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_box",
            label: "预演新增或修改配电盒",
            group: "write",
            description: "预演新增或修改配电盒（boxId 留空自动生成并新增；传已有 boxId 则只改传入字段，code 不能为空）。feeds 为整份馈电列表；会校验盒体、槽位、器件绑定与上游端口，不能引入新问题。",
            schema: obj(
                &["projectId"],
                json!({
                    "projectId": project_id(),
                    "boxId": s("可选：配电盒 id；留空新增，传已有 id 修改"),
                    "code": s("盒体代号（新增必填，如 IP-1 / E/R-B）"),
                    "name": optional_text("可选：名称（如 仪表板保险丝盒）；null 清空"),
                    "supply": optional_text("可选：旧版单路进线；feeds 为空时作为唯一一路馈电；null 清空"),
                    "feeds": power_feed_schema(),
                    "slotCount": { "type": "integer", "minimum": 0, "maximum": 4294967295u64, "description": "槽位总数；0 = 未设置" },
                    "remark": optional_text("可选：备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_box",
            label: "预演删除配电盒",
            group: "write",
            description: "预演删除配电盒。仍被器件 functional.boxId 绑定、保险丝 boxId 引用或存在槽位越界等电源问题时拒绝删除。",
            schema: obj(
                &["projectId", "boxId"],
                json!({
                    "projectId": project_id(),
                    "boxId": s("配电盒 id（先用 get_power_summary 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_code_book",
            label: "预演新增或修改代号册",
            group: "write",
            description: "预演新增或修改代号册（终端 / 线束 / 接插件三类）。不传 id 则新建（自动生成 id），传已有 id 则整体替换条目并更新名称/备注；entries 为整册条目数组，会按核心规则规范化去重；代号为空的条目会被跳过并在 warnings 提示，整册没有有效条目时拒绝。",
            schema: obj(
                &["kind", "entries"],
                json!({
                    "kind": { "type": "string", "enum": ["terminal", "harness", "connector"], "description": "代号册类型：terminal 终端 / harness 线束号 / connector 接插件" },
                    "id": s("可选：代号册 id；不传新建，传已有 id 修改"),
                    "name": optional_text("可选：册名称；新建留空用 id，修改不传保持原值"),
                    "remark": optional_text("可选：备注；修改不传保持原值"),
                    "entries": code_book_entries_schema(),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_code_book",
            label: "预演删除代号册",
            group: "write",
            description: "预演删除指定代号册；当前正在使用的代号册不能删除，需先切换到其它册。",
            schema: obj(
                &["kind", "id"],
                json!({
                    "kind": { "type": "string", "enum": ["terminal", "harness", "connector"], "description": "代号册类型" },
                    "id": s("代号册 id（先用 list_code_books 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_set_current_code_book",
            label: "预演切换当前代号册",
            group: "write",
            description: "预演把某一册设为当前使用的代号册（按 kind 分终端 / 线束号 / 接插件三类）。",
            schema: obj(
                &["kind", "id"],
                json!({
                    "kind": { "type": "string", "enum": ["terminal", "harness", "connector"], "description": "代号册类型" },
                    "id": s("要设为当前的代号册 id（先用 list_code_books 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_symbol",
            label: "预演新增或修改符号",
            group: "write",
            description: "预演新增或修改自定义符号库中的符号（不传 id 自动生成；传已有自定义 id 更新，传内置符号 id 则创建/更新覆盖记录）。elements 至少 1 个图元，图元类型与坐标按核心规则校验；保存前在内存中完成规范化与校验，不落盘。",
            schema: obj(
                &[],
                json!({
                    "id": s("可选：符号 id；不传自动生成。字母数字和 - _，最多 64 字符"),
                    "name": s("符号名称（新建必填，不能为空）"),
                    "en": optional_text("可选：英文名；null 清空"),
                    "category": optional_text("可选：分类；null 清空"),
                    "standard": optional_text("可选：标准号；null 清空"),
                    "clause": optional_text("可选：条款；null 清空"),
                    "status": { "type": "string", "enum": ["草稿", "待审核", "启用", "已停用"], "description": "状态，新建默认 草稿" },
                    "source": s("可选：来源，新建默认 项目自定义"),
                    "version": optional_text("可选：版本，默认 v0.1"),
                    "description": optional_text("可选：说明；null 清空"),
                    "keywords": { "type": "array", "items": { "type": "string" }, "description": "可选：关键词列表" },
                    "pins": symbol_pin_schema(),
                    "template": optional_text("可选：模板标识；null 清空"),
                    "elements": symbol_element_schema(),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_symbol",
            label: "预演删除符号",
            group: "write",
            description: "预演删除自定义符号（内置符号本身不可删；若自定义记录覆盖了内置符号，删除覆盖后恢复内置版本）。",
            schema: obj(
                &["id"],
                json!({
                    "id": s("自定义符号 id（先用 list_symbols 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_housing",
            label: "预演新增或修改护套",
            group: "write",
            description: "预演新增或修改护套（code 为件号，大小写不敏感匹配：已存在则只改传入字段，不存在则新建）。新增必须传 group、series、cavities（孔数 > 0）；护套专属字段只有 cavities / gender / sealing，不接受线径、额定电流或适配覆盖。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("件号（新增必填）"),
                    "group": optional_text("分组（新增必填，如 DG / 安普）；null 清空"),
                    "name": optional_text("名称；null 清空"),
                    "series": optional_text("系列（新增必填，如 6.3 / 2.8）；null 清空"),
                    "cavities": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "孔数（新增必填且 > 0；孔位定义按它生成）；null 清空" },
                    "gender": optional_text("公母：插头 / 插座 / 无线；null 清空"),
                    "sealing": optional_text("防护等级，如 IP67；null 清空"),
                    "remark": optional_text("备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_terminal",
            label: "预演新增或修改端子",
            group: "write",
            description: "预演新增或修改端子（code 为件号，大小写不敏感匹配：已存在则只改传入字段，不存在则新建）。新增必须传 group、series、wireMin（适用线径下限 mm²×100，如 0.35mm²=35）；端子专属字段只有 gender / wireMin / wireMax / ratedCurrentMa / fits，不接受孔数或防护等级。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("件号（新增必填）"),
                    "group": optional_text("分组（新增必填，如 DG / 安普）；null 清空"),
                    "name": optional_text("名称；null 清空"),
                    "series": optional_text("系列（新增必填，如 6.3 / 2.8）；null 清空"),
                    "gender": optional_text("公母：插头 / 插座；null 清空"),
                    "wireMin": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "适用线径下限（mm²×100；新增必填且 > 0）；null 清空" },
                    "wireMax": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "适用线径上限（mm²×100；可空表示开口）；null 清空" },
                    "ratedCurrentMa": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "额定电流（mA）；null 清空" },
                    "fits": { "type": "array", "items": { "type": "string" }, "description": "显式适配覆盖：只能配的护套件号列表（跨系列/跨分组也认）" },
                    "remark": optional_text("备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_seal",
            label: "预演新增或修改防水栓",
            group: "write",
            description: "预演新增或修改防水栓（code 为件号，大小写不敏感匹配：已存在则只改传入字段，不存在则新建）。新增必须传 group、series、wireMin（适用线径下限 mm²×100）；防水栓专属字段只有 wireMin / wireMax / fits，不接受孔数、公母或额定电流。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("件号（新增必填）"),
                    "group": optional_text("分组（新增必填，如 DG / 安普）；null 清空"),
                    "name": optional_text("名称；null 清空"),
                    "series": optional_text("系列（新增必填，如 6.3 / 2.8）；null 清空"),
                    "wireMin": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "适用线径下限（mm²×100；新增必填且 > 0）；null 清空" },
                    "wireMax": { "type": ["integer", "null"], "minimum": 0, "maximum": 4294967295u64, "description": "适用线径上限（mm²×100；可空表示开口）；null 清空" },
                    "fits": { "type": "array", "items": { "type": "string" }, "description": "显式适配覆盖：只能配的护套件号列表（跨系列/跨分组也认）" },
                    "remark": optional_text("备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_plug",
            label: "预演新增或修改盲堵",
            group: "write",
            description: "预演新增或修改盲堵（code 为件号，大小写不敏感匹配：已存在则只改传入字段，不存在则新建）。新增必须传 group、series；盲堵专属字段只有 fits（显式适配护套件号列表），不接受孔数、线径、额定电流或防护等级。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("件号（新增必填）"),
                    "group": optional_text("分组（新增必填，如 DG / 安普）；null 清空"),
                    "name": optional_text("名称；null 清空"),
                    "series": optional_text("系列（新增必填，如 6.3 / 2.8）；null 清空"),
                    "fits": { "type": "array", "items": { "type": "string" }, "description": "显式适配覆盖：只能配的护套件号列表（跨系列/跨分组也认）" },
                    "remark": optional_text("备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_save_other_connector_part",
            label: "预演新增或修改其它接插件物料",
            group: "write",
            description: "预演新增或修改接插件库中「其它」类别物料（支架、卡扣、密封圈等非护套/端子/防水栓/盲堵的件号）。新增必须传 group；只接受公共字段 code / group / name / series / remark，不接受类别专属规格字段。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("件号（新增必填）"),
                    "group": optional_text("分组（新增必填，如 DG / 安普）；null 清空"),
                    "name": optional_text("名称；null 清空"),
                    "series": optional_text("系列（可选）；null 清空"),
                    "remark": optional_text("备注；null 清空"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "plan_delete_connector_part",
            label: "预演删除接插件物料",
            group: "write",
            description: "预演删除接插件库中的指定件号。",
            schema: obj(
                &["code"],
                json!({
                    "code": s("件号（先用 search_connector_parts 查）"),
                    "note": change_note(),
                })
            ),
        },
        ToolDef {
            name: "apply_change_plan",
            label: "提交变更计划",
            group: "write",
            description: "提交一次已预览的变更计划：在锁内重读、检查数据指纹防止过期、重新校验后写入，并记录可撤销的变更集。",
            schema: obj(
                &["planId"],
                json!({ "planId": s("plan_* 工具返回的计划 id") })
            ),
        },
        ToolDef {
            name: "list_change_sets",
            label: "变更记录列表",
            group: "write",
            description: "列出最近通过 MCP 写入的变更集（可按 projectId / harnessId 筛选），包含摘要、时间和是否已撤销。",
            schema: obj(
                &[],
                json!({
                    "projectId": s("可选：只查某个项目"),
                    "harnessId": s("可选：只查某条线束"),
                    "limit": opt_limit(),
                    "offset": opt_offset(),
                })
            ),
        },
        ToolDef {
            name: "undo_change_set",
            label: "撤销变更集",
            group: "write",
            description: "撤销一次 MCP 变更：先确认当前数据仍是该次写入后的状态，再恢复到写入前快照；有冲突会拒绝覆盖。",
            schema: obj(
                &["changeSetId"],
                json!({ "changeSetId": s("变更集 id（从 apply_change_plan 或 list_change_sets 获取）") })
            ),
        },
    ]
}

pub fn group_of(tool_name: &str) -> Option<&'static ToolGroup> {
    let tool = all_tools().into_iter().find(|tool| tool.name == tool_name)?;
    GROUPS.iter().find(|group| group.id == tool.group)
}

/// 这个工具是否会改业务数据（`plan_*` 只生成内存计划，不算）。
pub fn is_mutating_tool(name: &str) -> bool {
    matches!(name, "apply_change_plan" | "undo_change_set")
}

pub fn visible_tools(caps: &PlatformCapabilities, writes_enabled: bool) -> Vec<ToolDef> {
    all_tools()
        .into_iter()
        .filter(|tool| {
            let group = GROUPS.iter().find(|group| group.id == tool.group);
            let requires_data_tools = group.map(|g| g.requires_data_tools).unwrap_or(false);
            let requires_write = group.map(|g| g.requires_write).unwrap_or(false);
            let platform_ok = caps.data_tools || !requires_data_tools;
            platform_ok && (!requires_write || writes_enabled)
        })
        .collect()
}

pub fn tool_allowed(caps: &PlatformCapabilities, writes_enabled: bool, name: &str) -> bool {
    visible_tools(caps, writes_enabled)
        .iter()
        .any(|tool| tool.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use carre_core::platform::{PlatformCapabilities, PlatformKind};

    #[test]
    fn android_hides_windows_only_data_tools() {
        let android = PlatformCapabilities::for_platform(PlatformKind::Android);
        let names: Vec<&str> = visible_tools(&android, false).iter().map(|t| t.name).collect();
        assert!(names.contains(&"list_projects"));
        assert!(!names.contains(&"list_templates"));
        assert!(!names.contains(&"get_page"));

        let windows = PlatformCapabilities::for_platform(PlatformKind::Windows);
        assert!(tool_allowed(&windows, false, "list_templates"));
        assert!(tool_allowed(&windows, false, "get_page_entry"));
    }

    #[test]
    fn every_tool_belongs_to_a_known_group() {
        for tool in all_tools() {
            assert!(GROUPS.iter().any(|group| group.id == tool.group), "{}", tool.name);
            assert!(!tool.label.trim().is_empty(), "{} 缺少中文名称", tool.name);
        }
    }

    #[test]
    fn write_tools_hidden_until_writes_enabled() {
        let windows = PlatformCapabilities::for_platform(PlatformKind::Windows);
        let off = visible_tools(&windows, false);
        assert_eq!(off.len(), 35);
        assert!(tool_allowed(&windows, false, "lookup_dj_connector_part"));
        assert!(tool_allowed(&windows, false, "lookup_amp_connector_part"));
        assert!(!tool_allowed(&windows, false, "apply_change_plan"));
        let on = visible_tools(&windows, true);
        assert_eq!(on.len(), 69);
        assert!(tool_allowed(&windows, true, "apply_change_plan"));
        assert!(tool_allowed(&windows, true, "plan_update_tree_segment"));
        assert_eq!(all_tools().len(), 69);
        let android = PlatformCapabilities::for_platform(PlatformKind::Android);
        assert_eq!(visible_tools(&android, false).len(), 29);
        assert_eq!(visible_tools(&android, true).len(), 63);
        assert!(tool_allowed(&android, false, "lookup_dj_connector_part"));
        assert!(tool_allowed(&android, false, "lookup_amp_connector_part"));
        for name in [
            "plan_create_connector",
            "plan_update_connector",
            "plan_add_pin",
            "plan_update_pin",
            "plan_create_wire",
            "plan_update_wire",
            "plan_create_device",
            "plan_update_device",
            "plan_delete_device",
            "plan_save_fuse",
            "plan_delete_fuse",
            "plan_save_ground",
            "plan_delete_ground",
            "plan_save_box",
            "plan_delete_box",
            "plan_save_code_book",
            "plan_delete_code_book",
            "plan_set_current_code_book",
            "plan_save_symbol",
            "plan_delete_symbol",
            "plan_save_housing",
            "plan_save_terminal",
            "plan_save_seal",
            "plan_save_plug",
            "plan_save_other_connector_part",
            "plan_delete_connector_part",
        ] {
            assert!(tool_allowed(&windows, true, name));
            assert!(tool_allowed(&android, true, name));
            assert!(!tool_allowed(&windows, false, name));
        }
    }
}

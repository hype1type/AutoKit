//! 数据模板：一套「这一页该录什么」的声明。
//!
//! 一个模板一个文件，落在 `carre/data/templates/<模板名>.json`。模板只描述
//! **形状**（有哪些块、什么类型、表格有哪些列），不装数据；数据在 `page.rs`。
//!
//! 两条硬规则写在代码里，界面上也要守住：
//!
//! 1. **键定下就不改**，只允许改显示名。键是数据的落点，改键等于迁移存量数据。
//! 2. **删块不删数据**。块从表单里消失只影响录入，值仍留在条目里，
//!    由 `page::Page::orphans` 报出来，想找回就再建一个同名的块。
//!
//! 表格的列定义刻意沿用现有零件规格 `表.列` 的字段名（键 / 表头 / 单位 /
//! 类型 / 对齐 / 宽度），这样 `specs::columns`、`specs::key_column` 一行都不用改
//! 就能读模板里定义的列。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::block::{BlockDef, BlockKind, BlockWidth};
use crate::paths;

/// 当前模板格式版本。将来改结构时拿它判断要不要迁移。
///
/// 真正的常量在 `crate::schema`（页面、模板的版本护栏都在那儿）；这里保留别名
/// 是因为本模块内部到处用它——**别在这里另起一个数值**。
pub const FORMAT_VERSION: u32 = crate::schema::TEMPLATE_VERSION;

fn version_default() -> u32 {
    FORMAT_VERSION
}

/// 一条校验结果。`Error` 挡保存，`Warn` 只提示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
}

/// 校验结果。模板页、数据页共用（页面的校验也用这套）。
#[derive(Clone, Debug)]
pub struct Problem {
    pub level: Level,
    pub text: String,
}

impl Problem {
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            text: text.into(),
        }
    }

    pub fn warn(text: impl Into<String>) -> Self {
        Self {
            level: Level::Warn,
            text: text.into(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.level == Level::Error
    }
}

/// 一个模板。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    #[serde(rename = "格式版本", default = "version_default")]
    pub version: u32,
    /// 稳定唯一 ID：**工具页靠它对模板，不靠名字**。
    ///
    /// 以前页面里存的是模板名（= 文件名主干），模板一改名，页面就指向空了，
    /// 打开只剩一堆「模板里没有这个键」的孤儿数据。ID 在创建时生成，改名不动，
    /// 老文件没有 ID 时由 `ensure_ids()` 补一个并写回（内部元数据，锁定的也写）。
    #[serde(rename = "ID", default)]
    pub id: String,
    /// 显示名，也用来当文件名。
    #[serde(rename = "名称", default)]
    pub name: String,
    #[serde(rename = "说明", default)]
    pub note: String,
    /// 默认单位，如 `mm`；块自己也可以覆盖。
    #[serde(rename = "单位", default)]
    pub unit: String,
    #[serde(rename = "块", default)]
    pub blocks: Vec<BlockDef>,
    /// 表定义（可选）。一条数据一张表，列定义在这里。
    #[serde(rename = "表", default, skip_serializing_if = "Option::is_none")]
    pub table: Option<TableDef>,
    /// 随工具页锁定：这一页录什么已经定死，模板本身不再允许改。
    ///
    /// 为什么要锁：工具页是拿来长期录数据的，字段中途变了，之前录的条目
    /// 就有一半对不上表单（键还在、显示位置变了），人对不上号。定死的成本
    /// 是「想改就新建一页」，收益是历史数据永远按同一张表显示。
    #[serde(rename = "锁定", default, skip_serializing_if = "is_false")]
    pub locked: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// 表定义，与现有零件规格 `表` 同构。
///
/// `行键列` 可以**留空**：那表示这张表的行键不固定，等新建条目时再挑一列
/// （记在 `Entry::key_column` 上）。同一张表可以一条条目按「规格代号」对行、
/// 另一条按「供应商」对行 —— 行键是「这一份数据怎么看」，不是表的形状。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableDef {
    /// 表名，如「尺寸」。规格那边按它找「尺寸」表。
    #[serde(rename = "键", default)]
    pub key: String,
    /// 行键列（哪一列是规格代号）。空 = 不固定，建条目时再选。
    #[serde(rename = "行键列", default)]
    pub key_column: String,
    /// 列不固定：模板只说「这页要一张表」，**列多少、列叫什么由每个条目自己定**。
    ///
    /// 开着的时候 `columns` 只是一份「初始列」——新建条目时拿来预填，
    /// 填完就是那一条自己的了，改列名 / 加列 / 删列都只影响那一条。
    /// 关着（默认）就是老行为：列定义一次，整页条目共用。
    #[serde(
        rename = "列不固定",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub open_columns: bool,
    #[serde(rename = "列", default)]
    pub columns: Vec<ColumnDef>,
    /// 统一列宽（像素）：所有**没单独写宽度**的列都用它。0 = 用默认 90。
    #[serde(rename = "统一列宽", default, skip_serializing_if = "is_zero")]
    pub default_col_width: f32,
    /// 行高（像素）：表格每一行的高度。0 = 用默认。
    #[serde(rename = "行高", default, skip_serializing_if = "is_zero")]
    pub row_height: f32,
    /// 显示表格线：格子和格子的分隔线。关掉就是「无线表格」，只有内容。
    #[serde(
        rename = "显示表格线",
        default = "default_true",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub show_grid: bool,
    /// 表格内容（每一格文字）的对齐方式。
    #[serde(
        rename = "内容对齐",
        default,
        skip_serializing_if = "TableAlign::is_left"
    )]
    pub align: TableAlign,
    /// 整栏：表格独占一行；非整栏（默认）：和其它「半栏」块并排。
    #[serde(rename = "整栏", default, skip_serializing_if = "std::ops::Not::not")]
    pub full_width: bool,
}

fn default_true() -> bool {
    true
}

/// 表格内容对齐方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl TableAlign {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "居中" | "中" => Self::Center,
            "居右" | "右" => Self::Right,
            _ => Self::Left,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "居左",
            Self::Center => "居中",
            Self::Right => "居右",
        }
    }

    pub fn is_left(&self) -> bool {
        *self == Self::Left
    }
}

impl Serialize for TableAlign {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for TableAlign {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d).map_err(serde::de::Error::custom)?;
        Ok(Self::parse(&raw))
    }
}

fn is_zero(value: &f32) -> bool {
    *value <= 0.0
}

impl Default for TableDef {
    fn default() -> Self {
        Self {
            key: String::new(),
            key_column: String::new(),
            open_columns: false,
            columns: Vec::new(),
            default_col_width: 0.0,
            row_height: 0.0,
            // 默认显示表格线、居左、非整栏 —— 跟 serde 缺省值一致，
            // 否则「新建后直接保存再读回」会前后不一致（`same_content` 判不等）。
            show_grid: true,
            align: TableAlign::Left,
            full_width: false,
        }
    }
}

impl TableDef {
    /// 列是不是由条目自己定。
    pub fn columns_open(&self) -> bool {
        self.open_columns
    }

    /// 行键是不是在模板里定死的。
    ///
    /// 列不固定时一律不算定死：这一条的列可能跟模板那份「初始列」完全不同，
    /// 模板里那个行键列名在条目里根本不存在。
    pub fn key_fixed(&self) -> bool {
        !self.open_columns && !self.key_column.trim().is_empty()
    }

    /// 这一列在这张表里吗（空串不算）。
    pub fn has_column(&self, key: &str) -> bool {
        !key.trim().is_empty() && self.columns.iter().any(|c| c.key == key)
    }

    /// 实际按哪一列对行：模板定了就用模板的；调用方再传入条目自己选的；
    /// 都没定就退回第一列（老行为，行还能对得上，只是不精确）。
    pub fn effective_key_column(&self, entry_choice: &str) -> String {
        self.effective_key_column_in(&self.columns, entry_choice)
    }

    /// 同上，但「有哪些列」由调用方给 —— 列不固定时一列可能只在某一条里有。
    pub fn effective_key_column_in(&self, columns: &[ColumnDef], entry_choice: &str) -> String {
        let key = self.key_column.trim();
        if self.key_fixed() && columns.iter().any(|c| c.key == key) {
            return key.to_string();
        }
        let choice = entry_choice.trim();
        if !choice.is_empty() && columns.iter().any(|c| c.key == choice) {
            return choice.to_string();
        }
        columns.first().map(|c| c.key.clone()).unwrap_or_default()
    }
}

/// 一列。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ColumnDef {
    #[serde(rename = "键", default)]
    pub key: String,
    /// 表头可以有多段（`["对边", "s max"]`），显示时用空格连起来。
    #[serde(rename = "表头", default)]
    pub header: Vec<String>,
    #[serde(rename = "单位", default)]
    pub unit: String,
    /// `文本` / `数值`。只影响对齐与显示，不拦录入。
    #[serde(rename = "类型", default)]
    pub kind: String,
    #[serde(rename = "对齐", default)]
    pub align: String,
    #[serde(rename = "宽度", default)]
    pub width: f32,
}

impl ColumnDef {
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_string(),
            ..Self::default()
        }
    }

    /// 表头文本：多段用空格连（与 `specs::columns` 的规则一致）。
    pub fn header_text(&self) -> String {
        let joined = self
            .header
            .iter()
            .map(|h| h.trim())
            .filter(|h| !h.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if joined.is_empty() {
            self.key.clone()
        } else {
            joined
        }
    }

    /// 转成现有规格 `表.列` 的形态。
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("键".to_string(), json!(self.key));
        if !self.header.is_empty() {
            map.insert("表头".to_string(), json!(self.header));
        }
        if !self.unit.is_empty() {
            map.insert("单位".to_string(), json!(self.unit));
        }
        if !self.kind.is_empty() {
            map.insert("类型".to_string(), json!(self.kind));
        }
        if !self.align.is_empty() {
            map.insert("对齐".to_string(), json!(self.align));
        }
        if self.width > 0.0 {
            map.insert("宽度".to_string(), json!(self.width));
        }
        Value::Object(map)
    }
}

impl TableDef {
    /// 转成现有规格 `表` 的形态，可以直接喂给 `specs::columns` / `specs::key_column`。
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        if !self.key.is_empty() {
            map.insert("键".to_string(), json!(self.key));
        }
        if !self.key_column.is_empty() {
            map.insert("行键列".to_string(), json!(self.key_column));
        }
        map.insert(
            "列".to_string(),
            Value::Array(self.columns.iter().map(|c| c.to_json()).collect()),
        );
        Value::Object(map)
    }

    /// 从现有规格的 `表` 结构读出来 —— 「把某条零件表的列存成模板」靠它。
    ///
    /// 逐列读、坏一列跳过一列：宁可少一列，也不要整张表的定义都读不进来。
    pub fn from_json(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let text = |key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let columns = map
            .get("列")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|c| serde_json::from_value::<ColumnDef>(c.clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            key: text("键"),
            key_column: text("行键列"),
            // 手写文件时认「列不固定」，缺省就是固定列
            open_columns: map
                .get("列不固定")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            columns,
            default_col_width: 0.0,
            row_height: 0.0,
            ..Self::default()
        })
    }
}

/// 新建模板时可选的起点。空模板太费劲，给两个常见的骨架省点手。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starter {
    /// 空模板。
    Blank,
    /// 标准条文：标准号 + 名称 + 正文 + 示意图 + 出处。
    Clause,
    /// 零件数据：名称 / 材料 / 备注 + 一张尺寸表。
    Part,
}

impl Template {
    /// 空模板，只有名字。
    pub fn blank(name: &str) -> Self {
        Self {
            version: FORMAT_VERSION,
            id: new_id(),
            name: name.trim().to_string(),
            note: String::new(),
            unit: String::new(),
            blocks: Vec::new(),
            table: None,
            locked: false,
        }
    }

    /// 按起点建一个能立刻录数据的模板。
    pub fn from_starter(name: &str, starter: Starter) -> Self {
        let mut t = Self::blank(name);
        match starter {
            Starter::Blank => {}
            Starter::Clause => {
                t.note = "标准条文：一条标准一份，正文用长文本".to_string();
                t.blocks = vec![
                    required_block("标准号", "标准号", BlockKind::Text),
                    required_block("标准名称", "标准名称", BlockKind::Text),
                    full_block("正文", "正文", BlockKind::LongText),
                    full_block("示意图", "示意图", BlockKind::Image),
                    link_block("出处", "出处"),
                ];
                t.table = None;
            }
            Starter::Part => {
                t.unit = "mm".to_string();
                t.note = "零件数据：一条零件一份，尺寸录在下面的表里".to_string();
                t.blocks = vec![
                    required_block("名称", "名称", BlockKind::Text),
                    BlockDef {
                        label: "材料".to_string(),
                        ..BlockDef::new("材料", BlockKind::Text)
                    },
                    full_block("备注", "备注", BlockKind::LongText),
                ];
                t.table = Some(TableDef {
                    key: "尺寸".to_string(),
                    key_column: "规格代号".to_string(),
                    open_columns: false,
                    columns: vec![
                        ColumnDef::new("规格代号"),
                        ColumnDef::new("基本尺寸"),
                        ColumnDef::new("公差"),
                    ],
                    default_col_width: 0.0,
                    row_height: 0.0,
                    ..TableDef::default()
                });
            }
        }
        t
    }

    /// 显示名；没名字时给个占位，免得列表上出现空行。
    pub fn title(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() {
            "未命名模板".to_string()
        } else {
            name.to_string()
        }
    }

    pub fn block(&self, key: &str) -> Option<&BlockDef> {
        self.blocks.iter().find(|b| b.key == key)
    }

    pub fn block_index(&self, key: &str) -> Option<usize> {
        self.blocks.iter().position(|b| b.key == key)
    }

    /// 起一个模板内不重复的键：`字段`、`字段2`、`字段3`……
    pub fn unique_key(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "字段" } else { base };
        let taken = |key: &str| self.blocks.iter().any(|b| b.key == key);
        if !taken(base) {
            return base.to_string();
        }
        let mut n = 2;
        loop {
            let candidate = format!("{base}{n}");
            if !taken(&candidate) {
                return candidate;
            }
            n += 1;
        }
    }

    /// 加一个块，返回它的下标。键按类型自动起（正文 / 示意图 / 参考链接…）。
    ///
    /// **模板编辑器不走这里**：界面上新块的键是「类型代号 + 序号」（`txt01` / `sel02`），
    /// 规则在 `ui/ui/blockKeys.ts`。这里是给用例和编程式建模板用的，保留中文可读的旧行为
    /// （键是内部标识，两套并存不冲突）。
    pub fn add_block(&mut self, kind: BlockKind) -> usize {
        let base = match kind {
            BlockKind::LongText => "正文",
            BlockKind::Image => "示意图",
            BlockKind::Link => "参考链接",
            BlockKind::Number => "数值",
            BlockKind::Date => "日期",
            BlockKind::Select => "选择",
            BlockKind::Heading => "小标题",
            BlockKind::Divider => "分隔线",
            BlockKind::Group(crate::block::GroupPreset::Select) => "选型",
            BlockKind::Group(crate::block::GroupPreset::Schematic) => "原理图",
            BlockKind::Group(crate::block::GroupPreset::Harness) => "线束",
            BlockKind::Group(crate::block::GroupPreset::Plain) => "分组",
            BlockKind::Table => "表格",
            BlockKind::Ref => "引用",
            _ => "字段",
        };
        let key = self.unique_key(base);
        let mut block = BlockDef::new(&key, kind.clone()).with_layout_defaults();
        // 显示名先按类型填：界面上不允许出现「键」这种内部名字顶在字段名上
        block.label = kind.as_str().to_string();
        // 预设自带子块：加一块 = 一次把成套字段铺开（用户还能逐个改）
        if let BlockKind::Group(preset) = kind {
            block.sub = preset.sub_blocks();
        }
        self.blocks.push(block);
        self.blocks.len() - 1
    }

    /// 内容是否一致（不比 `locked`）。
    ///
    /// 锁定模板的写盘守卫用它：内容没变就允许写（等于一次无害的重写），
    /// 内容变了才拒绝 —— 这样「创建时写入」和「后来误点保存」能区分开。
    pub fn same_content(&self, other: &Self) -> bool {
        self.name == other.name && self.blocks == other.blocks && self.table == other.table
    }

    /// 把第 `from` 个块挪到 `to` 位置。返回是否真的动了。
    pub fn move_block(&mut self, from: usize, to: usize) -> bool {
        if from >= self.blocks.len() || self.blocks.is_empty() {
            return false;
        }
        let to = to.min(self.blocks.len() - 1);
        if from == to {
            return false;
        }
        let block = self.blocks.remove(from);
        self.blocks.insert(to, block);
        true
    }

    pub fn remove_block(&mut self, index: usize) -> Option<BlockDef> {
        if index >= self.blocks.len() {
            return None;
        }
        Some(self.blocks.remove(index))
    }

    /// 体检。
    ///
    /// `Error` 只留给「会毁数据 / 读不出来」的三种：没名字、键非法、键重复；
    /// 剩下的都算提醒 —— 模板可以边用边完善，不该被校验卡住存不下草稿。
    pub fn validate(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push(Problem::error("模板还没有名字"));
        }

        let mut seen: Vec<(&str, usize)> = Vec::new();
        for (i, b) in self.blocks.iter().enumerate() {
            if let Err(msg) = BlockDef::check_key(&b.key) {
                out.push(Problem::error(format!("第 {} 个块：{msg}", i + 1)));
                continue;
            }
            if let Some(first) = seen
                .iter()
                .find(|(key, _)| *key == b.key.as_str())
                .map(|(_, n)| *n)
            {
                out.push(Problem::error(format!(
                    "「{}」这个键在第 {} 和第 {} 个块上重复了",
                    b.key,
                    first + 1,
                    i + 1
                )));
            } else {
                seen.push((b.key.as_str(), i));
            }

            if b.label.trim().is_empty() {
                if b.kind == BlockKind::Heading {
                    out.push(Problem::warn("有个小标题没写文字，会显示成它的键"));
                } else {
                    out.push(Problem::warn(format!(
                        "「{}」没写显示名，表单上会直接显示键",
                        b.key
                    )));
                }
            }
            if !b.kind.is_known() {
                out.push(Problem::warn(format!(
                    "「{}」的类型「{}」不认识，会按文字显示",
                    b.title(),
                    b.kind.as_str()
                )));
            }
            if b.kind == BlockKind::Select && b.options.iter().all(|o| o.trim().is_empty()) {
                out.push(Problem::warn(format!(
                    "「{}」是下拉，但还没有候选值",
                    b.title()
                )));
            }
            if b.kind == BlockKind::Select && b.width == BlockWidth::HALF && b.options.len() > 12 {
                out.push(Problem::warn(format!(
                    "「{}」有 {} 个候选值，单选下拉太长，考虑改成文字",
                    b.title(),
                    b.options.len()
                )));
            }
            if let BlockKind::Group(preset) = b.kind {
                check_group(&mut out, b, preset);
            }
        }

        if let Some(t) = &self.table {
            if t.columns_open() {
                // 列由条目自己定：模板里这份列只是「新建条目时预填什么」，
                // 一列都没有也完全合法 —— 条目里加就是了。
                if !t.key_column.trim().is_empty() {
                    out.push(Problem::warn(
                        "列不固定：模板里的行键不起作用，行键在每条数据里挑",
                    ));
                }
            } else {
                if t.columns.is_empty() {
                    out.push(Problem::warn("定义了表，但还没有列"));
                }
                if t.key_column.trim().is_empty() {
                    out.push(Problem::warn(
                        "表没定行键列：新建条目时再选，选之前按第一列对行",
                    ));
                } else if !t.columns.iter().any(|c| c.key == t.key_column) {
                    out.push(Problem::error(format!(
                        "行键列「{}」不在列定义里，行会对不上",
                        t.key_column
                    )));
                }
            }
            for (i, c) in t.columns.iter().enumerate() {
                if let Err(msg) = BlockDef::check_key(&c.key) {
                    out.push(Problem::error(format!("表第 {} 列：{msg}", i + 1)));
                }
            }
        }

        out
    }

    /// 有没有挡保存的问题。
    pub fn first_error(&self) -> Option<String> {
        self.validate()
            .into_iter()
            .find(Problem::is_error)
            .map(|p| p.text)
    }
}

/// 组块的自检：子键合法且组内唯一、子块只能是录入型。
///
/// 不检查子键与顶层块键是否重名 —— 子键的落点在组值对象里，和顶层是两个命名
/// 空间，重名不会串值。这一条要写下来，否则下次有人「顺手」加个全局去重，
/// 就把合法的模板判成错了。
fn check_group(out: &mut Vec<Problem>, block: &BlockDef, preset: crate::block::GroupPreset) {
    if block.sub.is_empty() {
        out.push(Problem::warn(format!(
            "「{}」是{}，但里面一个字段都没有",
            block.title(),
            preset.as_str()
        )));
        return;
    }
    let mut seen: Vec<&str> = Vec::new();
    for (i, sub) in block.sub.iter().enumerate() {
        if let Err(msg) = BlockDef::check_key(&sub.key) {
            out.push(Problem::error(format!(
                "「{}」里第 {} 个字段：{msg}",
                block.title(),
                i + 1
            )));
            continue;
        }
        if seen.contains(&sub.key.as_str()) {
            out.push(Problem::error(format!(
                "「{}」里有两个字段都叫「{}」，会互相覆盖",
                block.title(),
                sub.key
            )));
        } else {
            seen.push(sub.key.as_str());
        }
        if !sub.kind.is_group_child() {
            out.push(Problem::error(format!(
                "「{}」里的「{}」是「{}」，组里只放录入型字段（文字/数值/日期/下拉/链接/标签/附件）",
                block.title(),
                sub.title(),
                sub.kind.as_str()
            )));
        }
    }
}

fn required_block(key: &str, label: &str, kind: BlockKind) -> BlockDef {
    BlockDef {
        label: label.to_string(),
        required: true,
        ..BlockDef::new(key, kind)
    }
}

fn full_block(key: &str, label: &str, kind: BlockKind) -> BlockDef {
    BlockDef {
        label: label.to_string(),
        width: BlockWidth::FULL,
        ..BlockDef::new(key, kind)
    }
}

fn link_block(key: &str, label: &str) -> BlockDef {
    BlockDef {
        label: label.to_string(),
        ..BlockDef::new(key, BlockKind::Link)
    }
}

// ---- 拆出来的两块 ----
//
// 模板的结构与预设在本文件；文件读写和回收站各自一个子模块，
// `pub use` 出去以后外面照旧写 `template::load_template`。
mod recycle;
mod store;

pub use recycle::*;
pub use store::*;


#[cfg(test)]
#[path = "template_tests.rs"]
mod tests;

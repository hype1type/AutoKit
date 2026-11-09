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
            _ => "字段",
        };
        let key = self.unique_key(base);
        self.blocks
            .push(BlockDef::new(&key, kind).with_layout_defaults());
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
            if b.kind == BlockKind::Select && b.width == BlockWidth::Half && b.options.len() > 12 {
                out.push(Problem::warn(format!(
                    "「{}」有 {} 个候选值，单选下拉太长，考虑改成文字",
                    b.title(),
                    b.options.len()
                )));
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
        width: BlockWidth::Full,
        ..BlockDef::new(key, kind)
    }
}

fn link_block(key: &str, label: &str) -> BlockDef {
    BlockDef {
        label: label.to_string(),
        ..BlockDef::new(key, BlockKind::Link)
    }
}

// ---------------------------------------------------------------------------
// 文件读写
// ---------------------------------------------------------------------------

/// 模板列举用的一条摘要（列表上显示，不必为它读全部内容）。
#[derive(Clone, Debug)]
pub struct TemplateMeta {
    /// 文件名主干 —— 页面靠它引用模板。
    pub name: String,
    /// 模板里写的名称（可能跟文件名不同，手工改过文件时会这样）。
    pub title: String,
    pub blocks: usize,
    pub has_table: bool,
    pub note: String,
    /// 随工具页锁定（模板页只让看，不让改）。
    pub locked: bool,
    /// 读不出来的原因。有值就说明这个文件坏了，界面上该标红。
    pub error: Option<String>,
}

/// 把名字变成能当文件名的样子。
///
/// 用户会往名字里打 `/`、`:`、`"`，Windows 上这些字符建不出文件；
/// 一律换成下划线并去掉结尾的点和空格（Windows 会自己吃掉，导致找不到文件）。
pub fn safe_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("名字不能为空".to_string());
    }
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => out.push('_'),
            c if c.is_control() => out.push('_'),
            c => out.push(c),
        }
    }
    let out = out.trim_end_matches(['.', ' ']).to_string();
    if out.is_empty() {
        return Err("这个名字里全是不能用于文件名的字符".to_string());
    }
    if out.starts_with('.') {
        return Err("名字不能以「.」开头".to_string());
    }
    let mut chars: Vec<char> = out.chars().collect();
    if chars.len() > 60 {
        chars.truncate(60);
    }
    let name: String = chars.into_iter().collect();
    // Windows 的设备名不能当文件名，加个后缀绕开
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.iter().any(|r| name.eq_ignore_ascii_case(r)) {
        return Ok(format!("{name}_"));
    }
    Ok(name)
}

/// 模板文件路径（顺带挡住 `../` 这类路径穿越）。
pub fn template_path(name: &str) -> Result<PathBuf, String> {
    let file = safe_name(name)?;
    Ok(paths::templates_dir().join(format!("{file}.json")))
}

pub fn load_template(name: &str) -> Result<Template, String> {
    load_template_from(&template_path(name)?)
}

/// 一个新的模板 ID。
///
/// 不引 uuid：时间戳（纳秒）+ 进程内计数器已经够用 —— 同一毫秒内建两个模板
/// 也能分开，而且这个值只需要在本机的 `templates/` 目录里唯一。
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("t{nanos:x}-{seq:x}")
}

/// 给还没有 ID 的模板补一个并写回（老文件）。
///
/// 只在真的缺 ID 时写盘；写回绕开「锁定」检查 —— ID 是内部元数据，不是用户内容，
/// 锁定的模板（随工具页建的那种）也需要它。
pub fn ensure_ids() {
    let Ok(entries) = std::fs::read_dir(paths::templates_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(mut template) =
            serde_json::from_str::<Template>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if !template.id.trim().is_empty() {
            continue;
        }
        template.id = new_id();
        // 读不出来的（比本机新 / 校验不过）就算了：下一次正常的保存会带上 ID
        let _ = save_template_to_locked(&template, &path);
    }
}

/// 按 ID 找模板：返回（文件名主干, 模板）。
///
/// 认不出 ID 的模板跳过，不因为一个坏文件让整页打不开。
pub fn by_id(id: &str) -> Option<(String, Template)> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    let entries = std::fs::read_dir(paths::templates_dir()).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(template) = serde_json::from_str::<Template>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if template.id.trim() != id {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        return Some((stem, template));
    }
    None
}

/// 工具页该用哪个模板：**先按 ID**，ID 对不上（老数据 / ID 被手工删了）才退回按名字。
///
/// 返回（文件名主干, 模板）。名字那条路也要求模板真的存在 —— 宁可不给模板，
/// 也不要拿一份猜的模板把条目按错的块渲染出来。
pub fn resolve_for_page(page: &crate::page::Page) -> Option<(String, Template)> {
    if let Some(hit) = by_id(&page.template_id) {
        return Some(hit);
    }
    let name = page.template.trim();
    if name.is_empty() {
        return None;
    }
    let template = load_template(name).ok()?;
    Some((name.to_string(), template))
}

/// 从指定文件读模板。文件头带 BOM 也认（有人会用记事本改一下）。
pub fn load_template_from(path: &Path) -> Result<Template, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("模板读不出来：{e}"))?;
    let text = text.trim_start_matches('\u{feff}');
    let mut template: Template =
        serde_json::from_str(text).map_err(|e| format!("模板格式不对：{e}"))?;
    if template.name.trim().is_empty() {
        template.name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
    }
    // 版本守卫放在改名之后：报错时能说出模板的名字，而不是一个文件路径。
    // 比本机新的模板一律读不进来 —— 读不进来就不会被保存时降级写回（见 `schema`）。
    crate::schema::check(
        &format!("模板「{}」", template.name),
        template.version,
        FORMAT_VERSION,
    )?;
    Ok(template)
}

/// 存模板：先校验，再写临时文件改名。
///
/// 磁盘上那份如果已经「随工具页锁定」，内容又变了，这里拒绝覆盖 —— 界面会把
/// 按钮藏起来，但文件可能被别的途径写，落盘这一层守住才算数。
pub fn save_template(template: &Template) -> Result<PathBuf, String> {
    let _guard = crate::store::write_guard();
    save_template_locked(template)
}

/// 真正写盘（**调用方必须已经持有写锁**）。见 `crate::store`。
fn save_template_locked(template: &Template) -> Result<PathBuf, String> {
    if let Some(err) = template.first_error() {
        return Err(err);
    }
    let path = template_path(&template.name)?;
    check_not_locked(template, &path)?;
    save_template_to_locked(template, &path)?;
    Ok(path)
}

/// 磁盘上那份若已「随工具页锁定」、内容又变了，拒绝覆盖。
///
/// 界面会把按钮藏起来，但文件可能被别的途径写，落盘这一层守住才算数。
fn check_not_locked(template: &Template, path: &Path) -> Result<(), String> {
    if let Ok(existing) = load_template_from(path) {
        if existing.locked && !existing.same_content(template) {
            return Err(LOCKED_MESSAGE.to_string());
        }
    }
    Ok(())
}

/// 在写锁里做一次「读整份模板 → 你改 → 写回」，返回你给的返回值。
///
/// 与 `page::update` 同一个道理（见 `crate::store`）：改模板别自己 `load_template`
/// 了再 `save_template`，中间的空档足以让另一个命令插进来把整份覆盖掉。
///
/// 闭包返回 `Err` 时不写盘。闭包里**别**再调 `save_template`（锁不可重入）。
pub fn update<T>(
    name: &str,
    f: impl FnOnce(&mut Template) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = crate::store::write_guard();
    let old_path = template_path(name)?;
    let mut template = load_template(name)?;
    let before = serde_json::to_vec_pretty(&template).ok();
    let out = f(&mut template)?;
    // 改名叫另一个名字时要写到新路径，顺手把旧文件删掉（留着列表里会多一条）
    let saved = template_path(&template.name)?;
    let after =
        serde_json::to_vec_pretty(&template).map_err(|e| format!("模板序列化失败：{e}"))?;
    // 闭包没改内容就不写盘（同 `page::update`：别把修改时间顶新）
    if saved == old_path && before.as_deref() == Some(after.as_slice()) {
        return Ok(out);
    }
    let saved = save_template_locked(&template)?;
    if saved != old_path && old_path.exists() {
        let _ = std::fs::remove_file(&old_path);
    }
    Ok(out)
}

/// 锁定模板被改动时的统一说法。
pub const LOCKED_MESSAGE: &str = "这个模板随工具页锁定，不能改；要另一种字段就新建一个工具页";

pub fn save_template_to(template: &Template, path: &Path) -> Result<(), String> {
    let _guard = crate::store::write_guard();
    save_template_to_locked(template, path)
}

fn save_template_to_locked(template: &Template, path: &Path) -> Result<(), String> {
    crate::schema::refuse_downgrade(path, FORMAT_VERSION)?;
    let text =
        serde_json::to_string_pretty(template).map_err(|e| format!("模板序列化失败：{e}"))?;
    crate::catalog::write_atomic(path, format!("{text}\n").as_bytes())
}

/// 列出所有模板。坏文件也列出来（带 `error`），不能因为一个文件坏了就整页空白。
pub fn list_templates() -> Vec<TemplateMeta> {
    let dir = paths::templates_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.is_empty() || stem.ends_with(".tmp") {
            continue;
        }
        match load_template_from(&path) {
            Ok(t) => out.push(TemplateMeta {
                name: stem.to_string(),
                title: t.title(),
                blocks: t.blocks.len(),
                has_table: t.table.is_some(),
                note: t.note.clone(),
                locked: t.locked,
                error: None,
            }),
            Err(err) => out.push(TemplateMeta {
                name: stem.to_string(),
                title: stem.to_string(),
                blocks: 0,
                has_table: false,
                note: String::new(),
                locked: false,
                error: Some(err),
            }),
        }
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// 改名（同时改文件名）。有新模板同名时报错，不覆盖。
pub fn rename_template(old_name: &str, new_name: &str) -> Result<PathBuf, String> {
    let new_name = new_name.trim().to_string();
    // 改名同样是「读一整份 → 改 → 写到另一份」，也得在写锁里做：
    // 不然两个改名同时进行时会各自认为目标名没被占用，最后一个把前一个覆盖掉。
    update(old_name, |template| {
        if template.locked {
            // 页面靠名字引用模板：名字一改，那一页就指向空了
            return Err("这个模板随工具页锁定，名字也不能改".to_string());
        }
        let here = template_path(&template.name)?;
        let target = template_path(&new_name)?;
        if target != here && target.exists() {
            return Err(format!("已经有一个叫「{new_name}」的模板了"));
        }
        template.name = new_name.clone();
        Ok(())
    })?;
    template_path(&new_name)
}

/// 回收目录：`templates/.trash/`。
pub fn trash_dir() -> PathBuf {
    paths::templates_dir().join(".trash")
}

/// 回收站里的模板：带回「几块 / 有没有表」，列表上一眼看出是哪个。
pub fn trash_list() -> Vec<crate::trash::FileItem> {
    let mut items = crate::trash::list(&trash_dir());
    for item in &mut items {
        item.note = match load_template_from(&item.path) {
            Ok(t) => {
                let mut note = format!("{} 块", t.blocks.len());
                if t.table.is_some() {
                    note.push_str(" · 带表");
                }
                note
            }
            Err(_) => "读不出来".to_string(),
        };
    }
    items
}

/// 把回收站里的一份模板还原回 `templates/`，返回落地的模板名（文件名主干）。
pub fn restore_from_trash(item: &crate::trash::FileItem) -> Result<String, String> {
    let landed = crate::trash::restore(item, &paths::templates_dir())?;
    Ok(crate::trash::landed_name(&landed))
}

/// 永久删除回收站里的一份模板（不可恢复，界面先确认）。
pub fn purge_from_trash(item: &crate::trash::FileItem) -> Result<(), String> {
    crate::trash::purge(item)
}

/// 清空模板回收站：返回（份数, 字节）。
pub fn purge_all() -> Result<(usize, u64), String> {
    crate::trash::purge_dir(&trash_dir())
}

/// 删模板：挪进 `templates/.trash/` 而不是直接删 —— 模板被删了，引用它的页面
/// 只是「模板不存在」，文件还在，改回来就能接着用。
pub fn delete_template(name: &str) -> Result<PathBuf, String> {
    let path = template_path(name)?;
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("模板");
    let target = dir.join(format!("{stem}-{stamp}.json"));
    std::fs::rename(&path, &target).map_err(|e| format!("模板挪进回收目录失败：{e}"))?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Template {
        Template::from_starter("六角头螺栓 · 基本尺寸", Starter::Part)
    }

    /// 重键是最容易毁数据的一种错（后写的块会盖掉先写的值），必须挡住。
    #[test]
    fn duplicate_keys_are_errors() {
        let mut t = sample();
        t.add_block(BlockKind::Text);
        t.blocks.last_mut().unwrap().key = "名称".to_string();
        let problems = t.validate();
        assert!(problems
            .iter()
            .any(|p| p.is_error() && p.text.contains("重复")));
        assert!(t.first_error().is_some());
    }

    /// 没写显示名只是提醒，不挡保存（模板可以边用边完善）。
    #[test]
    fn blank_label_is_only_a_warning() {
        let mut t = sample();
        t.blocks[0].label.clear();
        let problems = t.validate();
        assert!(problems.iter().all(|p| !p.is_error()));
        assert!(problems.iter().any(|p| p.text.contains("显示名")));
    }

    /// 行键列不在列里 → 规格行永远匹配不上，属于会毁数据，挡保存。
    #[test]
    fn key_column_must_exist() {
        let mut t = sample();
        t.table.as_mut().unwrap().key_column = "不存在的列".to_string();
        assert!(t.first_error().is_some());
    }

    /// 行键列可以留空：那是「不固定的表」，建条目时再挑一列 —— 只提醒，不挡保存。
    #[test]
    fn key_column_may_stay_open() {
        let mut t = sample();
        t.table.as_mut().unwrap().key_column.clear();
        assert!(!t.validate().iter().any(Problem::is_error));
        assert!(t.validate().iter().any(|p| p.text.contains("行键列")));
        // 实际对行时：条目挑的优先，没挑退回第一列
        let table = t.table.as_mut().unwrap();
        assert_eq!(table.effective_key_column("公差"), "公差");
        assert_eq!(table.effective_key_column(""), "规格代号");
        // 模板定死了就不许条目改
        table.key_column = "规格代号".to_string();
        assert_eq!(table.effective_key_column("公差"), "规格代号");
    }

    /// 列不固定：模板一列都不写也合法（列留给条目自己定），行键一律不算定死。
    #[test]
    fn open_columns_needs_no_column_list() {
        let mut t = sample();
        {
            let table = t.table.as_mut().unwrap();
            table.open_columns = true;
            table.key_column.clear();
            table.columns.clear();
        }
        // 没有列、没有行键，但保存不该被挡
        assert!(!t.validate().iter().any(Problem::is_error));
        assert!(!t.table.as_ref().unwrap().key_fixed());

        // 模板里残留一个行键也只是提醒：列都在条目里，那个名字未必存在
        t.table.as_mut().unwrap().key_column = "规格代号".to_string();
        assert!(!t.table.as_ref().unwrap().key_fixed());
        assert!(t
            .validate()
            .iter()
            .any(|p| p.text.contains("行键在每条数据里挑")));
    }

    /// 「列不固定」只在开着的时候写进文件，老模板的格式一个字节都不变。
    #[test]
    fn open_columns_serializes_only_when_on() {
        let t = sample();
        let text = serde_json::to_string(&t.table.unwrap()).unwrap();
        assert!(!text.contains("列不固定"));

        let mut t = sample();
        t.table.as_mut().unwrap().open_columns = true;
        let text = serde_json::to_string(&t.table.unwrap()).unwrap();
        assert!(text.contains("\"列不固定\":true"));
    }

    /// 自动起的键要绕开已有的：连加三个「正文」应得到 正文 / 正文2 / 正文3。
    #[test]
    fn unique_keys_count_up() {
        let mut t = Template::blank("t");
        t.add_block(BlockKind::LongText);
        t.add_block(BlockKind::LongText);
        t.add_block(BlockKind::LongText);
        let keys: Vec<_> = t.blocks.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["正文", "正文2", "正文3"]);
    }

    /// 移动块：越界要夹住，原地不动返回 false。
    #[test]
    fn move_block_clamps() {
        let mut t = Template::blank("t");
        t.add_block(BlockKind::Text);
        t.add_block(BlockKind::Text);
        t.add_block(BlockKind::Text);
        let first = t.blocks[0].key.clone();
        assert!(t.move_block(0, 99));
        assert_eq!(t.blocks.last().unwrap().key, first);
        assert!(!t.move_block(1, 1));
        assert!(!t.move_block(9, 0));
    }

    /// 文件名里的非法字符要换掉，且不能靠 `.` 开头或结尾溜出目录。
    #[test]
    fn safe_names() {
        assert_eq!(safe_name("a/b:c").unwrap(), "a_b_c");
        assert_eq!(safe_name("  名称...  ").unwrap(), "名称");
        assert!(safe_name("../etc/passwd").is_err()); // 开头两个点
        assert!(safe_name("   ").is_err());
        assert_eq!(safe_name("CON").unwrap(), "CON_");
    }

    /// 模板存进去再读出来要一模一样（中文键名、表列都不许变形）。
    #[test]
    fn round_trips_through_file() {
        let dir = std::env::temp_dir().join("carre-test-template-roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.json");
        let mut t = sample();
        t.blocks[1].options = vec!["8.8".into(), "10.9".into()];
        t.blocks[1].kind = BlockKind::Select;
        save_template_to(&t, &path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"行键列\": \"规格代号\""));
        assert!(text.contains("\"占宽\": \"整栏\""));

        let back = load_template_from(&path).unwrap();
        assert_eq!(back.name, t.name);
        assert_eq!(back.blocks.len(), t.blocks.len());
        assert_eq!(back.blocks[1].kind, BlockKind::Select);
        assert_eq!(back.blocks[1].options, ["8.8", "10.9"]);
        assert_eq!(back.table.unwrap().columns.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 更新版写的模板：读不进来，而且要说清原因。
    ///
    /// 这条守的是数据安全：读不进来 = 不会被保存时降级写回（serde 会默默丢掉
    /// 不认识的字段，那才是真正的丢数据）。
    #[test]
    fn newer_format_is_refused_not_silently_downgraded() {
        let dir = std::env::temp_dir().join("carre-test-template-newer-version");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("未来模板.json");
        let mut value = serde_json::to_value(sample()).unwrap();
        value["格式版本"] = json!(FORMAT_VERSION + 7);
        value["未来字段"] = json!("别把我弄丢");
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let err = load_template_from(&path).expect_err("更新版的模板不许读进来");
        assert!(err.contains("更新版"), "{err}");
        // 报错点名用文件里的 `名称`（有就用它，没有才退回文件名）
        assert!(err.contains(&sample().name), "报错要说清是哪个模板：{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 现有零件规格的 `表` 结构要能直接当模板的列定义 —— 迁移存量数据靠它。
    #[test]
    fn table_def_reads_existing_spec_shape() {
        let value = json!({
            "键": "尺寸",
            "行键列": "规格代号",
            "列": [
                {"键": "规格代号", "表头": ["规格"]},
                {"键": "s", "表头": ["对边", "s max"], "单位": "mm", "宽度": 80}
            ],
            "行": [{"规格代号": "M12"}]
        });
        let table = TableDef::from_json(&value).unwrap();
        assert_eq!(table.key_column, "规格代号");
        assert_eq!(table.columns.len(), 2);
        assert_eq!(table.columns[1].header_text(), "对边 s max");
        // 转回去仍能被 specs 读：列键与表头都在
        let back = table.to_json();
        assert_eq!(back["行键列"], "规格代号");
        assert_eq!(back["列"][1]["宽度"], 80.0);
    }

    /// 空模板不该过一个有用模板的校验，但也不该报错。
    #[test]
    fn blank_template_is_legal() {
        let t = Template::blank("空白");
        assert!(t.first_error().is_none());
        assert!(t.validate().is_empty());
    }

    /// 锁定的模板：内容没变可以原样重写，改了就必须拒。
    #[test]
    fn locked_template_refuses_content_change() {
        let dir = std::env::temp_dir().join("carre-test-template-locked");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("页.json");

        let mut t = Template::from_starter("工具页模板", Starter::Part);
        t.locked = true;
        save_template_to(&t, &path).unwrap();

        // 原样再写一次：允许（load→比较→写）
        let existing = load_template_from(&path).unwrap();
        assert!(existing.locked);
        assert!(existing.same_content(&t));

        // 改了块：内容变了
        let mut changed = t.clone();
        changed.add_block(BlockKind::Text);
        assert!(!existing.same_content(&changed));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 排版块有键（会自动起名），但不进录入、也不该占数据键。
    #[test]
    fn layout_blocks_get_defaults() {
        let mut t = Template::blank("t");
        let index = t.add_block(BlockKind::Heading);
        assert_eq!(t.blocks[index].kind, BlockKind::Heading);
        assert!(t.blocks[index].bold);
        assert!(t.blocks[index].key.contains("小标题"));
        assert!(!t.blocks[index].is_input());
    }
}

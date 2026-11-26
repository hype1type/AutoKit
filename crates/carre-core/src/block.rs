//! 模板里「一个块」的类型与取值解释。
//!
//! 设计上把**声明**和**值**分开：模板声明块是什么类型（文字 / 长文本 / 图片 /
//! 链接 / 数值 / 日期 / 下拉），数据里只存 `键 → 值`，值是原样的 JSON。
//!
//! 分开的好处是「模板随便改，数据不丢」：
//!
//! - 一块从「文字」改成「长文本」，值还是同一个字符串，不用迁移；
//! - 把块从表单里删掉，值仍然躺在数据里（体检会报孤儿，见 `page::Page::orphans`）；
//! - 类型认不出来时按文字渲染并给提示，不因为一个笔误让整份模板打不开。
//!
//! 表格不在这里：一条数据一张表，列定义走 `template::TableDef`，
//! 与现有零件规格的 `表.列` 完全同构，可以直接互转。

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// 界面上能选的块类型，**按新增块下拉里的显示顺序**排。
///
/// 这是全项目唯一一份权威清单：命令层的 `block_kinds` 直接返回它，模板校验靠
/// `BlockKind::is_known` 判断，谁也别再手写一份数组。
///
/// 历史坑：这份常量曾经停在 `Parts` 之前没跟上 `BlockKind`，于是界面上「加不出
/// 标准件块」，而 core 的解析/校验/渲染其实都支持 —— 结果在命令层又抄了一份
/// 「我们扩展的类型」数组去补，最后变成两处白名单各说各话。
/// 现在由 `every_listed_kind_round_trips` / `block_kinds_covers_every_known_variant`
/// 两个用例把「常量 ↔ 枚举」钉在一起，漏一个就红。
pub const BLOCK_KINDS: &[&str] = &[
    // 要录入的字段
    "文字",
    "长文本",
    "数值",
    "日期",
    "下拉",
    "链接",
    "图片",
    "附件",
    "标准件",
    "标签",
    // 一次动作，结果写回某个块
    "判断",
    "复制",
    "脚本",
    "CATIA宏",
    "知识工程",
    "BOM清单",
    // 排版用的静态块
    "小标题",
    "分隔线",
];

/// 块类型。
///
/// `Unknown` 保留原串：模板是手写/别人的，出现没见过的类型时宁可原样留着、
/// 按文字显示，也不要静默改写成「文字」——那样下次保存就把人家的定义冲掉了。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BlockKind {
    #[default]
    Text,
    LongText,
    Number,
    Date,
    Select,
    Link,
    Image,
    /// 附件：一条记录上挂几个**文件**（图纸 PDF、STEP、DWG、检验报告…）。
    ///
    /// 值是路径数组，跟图片块同构；差别在「文件从哪来」由模板决定
    /// （[`AttachMode`]）：链接 = 只记绝对路径、文件留在原处；复制 = 拷进
    /// `data/pages/media/<页名>/` 并记相对路径。落盘逻辑见 `crate::attach`。
    Attach,
    /// 标准件引用：一条记录里挂几个**目录编号**（输入框搜「Q3」加一条，可以一直加）。
    ///
    /// 值是字符数组（`["Q320", "Q324"]`），跟图片 / 链接一样按列表处理；
    /// 只是录入界面不是文本框，而是「搜索 + 点一条 + 芯片列表」。
    Parts,
    /// 标签：一段文字按空格拆成一个个「标签按钮」，点一下就复制那一个。
    ///
    /// 值是**一段纯文本**（空格分隔），不是列表：录入时就是普通输入框，
    /// 空格一打就出一个新标签；换人接手、导出、存盘都和文字块一样，
    /// 不用为它单开一种数据形态。
    Tags,
    /// 动作块：比较两个块的内容是否一致，只出结论、不写数据。
    Judge,
    /// 动作块：把选中的几个块拷进剪贴板。
    Copy,
    /// 动作块：跑一个本地 .py，stdout 写回目标块。
    Script,
    /// 动作块：调 CATIA 进程内的 .catvbs 宏，结果按同名块写回。
    CatiaMacro,
    /// 动作块：读 CATIA 零件的参数（Python 读，结果存在块值里）。
    Kb,
    /// 动作块：读 CATIA 产品的**顶层一层**件，按零件号合并数量。
    ///
    /// 值是一份快照（读取时间 / 产品 / 零件行），不是手填的；只读顶层是有意的：
    /// 子装配当作一行（数量=实例数），不往下钻 —— 一钻就是全量展平，
    /// 几十层的总成读一次要等很久，而多数时候核对的正是「总成下面装了什么」。
    Bom,
    /// 排版块：只显示 `label` 作为分节标题，不占数据键、不进录入表单。
    Heading,
    /// 排版块：一条横线，把表单分成上下两段。
    Divider,
    Unknown(String),
}

impl BlockKind {
    /// 认字符串。空串按文字处理（老模板可能没写类型）。
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "" | "文字" | "文本" => Self::Text,
            "长文本" | "多行文字" => Self::LongText,
            "数值" | "数字" => Self::Number,
            "日期" => Self::Date,
            "下拉" | "单选" => Self::Select,
            "链接" | "网址" => Self::Link,
            "图片" | "图片组" => Self::Image,
            "附件" | "附件组" | "文件" | "文件组" | "attach" | "files" => Self::Attach,
            "标准件" | "标准件引用" | "零件" | "零件清单" => Self::Parts,
            "标签" | "标签组" | "tag" | "tags" => Self::Tags,
            "判断" | "对比" => Self::Judge,
            "复制" | "拷贝" => Self::Copy,
            "脚本" | "Python脚本" => Self::Script,
            "CATIA宏" | "catia宏" | "宏" => Self::CatiaMacro,
            "知识工程" | "参数读取" => Self::Kb,
            "BOM清单" | "BOM" | "bom" | "BOM表" | "明细" | "物料清单" => Self::Bom,
            "小标题" | "标题" | "分节" => Self::Heading,
            "分隔线" | "分割线" | "横线" => Self::Divider,
            other => Self::Unknown(other.to_string()),
        }
    }

    /// 写回模板文件时用的名字。
    pub fn as_str(&self) -> &str {
        match self {
            Self::Text => "文字",
            Self::LongText => "长文本",
            Self::Number => "数值",
            Self::Date => "日期",
            Self::Select => "下拉",
            Self::Link => "链接",
            Self::Image => "图片",
            Self::Attach => "附件",
            Self::Parts => "标准件",
            Self::Tags => "标签",
            Self::Judge => "判断",
            Self::Copy => "复制",
            Self::Script => "脚本",
            Self::CatiaMacro => "CATIA宏",
            Self::Kb => "知识工程",
            Self::Bom => "BOM清单",
            Self::Heading => "小标题",
            Self::Divider => "分隔线",
            Self::Unknown(raw) => raw,
        }
    }

    /// 要录入的字段（有输入框、有数据落点）。
    ///
    /// 小标题与分隔线是排版块：只影响长什么样，不占键、不进数据。
    pub fn is_input(&self) -> bool {
        !matches!(self, Self::Heading | Self::Divider)
    }

    /// 动作块：界面上是一颗按钮，不是输入框。
    ///
    /// 「有按钮」不等于「不受只读限制」—— 查看态照样要能看见它（见 AGENTS.md §2），
    /// 这里只用来决定录入界面给哪种控件。
    pub fn is_action(&self) -> bool {
        matches!(
            self,
            Self::Judge | Self::Copy | Self::Script | Self::CatiaMacro | Self::Kb | Self::Bom
        )
    }

    /// 录入时要给一块高的多行输入框。
    pub fn is_multiline(&self) -> bool {
        matches!(self, Self::LongText)
    }

    /// 值天然是一个列表（可以放多张图 / 多个附件 / 多个链接 / 多个标准件）。
    pub fn is_list(&self) -> bool {
        matches!(self, Self::Image | Self::Attach | Self::Link | Self::Parts)
    }

    /// 值是一段纯文本：能当条目标题，也能被「复制」块拷走。
    pub fn is_text_value(&self) -> bool {
        matches!(
            self,
            Self::Text | Self::LongText | Self::Number | Self::Date | Self::Select | Self::Link
        )
    }

    /// 是不是认得的类型（认不出的校验时提示一句）。
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown(_))
    }
}

impl Serialize for BlockKind {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for BlockKind {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d).map_err(D::Error::custom)?;
        Ok(Self::parse(&raw))
    }
}

/// 块在表单里占多宽。长文本、图片、表格一般是整栏，其余半栏两列排。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlockWidth {
    #[default]
    Half,
    Full,
}

impl BlockWidth {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "整栏" | "全宽" | "整行" => Self::Full,
            _ => Self::Half,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Half => "半栏",
            Self::Full => "整栏",
        }
    }
}

impl Serialize for BlockWidth {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for BlockWidth {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d).map_err(D::Error::custom)?;
        Ok(Self::parse(&raw))
    }
}

/// 附件块：文件怎么管。
///
/// 存在块的 `选项[0]` 里 —— 和「判断 / 复制 / 脚本」把参数塞进 `选项` 是同一套
/// 做法（core 只保证顺序，不解释内容），所以模板文件不用多一个字段。
///
/// 默认**链接**：不复制、不偷偷占人家硬盘。要「数据能跟着数据目录走」的模板
/// 自己选复制，代价写得明明白白。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachMode {
    /// 只记绝对路径，文件留在原地。
    #[default]
    Link,
    /// 拷进 `data/pages/media/<页名>/`，块里记相对路径。
    Copy,
}

impl AttachMode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "复制" | "拷贝" | "存一份" | "copy" | "Copy" | "COPY" => Self::Copy,
            _ => Self::Link,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Link => "链接",
            Self::Copy => "复制",
        }
    }

    /// 从块的选项里读；没配（老模板 / 手写的模板）= 链接。
    pub fn of(block: &BlockDef) -> Self {
        block
            .options
            .first()
            .map(|raw| Self::parse(raw))
            .unwrap_or_default()
    }
}

/// 内容的水平对齐。
///
/// 排版最常用的一项：标准号、数值常常居右，小标题居中，正文左对齐。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "中" | "居中" | "中对齐" | "center" => Self::Center,
            "右" | "右对齐" | "靠右" | "右端" | "right" => Self::Right,
            "左" | "左对齐" | "靠左" | "left" => Self::Left,
            _ => Self::Left,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "左",
            Self::Center => "中",
            Self::Right => "右",
        }
    }
}

impl Serialize for Align {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Align {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d).map_err(D::Error::custom)?;
        Ok(Self::parse(&raw))
    }
}

/// 字号档位。不直接存像素：换主题 / 换字体后按同一档位重算更稳。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontScale {
    Small,
    #[default]
    Normal,
    Large,
}

impl FontScale {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "小" | "小字" => Self::Small,
            "大" | "大字" => Self::Large,
            _ => Self::Normal,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "小",
            Self::Normal => "正常",
            Self::Large => "大",
        }
    }

    /// 界面上用的像素字号。
    pub fn px(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Normal => 13.5,
            Self::Large => 17.0,
        }
    }

    /// 单行输入框的高度：字大了框也要高，不然字被切。
    pub fn row_height(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Normal => 28.0,
            Self::Large => 34.0,
        }
    }

    /// 标签那一行的字号。比输入框里的字略小一档 —— 标签是给眼睛定位用的，
    /// 跟正文一样大反而糊成一片。但「小/正常/大」的比例要跟着走，
    /// 否则把一块改成大字，只有框里变大、上面的标签还是原样，看着像没生效。
    pub fn label_px(self) -> f32 {
        match self {
            Self::Small => 11.0,
            Self::Normal => 12.0,
            Self::Large => 14.5,
        }
    }
}

impl Serialize for FontScale {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for FontScale {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d).map_err(D::Error::custom)?;
        Ok(Self::parse(&raw))
    }
}

/// 一个块的声明。对应模板 JSON 里 `块` 数组的一项。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockDef {
    /// 数据落点，模板内唯一。**定下就不该改**：改键等于迁移存量数据。
    #[serde(rename = "键", default)]
    pub key: String,
    /// 表单上与列表上显示的名字；空则用键。
    #[serde(rename = "显示名", default)]
    pub label: String,
    #[serde(rename = "类型", default)]
    pub kind: BlockKind,
    /// 分节标题，同一组的块在表单里排在一块。
    #[serde(rename = "分组", default)]
    pub group: String,
    #[serde(rename = "占宽", default)]
    pub width: BlockWidth,
    #[serde(rename = "必填", default)]
    pub required: bool,
    /// 数值 / 文字的附带单位，如 `mm`。
    #[serde(rename = "单位", default)]
    pub unit: String,
    /// 下拉的候选值。
    #[serde(rename = "选项", default)]
    pub options: Vec<String>,
    /// 表单里输入框下方的灰色小字。
    #[serde(rename = "说明", default)]
    pub hint: String,
    /// 水平对齐（左 / 中 / 右）。表单里的输入框和只读显示都跟着走。
    #[serde(rename = "对齐", default)]
    pub align: Align,
    /// 字号档位（小 / 正常 / 大）。
    #[serde(rename = "字号", default)]
    pub size: FontScale,
    /// 加粗（小标题默认就该粗，所以放在块上而不是类型上）。
    #[serde(rename = "加粗", default)]
    pub bold: bool,
}

impl BlockDef {
    pub fn new(key: &str, kind: BlockKind) -> Self {
        Self {
            key: key.to_string(),
            label: String::new(),
            kind,
            ..Self::default()
        }
    }

    /// 显示名，没填就用键。
    pub fn title(&self) -> &str {
        let label = self.label.trim();
        if label.is_empty() {
            &self.key
        } else {
            label
        }
    }

    /// 这个块要不要录入（标题 / 分隔线只排版）。
    pub fn is_input(&self) -> bool {
        self.kind.is_input()
    }

    /// 新建块时按类型给一套合适的排版默认值。
    ///
    /// 这些默认值只是「省一次点击」，改模板时随时能改回去。
    pub fn with_layout_defaults(mut self) -> Self {
        match self.kind {
            BlockKind::Heading => {
                self.bold = true;
                self.size = FontScale::Large;
                self.width = BlockWidth::Full;
            }
            BlockKind::Divider => {
                self.width = BlockWidth::Full;
            }
            BlockKind::LongText | BlockKind::Image | BlockKind::Tags => {
                self.width = BlockWidth::Full;
            }
            // 附件一行一个文件（文件名 + 类型 + 操作），半栏挤不下
            BlockKind::Attach => self.width = BlockWidth::Full,
            // BOM 是四列表格（序号 / 零件号 / 名称 / 数量）
            BlockKind::Bom => self.width = BlockWidth::Full,
            // 数字靠右对齐是图纸表格里的老习惯（位数对得齐，一眼看得出量级）
            BlockKind::Number => self.align = Align::Right,
            _ => {}
        }
        self
    }

    /// 键是否合法。
    ///
    /// 键是 JSON 的落点，也是将来「块.子键」路径寻址的分隔依据，所以：
    /// 不能空、不能有首尾空格、不能带 `/` `\` `.` `:`（会让人误以为是路径）。
    pub fn check_key(key: &str) -> Result<(), String> {
        if key.trim().is_empty() {
            return Err("键不能为空".to_string());
        }
        if key != key.trim() {
            return Err("键的开头和结尾不能有空格".to_string());
        }
        if let Some(bad) = key
            .chars()
            .find(|c| matches!(c, '/' | '\\' | '.' | ':' | '\0') || c.is_control())
        {
            return Err(format!("键里不能出现「{bad}」"));
        }
        Ok(())
    }
}

/// 把存下来的值读成一行文字。
///
/// 列表标题、只读渲染、导出都走它：不假设类型，什么值都能读出一段人话。
pub fn as_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        // 16.0 显示成「16」：表里 13.5 和 16 混着看才顺眼
        Some(Value::Number(n)) => number_text(n),
        Some(Value::Bool(true)) => "是".to_string(),
        Some(Value::Bool(false)) => "否".to_string(),
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| as_text(Some(v)))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("、"),
        Some(other) => other.to_string(),
    }
}

/// 数字转文本：整数不带 `.0`，小数照原样。
fn number_text(number: &serde_json::Number) -> String {
    if let Some(value) = number.as_i64() {
        return value.to_string();
    }
    if let Some(value) = number.as_u64() {
        return value.to_string();
    }
    if let Some(value) = number.as_f64() {
        if value.fract() == 0.0 && value.abs() < 1e15 {
            return format!("{value:.0}");
        }
    }
    number.to_string()
}

/// 把值读成一组文字（图片、链接这类列表型块用）。
pub fn as_texts(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| as_text(Some(v)))
            .filter(|s| !s.is_empty())
            .collect(),
        other => {
            let text = as_text(other);
            if text.is_empty() {
                Vec::new()
            } else {
                vec![text]
            }
        }
    }
}

/// 把值读成数字。字符串形式的 `"12.5"` 也算 —— 老数据里常是手填的字符串。
pub fn as_number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().replace(',', "").parse::<f64>().ok(),
        _ => None,
    }
}

/// 值是否算「没填」。
///
/// 数值 0 不算空（0 往往是有意义的尺寸），空数组、纯空白字符串才算。
pub fn is_empty_value(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        Some(Value::Array(list)) => list.iter().all(|v| is_empty_value(Some(v))),
        Some(Value::Object(map)) => map.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 认不出的类型原样保留：不许被静默改写成「文字」。
    #[test]
    fn unknown_kind_round_trips_verbatim() {
        let raw = "\"富文本\"";
        let kind: BlockKind = serde_json::from_str(raw).unwrap();
        assert_eq!(kind, BlockKind::Unknown("富文本".to_string()));
        assert!(!kind.is_known());
        assert_eq!(serde_json::to_string(&kind).unwrap(), raw);
    }

    #[test]
    fn empty_kind_reads_as_text() {
        let kind: BlockKind = serde_json::from_str("\"\"").unwrap();
        assert_eq!(kind, BlockKind::Text);
    }

    /// 数组值读成「甲、乙」：列表里一行显示得下。
    #[test]
    fn arrays_join_for_display() {
        let value = json!(["a.png", "b.png"]);
        assert_eq!(as_text(Some(&value)), "a.png、b.png");
        assert_eq!(as_texts(Some(&value)).len(), 2);
    }

    /// 0 不是空，空数组才是空 —— 必填判断靠它。
    #[test]
    fn zero_is_not_empty() {
        assert!(!is_empty_value(Some(&json!(0))));
        assert!(is_empty_value(Some(&json!([]))));
        assert!(is_empty_value(Some(&json!("   "))));
        assert!(!is_empty_value(Some(&json!({"a": 1}))));
    }

    /// 字符串里的数字也算数值（老数据常是手填的）。
    #[test]
    fn whole_numbers_print_without_decimal_point() {
        // 表里 13.5 与 16 混排时，别出现「16.0」
        assert_eq!(as_text(Some(&json!(16.0))), "16");
        assert_eq!(as_text(Some(&json!(13.5))), "13.5");
        assert_eq!(as_text(Some(&json!(16))), "16");
    }

    #[test]
    fn numbers_from_strings() {
        assert_eq!(as_number(Some(&json!("12.5"))), Some(12.5));
        assert_eq!(as_number(Some(&json!(8))), Some(8.0));
        assert_eq!(as_number(Some(&json!("由工艺控制"))), None);
    }

    /// 键是 JSON 落点：空、带空格、带点的都不收。
    #[test]
    fn key_rules() {
        assert!(BlockDef::check_key("标准号").is_ok());
        assert!(BlockDef::check_key("").is_err());
        assert!(BlockDef::check_key(" 标准号 ").is_err());
        assert!(BlockDef::check_key("标准.号").is_err());
        assert!(BlockDef::check_key("标准/号").is_err());
    }

    /// 排版块（小标题 / 分隔线）不录入数据；其余都要。
    #[test]
    fn layout_blocks_have_no_value() {
        assert!(!BlockKind::parse("小标题").is_input());
        assert!(!BlockKind::parse("分隔线").is_input());
        assert!(BlockKind::parse("图片").is_input());
        assert!(BlockKind::parse("").is_input());
    }

    /// `BLOCK_KINDS` 里每一项都必须认得出、且写回去名字不变。
    ///
    /// 这条是防「常量漏了某个类型」的硬护栏：以前 `BLOCK_KINDS` 停在 `Parts` 之前，
    /// 模板编辑器里就加不出标准件块，命令层只好再手抄一份白名单去补。
    #[test]
    fn every_listed_kind_round_trips() {
        for name in BLOCK_KINDS {
            let kind = BlockKind::parse(name);
            assert!(kind.is_known(), "BLOCK_KINDS 里的「{name}」解析不出来");
            assert_eq!(kind.as_str(), *name, "「{name}」写回去换了名字");
            assert_eq!(
                serde_json::to_string(&kind).unwrap(),
                format!("\"{name}\""),
                "「{name}」存成文件不是这个名字"
            );
        }
    }

    /// 反过来：每种认得的类型都必须出现在 `BLOCK_KINDS` 里（不能只加枚举不加清单）。
    #[test]
    fn block_kinds_covers_every_known_variant() {
        let all = [
            BlockKind::Text,
            BlockKind::LongText,
            BlockKind::Number,
            BlockKind::Date,
            BlockKind::Select,
            BlockKind::Link,
            BlockKind::Image,
            BlockKind::Attach,
            BlockKind::Parts,
            BlockKind::Tags,
            BlockKind::Judge,
            BlockKind::Copy,
            BlockKind::Script,
            BlockKind::CatiaMacro,
            BlockKind::Kb,
            BlockKind::Bom,
            BlockKind::Heading,
            BlockKind::Divider,
        ];
        for kind in &all {
            assert!(
                BLOCK_KINDS.contains(&kind.as_str()),
                "「{}」是认得的类型，但没进 BLOCK_KINDS（界面上会加不出来）",
                kind.as_str()
            );
        }
        assert_eq!(
            all.len(),
            BLOCK_KINDS.len(),
            "BLOCK_KINDS 里有这个用例没覆盖到的项：{BLOCK_KINDS:?}"
        );
    }

    /// 动作块：界面上是按钮，不是输入框；但照样占数据键。
    #[test]
    fn action_kinds_are_marked() {
        for name in ["判断", "复制", "脚本", "CATIA宏", "知识工程", "BOM清单"] {
            let kind = BlockKind::parse(name);
            assert!(kind.is_action(), "「{name}」应该算动作块");
            assert!(kind.is_input(), "「{name}」占数据键，不能当排版块");
        }
        assert!(!BlockKind::parse("文字").is_action());
        assert!(!BlockKind::parse("标准件").is_action());
    }

    /// 对齐 / 字号存成中文，人改文件时读得懂；认不出的按默认值。
    #[test]
    fn layout_enums_round_trip() {
        assert_eq!(serde_json::to_string(&Align::Center).unwrap(), "\"中\"");
        assert_eq!(Align::parse("右对齐"), Align::Right);
        assert_eq!(Align::parse("乱写"), Align::Left);
        assert_eq!(serde_json::to_string(&FontScale::Large).unwrap(), "\"大\"");
        assert_eq!(FontScale::parse("小字"), FontScale::Small);
        assert_eq!(FontScale::parse(""), FontScale::Normal);
    }

    /// 新块按类型带默认排版：小标题又大又粗又整栏，数值靠右。
    #[test]
    fn layout_defaults_follow_kind() {
        let heading = BlockDef::new("分节", BlockKind::Heading).with_layout_defaults();
        assert!(heading.bold);
        assert_eq!(heading.size, FontScale::Large);
        assert_eq!(heading.width, BlockWidth::Full);

        let number = BlockDef::new("厚度", BlockKind::Number).with_layout_defaults();
        assert_eq!(number.align, Align::Right);
        // 数值默认还是半栏：两列并排看尺寸表更省地方
        assert_eq!(number.width, BlockWidth::Half);
    }

    /// 附件默认整栏（一行一个文件，半栏放不下），并且值按列表读。
    #[test]
    fn attachment_defaults_are_full_width_and_listed() {
        let attach = BlockDef::new("图纸", BlockKind::Attach).with_layout_defaults();
        assert_eq!(attach.width, BlockWidth::Full);
        assert!(attach.kind.is_list());
        assert!(attach.is_input());
        assert!(!attach.kind.is_action());
        // 别名：手写模板写「文件」也认
        assert_eq!(BlockKind::parse("文件"), BlockKind::Attach);
        assert_eq!(BlockKind::parse("files"), BlockKind::Attach);
    }

    /// 附件块的「怎么管文件」存在选项第一位；没配的按链接（不复制）。
    #[test]
    fn attach_mode_reads_first_option() {
        assert_eq!(AttachMode::of(&BlockDef::new("图纸", BlockKind::Attach)), AttachMode::Link);
        let mut copied = BlockDef::new("图纸", BlockKind::Attach);
        copied.options = vec!["复制".to_string()];
        assert_eq!(AttachMode::of(&copied), AttachMode::Copy);

        assert_eq!(AttachMode::parse("链接"), AttachMode::Link);
        assert_eq!(AttachMode::parse("拷贝"), AttachMode::Copy);
        assert_eq!(AttachMode::parse("乱写"), AttachMode::Link);
        assert_eq!(AttachMode::parse("").as_str(), "链接");
        assert_eq!(AttachMode::Copy.as_str(), "复制");
    }
}

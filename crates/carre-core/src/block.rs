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

pub use crate::block_group::GroupPreset;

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
    // 复合块：一份卡片里的若干子字段（值是一个对象），子字段由模板自己配置
    "组合块",
    // 一条记录里的一张表（列与行都在值里）
    "表格",
    // 一次动作，结果写回某个块
    "判断",
    "复制",
    "脚本",
    "CATIA宏",
    "知识工程",
    "BOM清单",
    "三维线束",
    // 引用：指向另一页某条目的某个块，读时取当前值
    "交叉引用",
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
    /// 组合块：一份卡片里的若干子字段，子字段由模板自己配置。
    ///
    /// 值是一个对象 `{子键: 值}`，子字段的形状由模板的 `子块` 声明 —— 和
    /// 「表格的列」一样，「有哪些字段」是模板的事，「填了什么」是数据的事。
    /// 旧的选型 / 原理图 / 线束 / 分组类型在读入时统一归一成组合块，已有子块原样保留。
    Group(GroupPreset),
    /// 表格：一条记录里的一张表。
    ///
    /// 值是 `{列: [ColumnDef], 行: [{...}]}`，**自包含**：列定义跟着这一条走，
    /// 所以一个模板里可以有多张表（导线表、接插件表…），互不干扰。
    /// 旧的模板级 `表` 不动，仍然是「这一页共用一张表」。
    Table,
    /// 交叉引用：指向另一页某一条的某一个块。
    ///
    /// 值是 `{页, 条目, 键, 文本, 时间}`：`条目` 是内部 id（找得准），
    /// `文本` 是当时读到的号（目标被删了还能显示「原 W-02」）。
    /// 显示时优先实时读目标，读不到才回落到快照 —— 见前端 `RefField.vue`。
    Ref,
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
    /// 动作块：读 CATIA 三维线束（几何线束 → 多分支 → 分支 → 束段）并汇总长度。
    Harness3D,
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
            "组合块" | "组合" | "分组" | "组" | "卡片" | "group" => {
                Self::Group(GroupPreset::Plain)
            }
            // 旧模板兼容：老类型读进来仍是组块，保存时统一归一成「组合块」，已有子块不丢。
            "选型" | "电器选型" | "器件选型" => Self::Group(GroupPreset::Select),
            "原理图" | "原理图信息" | "图纸信息" => Self::Group(GroupPreset::Schematic),
            "线束" | "线束信息" => Self::Group(GroupPreset::Harness),
            "表格" | "表格块" | "table" => Self::Table,
            "交叉引用" | "引用" | "ref" => Self::Ref,
            "判断" | "对比" => Self::Judge,
            "复制" | "拷贝" => Self::Copy,
            "脚本" | "Python脚本" => Self::Script,
            "CATIA宏" | "catia宏" | "宏" => Self::CatiaMacro,
            "知识工程" | "参数读取" => Self::Kb,
            "BOM清单" | "BOM" | "bom" | "BOM表" | "明细" | "物料清单" => Self::Bom,
            "三维线束" | "3D线束" | "三维线束块" | "harness3d" | "Harness3D" => Self::Harness3D,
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
            Self::Group(_) => "组合块",
            Self::Table => "表格",
            Self::Ref => "交叉引用",
            Self::Judge => "判断",
            Self::Copy => "复制",
            Self::Script => "脚本",
            Self::CatiaMacro => "CATIA宏",
            Self::Kb => "知识工程",
            Self::Bom => "BOM清单",
            Self::Harness3D => "三维线束",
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
            Self::Judge | Self::Copy | Self::Script | Self::CatiaMacro | Self::Kb | Self::Bom | Self::Harness3D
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

    /// 能不能当「组」的子字段。
    ///
    /// 组只装**录入型**字段：里面再套组会变成俄罗斯套娃（渲染、打印、导出都得
    /// 递归），表格和交叉引用各有自己的存储形状，塞进组里只会让「组」这一个
    /// 概念失去边界。图片也不进组 —— 一张卡片里放图，排版立刻失控。
    pub fn is_group_child(&self) -> bool {
        matches!(
            self,
            Self::Text
                | Self::LongText
                | Self::Number
                | Self::Date
                | Self::Select
                | Self::Link
                | Self::Tags
                | Self::Attach
        )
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

/// 块在 12 栏栅格里占几栏。长文本、图片、表格一般是整栏，其余半栏两列排。
///
/// **为什么是绝对栏数而不是「半 / 整」两档**：同一行的块要能按比例分宽
/// （拖两个块中间的分隔条），两档枚举表达不了 5:7 这种分法。
///
/// **12 栏是逻辑栅格，与设备无关**：屏幕上 12 等分、纸上（A4）也 12 等分，
/// 「所见即所得」才成立。基准是从老布局反推的 —— 老 `EntryForm` 是
/// `minmax(230px, 1fr)` 两列，一列 ≈ 228px；12 栏时一栏 ≈ 38px，半栏 6 栏
/// ≈ 228px、整栏 12 栏 = 整行。所以老模板升级后排版**一个像素都不变**。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockWidth(u8);

impl Default for BlockWidth {
    fn default() -> Self {
        Self::HALF
    }
}

impl BlockWidth {
    /// 栅格总栏数。
    pub const COLUMNS: u8 = 12;
    /// 最窄一档：2 栏（12 栏制下约 68px），够放一个纯数字输入框。
    ///
    /// 1 栏约 27px，连三位数的数字都显示不下、步进器的两个箭头也摆不开，
    /// 所以不再往下放开。需要更窄的只能是「这个块不该单独成块」——
    /// 该做的是改模板结构，不是把格子压成一条缝。
    pub const MIN: u8 = 2;
    pub const HALF: Self = Self(6);
    pub const FULL: Self = Self(12);

    /// 夹取到 `MIN..=COLUMNS`。手改文件写 0 或 40 都收进来，别让栅格撑破。
    pub fn new(cols: u8) -> Self {
        Self(cols.clamp(Self::MIN, Self::COLUMNS))
    }

    pub fn cols(self) -> u8 {
        self.0
    }

    pub fn is_full(self) -> bool {
        self.0 >= Self::COLUMNS
    }

    /// 从磁盘上的值读回来。两种写法都认：
    ///
    /// - 老词 `半栏` / `整栏`（还有更老的别名 `全宽` / `整行`）；
    /// - 新词 `7栏`、纯数字 `7`。
    ///
    /// 认不出的（含空串）退回半栏 —— 老代码就是这么兜的，行为不突变。
    pub fn parse(raw: &str) -> Self {
        let text = raw.trim();
        match text {
            "半栏" => return Self::HALF,
            "整栏" | "全宽" | "整行" => return Self::FULL,
            _ => {}
        }
        // "7栏" / "7" / "7 栏" 都当数字读
        let digits = text.trim_end_matches('栏').trim();
        match digits.parse::<u8>() {
            Ok(cols) => Self::new(cols),
            Err(_) => Self::HALF,
        }
    }

    /// 写回磁盘的样子。
    ///
    /// 6 / 12 故意写**老词**：这样绝大多数模板（只用到半栏 / 整栏）序列化后
    /// 与升级前一模一样，用户回滚到老版本也能正常打开。只有真拖成 5 / 7 / 9
    /// 这类值时，才写 `7栏` —— 老版本的 `parse` 认不出会退回半栏，是**降级**
    /// 而不是报错，不会整个模板打不开。
    pub fn to_text(self) -> String {
        match self.0 {
            6 => "半栏".to_string(),
            12 => "整栏".to_string(),
            cols => format!("{cols}栏"),
        }
    }
}

impl Serialize for BlockWidth {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_text())
    }
}

impl<'de> Deserialize<'de> for BlockWidth {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct WidthVisitor;

        impl serde::de::Visitor<'_> for WidthVisitor {
            type Value = BlockWidth;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("占宽：\"半栏\" / \"整栏\" / \"7栏\" / 数字 1-12")
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(BlockWidth::parse(v))
            }

            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(BlockWidth::new(v.min(u8::MAX as u64) as u8))
            }

            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(BlockWidth::new(v.clamp(0, u8::MAX as i64) as u8))
            }

            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
                Ok(BlockWidth::new(v.clamp(0.0, u8::MAX as f64) as u8))
            }
        }

        d.deserialize_any(WidthVisitor)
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
    /// 组块里的子字段（只有「选型 / 原理图 / 线束 / 分组」用）。
    ///
    /// 子字段的键只在组内唯一，落点是组值对象里的一个键 —— 与顶层块键不冲突，
    /// 所以组可以随便加、随便删，不影响别处的数据。
    /// 子块只许是录入型（见 `BlockKind::is_group_child`），不套组、不套表格。
    #[serde(rename = "子块", default, skip_serializing_if = "Vec::is_empty")]
    pub sub: Vec<BlockDef>,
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
                self.width = BlockWidth::FULL;
            }
            BlockKind::Divider => {
                self.width = BlockWidth::FULL;
            }
            BlockKind::LongText | BlockKind::Image | BlockKind::Tags => {
                self.width = BlockWidth::FULL;
            }
            // 附件一行一个文件（文件名 + 类型 + 操作），半栏挤不下
            BlockKind::Attach => self.width = BlockWidth::FULL,
            // BOM 是四列表格（序号 / 零件号 / 名称 / 数量）
            BlockKind::Bom | BlockKind::Harness3D => self.width = BlockWidth::FULL,
            // 表格块自己带表头，半栏横着放不下一张表
            BlockKind::Table => self.width = BlockWidth::FULL,
            // 组是一张卡片，挤半栏会把里面的下拉和附件压成一团
            BlockKind::Group(_) => self.width = BlockWidth::FULL,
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
#[path = "block_tests.rs"]
mod tests;


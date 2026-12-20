//! 组合块的历史预设内容（选型 / 原理图 / 线束）。
//!
//! 单独一个文件只为体积：`block.rs` 已经顶到行数上限，而这些内容是纯数据
//! （老模板里那几套「成套字段」长什么样）。界面上的字段类型已统一为「组合块」，
//! 这里保留预设是为了老模板兼容和 `block_presets` 历史命令。
//!
//! **这里是预设的唯一来源**：模板编辑器通过命令 `block_presets` 取它，
//! 前端不另抄一份（抄过的白名单都出过事，见 `block.rs` 顶部注释）。

use crate::block::{BlockDef, BlockKind};

/// 组合块的历史预设：三种「成套字段」的出厂内容。
///
/// 预设只决定**初始子块**，之后每个模板都能自己改（改显示名、加一块、删一块）。
/// 类型名写回模板时统一为「组合块」；老模板读进来仍能靠预设名恢复到对应子块。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupPreset {
    /// 通用分组：出厂不带子块，模板自己往里加。
    #[default]
    Plain,
    /// 电器选型：一个器件一张卡。
    Select,
    /// 原理图信息：一张图纸一张卡。
    Schematic,
    /// 线束信息：一条线束一张卡。
    Harness,
}

impl GroupPreset {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "选型" | "电器选型" | "器件选型" => Self::Select,
            "原理图" | "原理图信息" | "图纸信息" => Self::Schematic,
            "线束" | "线束信息" => Self::Harness,
            _ => Self::Plain,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "分组",
            Self::Select => "选型",
            Self::Schematic => "原理图",
            Self::Harness => "线束",
        }
    }

    /// 出厂子块。**这是唯一一份预设内容**：前端「加一块」时从后端拿，
    /// 不在界面上另抄一份（抄过的白名单都出过事，见 `BLOCK_KINDS` 的注释）。
    pub fn sub_blocks(self) -> Vec<BlockDef> {
        match self {
            Self::Plain => Vec::new(),
            Self::Select => select_blocks(),
            Self::Schematic => schematic_blocks(),
            Self::Harness => harness_blocks(),
        }
    }
}

fn text(key: &str, label: &str, unit: &str) -> BlockDef {
    let mut block = BlockDef::new(key, BlockKind::Text);
    block.label = label.to_string();
    block.unit = unit.to_string();
    block
}

fn number(key: &str, label: &str, unit: &str) -> BlockDef {
    let mut block = BlockDef::new(key, BlockKind::Number);
    block.label = label.to_string();
    block.unit = unit.to_string();
    block
}

fn select(key: &str, label: &str, options: &[&str]) -> BlockDef {
    let mut block = BlockDef::new(key, BlockKind::Select);
    block.label = label.to_string();
    block.options = options.iter().map(|s| s.to_string()).collect();
    block
}

fn attach(key: &str, label: &str, hint: &str) -> BlockDef {
    let mut block = BlockDef::new(key, BlockKind::Attach);
    block.label = label.to_string();
    block.hint = hint.to_string();
    block
}

/// 选型：一个器件的「认定信息」。参数只到能判「够不够用」的粒度，
/// 详细的电压降曲线、端子适配表留在厂家样本 / WPS 里，不往这儿搬。
fn select_blocks() -> Vec<BlockDef> {
    vec![
        {
            let mut b = text("件号", "件号", "");
            b.required = true;
            b.hint = "厂家件号或内部物料号，一器件一个".to_string();
            b
        },
        text("名称", "名称", ""),
        text("品牌", "品牌 / 厂家", ""),
        text("型号", "型号规格", ""),
        number("额定电压", "额定电压", "V"),
        number("额定电流", "额定电流", "A"),
        select(
            "防护等级",
            "防护等级",
            &["IP20", "IP54", "IP65", "IP67", "IP69K"],
        ),
        {
            let mut b = text("工作温度", "工作温度", "");
            b.hint = "如 -40~+85".to_string();
            b
        },
        {
            let mut b = BlockDef::new("认证", BlockKind::Tags);
            b.label = "认证".to_string();
            b
        },
        select("状态", "选型状态", &["已定", "待定", "停产", "禁选"]),
        {
            let mut b = text("替代料", "替代料", "");
            b.hint = "可替换的件号，一个一行也行".to_string();
            b
        },
        attach(
            "资料",
            "样本 / 数据手册",
            "厂家 PDF 或链接；点一下就用系统程序打开",
        ),
    ]
}

/// 原理图：一张图纸的「身份」。图上的回路明细留在图纸 / WPS 里，
/// 这里只记「这张图是哪张、属于哪个系统、电从哪来」。
fn schematic_blocks() -> Vec<BlockDef> {
    vec![
        {
            let mut b = text("图号", "图号", "");
            b.required = true;
            b
        },
        {
            let mut b = text("页次", "页次", "");
            b.hint = "如 3 或 B4，按你们图纸的习惯写".to_string();
            b
        },
        {
            let mut b = text("版本", "版本", "");
            b.hint = "如 A / B / C".to_string();
            b
        },
        select(
            "所属系统",
            "所属系统",
            &["电源", "灯光", "信号", "底盘", "CAN", "辅助"],
        ),
        {
            let mut b = text("电源来源", "电源来源", "");
            b.hint = "常电 / ACC / ON，取自哪个保险或配电盒".to_string();
            b
        },
        {
            let mut b = text("保护", "保护", "");
            b.hint = "保险或断路器规格".to_string();
            b
        },
        attach("图纸", "图纸文件", "PDF / DWG；导出 PDF 时只记文件名"),
        {
            let mut b = BlockDef::new("图注", BlockKind::LongText);
            b.label = "图注 / 说明".to_string();
            b
        },
    ]
}

/// 线束：一条线束的「身份」。导线明细（线号、两端、线径、长度）在 WPS 里，
/// 这里记线束本身和它对应的那张表。
fn harness_blocks() -> Vec<BlockDef> {
    vec![
        {
            let mut b = text("线束号", "线束号", "");
            b.required = true;
            b
        },
        {
            let mut b = BlockDef::new("适用车型", BlockKind::Tags);
            b.label = "适用车型".to_string();
            b.hint = "空格分开，一个车型一个标签".to_string();
            b
        },
        number("总长", "总长", "mm"),
        select(
            "包扎方式",
            "包扎方式",
            &["波纹管", "胶带", "编织网", "热缩管"],
        ),
        text("护套规格", "护套规格", ""),
        attach(
            "导线表",
            "导线表",
            "WPS 表格；点一下直接打开，导 PDF 时只记文件名",
        ),
        {
            let mut b = BlockDef::new("备注", BlockKind::LongText);
            b.label = "备注".to_string();
            b
        },
    ]
}

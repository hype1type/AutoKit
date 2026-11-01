//! 数据模板页：左边是模板列表，右边是这个模板的定义。
//!
//! 一个模板 = 一串「块」+ 可选的一张表。块决定录入表单上有什么
//! （文字 / 长文本 / 数值 / 日期 / 下拉 / 链接 / 图片），表决定多行数据
//! （尺寸表那种）有哪些列。
//!
//! 交互刻意跟「编辑目录条目」一个模子：列表只读，点一行才弹窗改。
//! 原因是键盘焦点是**扁平枚举**（`FocusTarget` 一个输入框一个变体），
//! 常驻在每行上的输入框数量随模板变化，扁平枚举扛不住；点行弹窗的输入框
//! 数量是固定的，稳，也跟别处手感一致。
//!
//! 两条规则在界面上也守着：
//! - 键能改，但改键不搬数据 —— 旧键的值仍留在条目里（体检会报孤儿），状态栏说清楚；
//! - 删块不删数据，只是不再出现在录入表单上。

use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, SharedString};

use carre_core::block::{Align, BlockDef, BlockKind, BlockWidth, FontScale};
use carre_core::template::{
    self, ColumnDef, Level, Problem, Starter, TableDef, Template, TemplateMeta,
};

use crate::editor::Editor;
use crate::state::{CarreApp, FocusTarget};
use crate::tools::pages::PAGE_PREFIX;
use crate::{theme, widgets};

pub const TOOL_TEMPLATE: &str = "template";

/// 「编辑块」弹窗。输入框固定四个，所以焦点能用扁平枚举。
pub struct BlockDialog {
    pub index: usize,
    pub label: Editor,
    pub key: Editor,
    pub unit: Editor,
    pub hint: Editor,
    pub kind: BlockKind,
    pub required: bool,
    pub width: BlockWidth,
    /// 排版三项：对齐 / 字号 / 加粗
    pub align: Align,
    pub size: FontScale,
    pub bold: bool,
}

/// 「编辑列」弹窗。
pub struct ColumnDialog {
    pub index: usize,
    pub key: Editor,
    pub header: Editor,
    pub unit: Editor,
    pub width: Editor,
}

pub struct TemplateState {
    pub loaded: bool,
    pub list: Vec<TemplateMeta>,
    /// 正在编辑的模板（内存里的副本，点保存才落盘）。
    pub current: Option<Template>,
    /// 打开时对应的文件名（主干）。改名 / 另存为要拿它跟新名字比。
    pub origin: String,
    pub name: Editor,
    pub note: Editor,
    /// 表的行键列（表存在时才有效）。
    pub key_column: Editor,
    /// 统一列宽（像素，0 = 用默认 90）。
    pub default_col_width: Editor,
    /// 行高（像素，0 = 用默认）。
    pub row_height: Editor,
    pub problems: Vec<Problem>,
    pub block: Option<BlockDialog>,
    pub column: Option<ColumnDialog>,
    /// 新建时的起点选择。
    pub starter_open: bool,
    pub confirm_delete: bool,
    /// 上次打开 / 保存时的样子，用来判断「有没有没存的东西」。
    /// 纯内存比较，不读盘。
    pub saved: Option<Template>,
    /// 表（列定义）里点过的那一行：只用来高亮。
    pub col_pick: Option<usize>,
}

impl Default for TemplateState {
    fn default() -> Self {
        Self {
            loaded: false,
            list: Vec::new(),
            current: None,
            origin: String::new(),
            name: Editor::new(false, ""),
            note: Editor::new(false, ""),
            key_column: Editor::new(false, ""),
            default_col_width: Editor::new(false, ""),
            row_height: Editor::new(false, ""),
            problems: Vec::new(),
            block: None,
            column: None,
            starter_open: false,
            confirm_delete: false,
            saved: None,
            col_pick: None,
        }
    }
}

impl TemplateState {
    /// 有没有未保存的改动：跟打开 / 保存时的快照比。纯内存，渲染时算不心疼。
    pub fn is_dirty(&self) -> bool {
        match (self.current.as_ref(), self.saved.as_ref()) {
            (Some(current), Some(saved)) => current != saved,
            // 没有快照（还没打开过）：有内容就算脏，提醒先保存
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// 当前模板是不是随工具页锁定（只能看，不能改）。
    pub fn locked(&self) -> bool {
        self.current.as_ref().map(|t| t.locked).unwrap_or(false)
    }
}

mod blocks_ops;
mod overlays;
mod panels;
mod table_ops;
mod templates_ops;

impl CarreApp {
    // ------------------------------------------------------------------
    // 状态
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 新建 / 保存 / 删除
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 块
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 表与列
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 界面
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 弹窗
    // ------------------------------------------------------------------
}

/// 行尾的小方块按钮（↑ ↓ ×）。行本身挂了点击，所以按钮必须 stop_propagation。
/// 表格里的一格：定宽 + 不换行 + 超长省略。
///
/// 表头换行会把整张表的行高撑开，一列数字跟着跳行，比窄一点更难看。
fn cell_text(width: f32, text: &str) -> gpui::Div {
    div()
        .w(px(width))
        .flex_none()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text.to_string())
}

/// 定宽 + 弱色 + 不换行（单位 / 宽度这类次要列）。
fn cell_mono(width: f32, text: &str) -> gpui::Div {
    cell_text(width, text).text_color(theme::c(theme::MUTED))
}

fn mini_button(id: impl Into<gpui::ElementId>, label: &str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(20.))
        .h(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .text_size(px(12.))
        .cursor_pointer()
        .text_color(theme::c(theme::MUTED))
        .hover(|s| {
            s.bg(theme::c(theme::ACCENT_SOFT))
                .text_color(theme::c(theme::ACCENT))
        })
        .child(label.to_string())
}

/// 块列表的表头行：显示名 / 键 / 类型 / 排版 / 必填。
fn template_block_head_row() -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .text_size(px(11.))
        .text_color(theme::c(theme::MUTED))
        .child(div().w(px(150.)).child("显示名"))
        .child(div().w(px(120.)).child("键（数据的落点）"))
        .child(div().w(px(52.)).child("类型"))
        .child(div().w(px(96.)).child("排版"))
        .child(div().w(px(32.)).child("必填"))
        .child(div().flex_1().child(""))
}

/// 弹窗表单左边那个固定宽的标签（「类型」「对齐」这一列）。
fn template_form_label(text: &'static str) -> gpui::Div {
    div()
        .w(px(56.))
        .text_size(px(12.))
        .text_color(theme::c(theme::MUTED))
        .child(text)
}

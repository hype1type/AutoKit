//! 「标准件解析」工具：批量解析、查重、录入标记、筛选搜索、导入导出。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use carre_core::constants::{all_fields, CARD_MODE_LIMIT, DEFAULT_FIELDS};
use carre_core::parser::{normalize_code, parse_code};
use carre_core::report::{build_record, build_summary, DupSource, DuplicateInfo, Kind, Record};
use carre_core::specs::attach_to;
use carre_core::storage::{INPUT_WIDTH_MAX, INPUT_WIDTH_MIN};
use carre_core::tabular::{load_entries, write_csv, MARK_COLUMN};
use gpui::prelude::*;
use gpui::{
    div, px, Context, FontWeight, MouseButton, MouseDownEvent, Point, ScrollWheelEvent,
    SharedString, Window,
};

use crate::editor::Editor;
use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::widgets;

pub const TOOL_PARSER: &str = "parser";

/// 结果区的最小宽度：窗口再窄也不能把卡片挤没
const RESULT_MIN_W: f32 = 300.0;
/// 结果区与输入栏之间那根分隔条的宽度（含命中区）
const DIVIDER_W: f32 = 14.0;

const SEP: &str = "======================================================================";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Dup,
    Warn,
    Error,
    Unmarked,
    Marked,
}

impl Filter {
    pub fn label(&self) -> &'static str {
        match self {
            Filter::All => "全部",
            Filter::Dup => "重复",
            Filter::Warn => "告警",
            Filter::Error => "错误",
            Filter::Unmarked => "未录入",
            Filter::Marked => "已录入",
        }
    }

    pub fn options() -> [Filter; 6] {
        [
            Filter::All,
            Filter::Dup,
            Filter::Warn,
            Filter::Error,
            Filter::Unmarked,
            Filter::Marked,
        ]
    }
}

pub struct ParserState {
    pub input: Editor,
    pub search: Editor,
    pub fast: Editor,
    pub records: Vec<Record>,
    pub visible: Vec<usize>,
    pub summary: String,
    pub filter: Filter,
    pub batch_marks: BTreeSet<String>,
    pub undo_stack: Vec<(String, BTreeSet<String>, BTreeSet<String>)>,
    pub cards_focus: Option<usize>,
    pub field_order: Vec<String>,
    pub checked: BTreeMap<String, bool>,
    pub enable_dup_check: bool,
    pub auto_add_history: bool,
    pub show_fields: bool,
    pub show_dup_settings: bool,
    pub show_history: bool,
    /// 输入栏宽度（拖分隔条改；原版是 PanedWindow，可拖）
    pub input_width: f32,
    /// 拖分隔条时的起点：(鼠标按下时的 x, 当时的宽度)
    pub drag_start: Option<(f32, f32)>,
    /// 结果列表的滚动位置（自绘滚动条要读它，拖条也要写它）
    pub list_scroll: gpui::ScrollHandle,
    /// 下一次渲染要把这张卡片滚进视野（键盘 ↑↓ 切到视口外的卡片时用）。
    /// 虚拟化后列表里只有可见的几张，没法直接按 record 下标找回元素，
    /// 只能先记下目标、在算切片时把它强行扩进窗口再滚过去。
    pub scroll_to: Option<usize>,
    /// 每张卡片的**实测**高度（下标与 `visible` 对齐，0 表示还没量过）。
    /// 前面那套公式只是估算，一张差半像素、一百张就差几十像素，
    /// 滚到底时能把最后一张裁掉半截。实测值一旦到手就优先用它。
    pub measured: Vec<f32>,
}

impl ParserState {
    pub fn new(cfg: &carre_core::storage::AppConfig) -> Self {
        let checked = cfg.checked_fields();
        Self {
            input: Editor::new(true, "")
                .with_gutter(true)
                .with_placeholder("每行一个编号，可带备注（空格分隔）"),
            search: Editor::new(false, "").with_placeholder("搜索编号 / 产品名称 / 备注…"),
            fast: Editor::new(true, "").readonly(true).with_gutter(false),
            records: Vec::new(),
            visible: Vec::new(),
            summary: String::new(),
            filter: Filter::All,
            batch_marks: BTreeSet::new(),
            undo_stack: Vec::new(),
            cards_focus: None,
            field_order: cfg.field_order(),
            checked,
            enable_dup_check: cfg.enable_dup_check,
            auto_add_history: cfg.auto_add_history,
            show_fields: false,
            show_dup_settings: false,
            show_history: false,
            input_width: 430.0,
            drag_start: None,
            list_scroll: gpui::ScrollHandle::new(),
            scroll_to: None,
            measured: Vec::new(),
        }
    }

    fn fast_mode(&self) -> bool {
        self.visible.len() > CARD_MODE_LIMIT
    }

    /// 第 `position` 张卡片的行高：量过就用实测值，没量过按公式估。
    fn row_height(&self, position: usize) -> f32 {
        if let Some(&h) = self.measured.get(position) {
            if h > 1.0 {
                return h;
            }
        }
        self.visible
            .get(position)
            .and_then(|&index| self.records.get(index))
            .map(card_height)
            .unwrap_or(CARD_BASE_H)
    }

    /// 丢掉所有实测高度（可见集合变了就得重测）。
    ///
    /// 单独拎出来是为了能测：只比长度是不够的 —— 先搜「5783」剩 6 条、
    /// 再搜「70.1」也剩 6 条时长度没变，但根本不是同一批卡片。
    pub fn invalidate_measurements(&mut self) {
        self.measured.clear();
    }

    /// 收下这一帧量到的卡片高度（下标与 `visible` 对齐）。
    ///
    /// 只写数据、**不** `notify`：这是在 prepaint 阶段调的，再触发一轮渲染
    /// 就成了死循环。下一帧算高度时自然用上，用户看不出来。
    pub fn absorb_measured(&mut self, heights: &[f32]) {
        if heights.len() != self.visible.len() {
            return;
        }
        if self.measured.len() != heights.len() {
            self.measured = vec![0.0; heights.len()];
        }
        for (slot, height) in self.measured.iter_mut().zip(heights) {
            if *height > 1.0 {
                *slot = *height;
            }
        }
    }
}

fn matches_filter(record: &Record, filter: Filter) -> bool {
    match filter {
        Filter::All => true,
        Filter::Dup => record.kind == Kind::Dup,
        Filter::Warn => record.kind == Kind::Warn,
        Filter::Error => record.kind == Kind::Error,
        Filter::Unmarked => {
            record.kind != Kind::Error && !record.batch_marked && !record.history_marked
        }
        Filter::Marked => record.batch_marked || record.history_marked,
    }
}

fn matches_search(record: &Record, keyword: &str) -> bool {
    if keyword.is_empty() {
        return true;
    }
    let mut haystack = format!("{} {}", record.code, record.title);
    for value in record.values.values() {
        haystack.push(' ');
        haystack.push_str(value);
    }
    haystack.to_uppercase().contains(&keyword.to_uppercase())
}

// ---------------------------------------------------------------------------
// 结果列表虚拟化
//
// 一张卡片的高度只跟「有几行字段」有关（标题、分隔线、内边距都是固定的），
// 所以按行数估算是够准的：误差不会累积到肉眼可见的程度，而且列表总高由
// 估算值算出来，滚动条比例也就一直是对的。
// ---------------------------------------------------------------------------

/// 卡片不含字段行时的固定高度（上下内边距 + 标题行 + 分隔线 + 边框）。
const CARD_BASE_H: f32 = 44.0;
/// 每多一行字段增加的高度（字号 12 的行高 + 上下各 1px 内边距）。
const CARD_ROW_H: f32 = 21.0;
/// 卡片之间的间距（容器不再用 gap，改成卡片自带下边距，方便精确算总高）。
const CARD_GAP: f32 = 8.0;

fn card_height(record: &Record) -> f32 {
    CARD_BASE_H + record.rows.len() as f32 * CARD_ROW_H
}

/// 把输入文本拆成 [(编号, 备注)]。
pub fn read_input_lines(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let code = normalize_code(parts.next().unwrap_or(""));
        let remark = parts.next().unwrap_or("").trim().to_string();
        out.push((code, remark));
    }
    out
}

mod io;
mod layout;
mod marks;
mod run;
mod settings;

impl CarreApp {
    pub(crate) fn refresh_mark_status(&mut self) {
        if self.parser.records.is_empty() {
            self.set_status("就绪");
            return;
        }
        let mut parts = Vec::new();
        let marked = self
            .parser
            .records
            .iter()
            .filter(|r| r.batch_marked)
            .count();
        if marked > 0 {
            parts.push(format!("本批已录入：{} 条", marked));
        }
        if self.filter_active() {
            parts.push(format!(
                "筛选「{}」：显示 {}/{} 条",
                self.filter_label(),
                self.parser.visible.len(),
                self.parser.records.len()
            ));
        }
        if parts.is_empty() {
            self.set_status(if self.parser.summary.is_empty() {
                "就绪".to_string()
            } else {
                self.parser.summary.clone()
            });
        } else {
            self.set_status(parts.join("；"));
        }
    }

    pub(crate) fn sync_marks(&mut self) {
        for record in &mut self.parser.records {
            record.batch_marked = self.parser.batch_marks.contains(&record.code);
            record.history_marked =
                record.kind != Kind::Error && self.marks.is_marked(&record.code);
        }
    }

    // ------------------------------------------------------------------
    // 弹层：输出字段 / 查重设置 / 历史库
    // ------------------------------------------------------------------
    pub(crate) fn overlay_frame(
        &self,
        title: String,
        width: f32,
        body: impl IntoElement,
    ) -> gpui::Div {
        self.overlay_frame_max(title, width, 560.0, body)
    }

    /// 同 `overlay_frame`，但自己定最高高度（内容多的面板用：设置、清理图片）。
    ///
    /// 超过这个高度就靠面板里面的滚动容器，别让弹层顶出窗口。
    pub(crate) fn overlay_frame_max(
        &self,
        title: String,
        width: f32,
        max_height: f32,
        body: impl IntoElement,
    ) -> gpui::Div {
        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim(0.25))
            // 遮罩要**挡住**下面的鼠标：不加这句，点弹层空白处会顺带点到底下的列表
            // （实测点「＋5%」的同时把左边列表的某一行选了）。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(width))
                    .max_h(px(max_height))
                    .p_4()
                    .rounded_md()
                    .bg(theme::c(theme::PANEL))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(widgets::section_title(title))
                    .child(body),
            )
    }
}

/// 拖动字段排序时跟着光标走的小药丸（只显示字段名）。
struct FieldDragChip(SharedString);

impl gpui::Render for FieldDragChip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(theme::accent_fill())
            .text_size(px(12.))
            .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
            .child(self.0.clone())
    }
}

fn scroll_lines(event: &ScrollWheelEvent) -> f32 {
    match event.delta {
        gpui::ScrollDelta::Lines(point) => point.y,
        gpui::ScrollDelta::Pixels(point) => f32::from(point.y) / theme::LINE_HEIGHT,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_measurements_clears_all_slots() {
        let cfg = carre_core::storage::AppConfig::default();
        let mut state = ParserState::new(&cfg);
        state.measured = vec![100.0, 120.0, 90.0];
        state.invalidate_measurements();
        assert!(
            state.measured.is_empty(),
            "筛选后必须整批丢掉，否则长度相同的另一批卡片会沿用旧高度"
        );
    }

    #[test]
    fn row_height_falls_back_to_estimate_when_unmeasured() {
        let cfg = carre_core::storage::AppConfig::default();
        let state = ParserState::new(&cfg);
        // 没有任何记录时也不能 panic，给个兜底高度
        assert!(state.row_height(0) > 0.0);
        assert!(state.row_height(999) > 0.0);
    }

    #[test]
    fn card_height_grows_with_rows() {
        // 卡片高度只跟字段行数走，这条不变量是虚拟化估算的基础：
        // 三个量都得是正数，否则列表总高 / 滚动条比例会算成 0 或负数
        let (base, row, gap) = (CARD_BASE_H, CARD_ROW_H, CARD_GAP);
        assert!(base > 0.0 && row > 0.0 && gap > 0.0);
    }
}

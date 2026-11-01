//! 数据页的渲染：条目列表、按模板生成的表单、只读正文、图片缩略图、表格。
//!
//! 从 `pages.rs` 拆出来的（那个文件原来 2800 行，改一处要滚半天）。

use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, SharedString};

use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::tools::template::TOOL_TEMPLATE;
use carre_core::template::ColumnDef;

use crate::widgets;

use super::*;

/// 每一列「按内容要多宽」：把草稿 / 条目里的文本捞出来，宽度规则交给 core。
///
/// 这里只负责「取文本」—— 条目里的值是各种 JSON 形态，得走 `block::as_text`；
/// 算术在 `carre_core::layout::column_needs` 里，有单测钉着。
fn column_needs(
    columns: &[ColumnDef],
    editing: bool,
    entry: Option<&carre_core::page::Entry>,
    draft: Option<&Draft>,
) -> Vec<f32> {
    let headers: Vec<String> = columns.iter().map(|column| column.header_text()).collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    if editing {
        if let Some(draft) = draft {
            rows = draft
                .table
                .iter()
                .map(|cells| cells.iter().map(|cell| cell.text.clone()).collect())
                .collect();
        }
    } else if let Some(entry) = entry {
        if let Some(items) = entry
            .table
            .as_ref()
            .and_then(|value| value.get("行"))
            .and_then(Value::as_array)
        {
            rows = items
                .iter()
                .map(|row| {
                    columns
                        .iter()
                        .map(|column| {
                            row.get(&column.key)
                                .map(|value| block::as_text(Some(value)))
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .collect();
        }
    }
    carre_core::layout::column_needs(&headers, &rows)
}

/// 一张表的展示偏好（整栏 / 列宽 / 行高 / 对齐 / 自适应列宽）。
pub(crate) struct TablePrefs {
    full_width: bool,
    col_width: f32,
    row_height: f32,
    align: carre_core::template::TableAlign,
    auto_width: bool,
}

/// 展示偏好怎么取：编辑态读草稿、只读读条目，都没定就退回模板默认。
fn table_prefs(
    def: &carre_core::template::TableDef,
    entry: Option<&carre_core::page::Entry>,
    draft: Option<&Draft>,
    editing: bool,
) -> TablePrefs {
    if editing {
        TablePrefs {
            full_width: draft
                .and_then(|d| d.table_full_width)
                .unwrap_or(def.full_width),
            col_width: draft
                .map(|d| d.table_col_width)
                .filter(|w| *w > 0.0)
                .unwrap_or(def.default_col_width),
            row_height: draft
                .map(|d| d.table_row_height)
                .filter(|h| *h > 0.0)
                .unwrap_or(def.row_height),
            align: draft.and_then(|d| d.table_align).unwrap_or(def.align),
            auto_width: draft.map(|d| d.table_auto_width).unwrap_or(false),
        }
    } else {
        TablePrefs {
            full_width: entry
                .map(|e| e.table_full_width(def))
                .unwrap_or(def.full_width),
            col_width: entry
                .map(|e| e.table_col_width(def))
                .unwrap_or(def.default_col_width),
            row_height: entry
                .map(|e| e.table_row_height(def))
                .unwrap_or(def.row_height),
            align: entry.map(|e| e.table_align(def)).unwrap_or(def.align),
            auto_width: entry.map(|e| e.table_auto_width).unwrap_or(false),
        }
    }
}

/// 渲染一张表要用到的全部「算好的东西」。
///
/// 以前这些值散在一个几百行的渲染函数里，改一处得上下翻；现在统一由
/// `CarreApp::table_view()` 算完，渲染用的几个小函数只读不写。
pub(crate) struct TableView {
    def: carre_core::template::TableDef,
    editing: bool,
    open_cols: bool,
    show_grid: bool,
    columns: Vec<ColumnDef>,
    widths: Vec<f32>,
    total: f32,
    full_width: bool,
    col_width: f32,
    row_height: f32,
    align: carre_core::template::TableAlign,
    auto_width: bool,
    key_now: String,
    key_effective: String,
    entry: Option<carre_core::page::Entry>,
}

/// 这一条实际用哪几列。
///
/// - 编辑态 + 列不固定 → 草稿里那几列（这一条自己的）；
/// - 编辑态 + 列固定 → 模板的列；
/// - 只读 → 条目里存下来的（列不固定时是它自己的，否则是模板的）。
fn table_columns(
    editing: bool,
    open_cols: bool,
    def: &carre_core::template::TableDef,
    template: &carre_core::template::Template,
    entry: Option<&carre_core::page::Entry>,
    draft: Option<&Draft>,
) -> Vec<ColumnDef> {
    if editing {
        if open_cols {
            draft
                .map(|draft| {
                    draft
                        .table_cols
                        .iter()
                        .map(|editor| {
                            let name = editor.text.trim().to_string();
                            ColumnDef {
                                header: vec![name.clone()],
                                key: name,
                                ..Default::default()
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            def.columns.clone()
        }
    } else {
        entry
            .map(|item| item.effective_columns(Some(template)))
            .unwrap_or_else(|| def.columns.clone())
    }
}

/// 表格最上面那行（表头）的外框：内边距 + 下边线。
///
/// 注意这里已经有 `px_2` 了，表头内容本身不能再加，否则比数据行右移 8px。
fn table_grid_header(header: gpui::Div, show_grid: bool) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .when(show_grid, |d| {
            d.border_b_1().border_color(theme::c(theme::BORDER))
        })
        .child(header)
}

/// 只读表格里的一行（还没放格子）：行高、表格线、行高亮。
fn table_row_line(
    index: usize,
    in_row: bool,
    show_grid: bool,
    row_height: f32,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(format!("page-table-row-{index}")))
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        // 统一行高：设了就用固定高，没设退回 py_1
        .when(row_height > 0.0, |d| d.h(px(row_height)))
        .when(row_height <= 0.0, |d| d.py_1())
        .when(show_grid, |d| {
            d.border_b_1().border_color(theme::c(theme::BORDER))
        })
        .when(in_row, |d| d.bg(theme::c(theme::ACCENT_SOFT)))
        .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
        .cursor_pointer()
}

/// 排版块（小标题 / 分隔线）：不占数据、不要输入框，直接画好返回。
fn field_decor(block: &BlockDef) -> Option<gpui::AnyElement> {
    match block.kind {
        BlockKind::Heading => Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .pt_2()
                .pb_1()
                .child(
                    div()
                        .w(px(3.))
                        .h(px(block.size.px() + 2.0))
                        .flex_none()
                        .rounded_xs()
                        .bg(theme::c(theme::ACCENT)),
                )
                .child(
                    div()
                        .text_size(px(block.size.px() + 1.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::c(theme::TEXT))
                        .child(block.title().to_string()),
                )
                .when(!block.hint.trim().is_empty(), |d| {
                    d.child(widgets::hint(block.hint.clone()))
                })
                .into_any_element(),
        ),
        BlockKind::Divider => Some(
            div()
                .py_1()
                .child(div().h(px(1.)).w_full().bg(theme::c(theme::BORDER)))
                .into_any_element(),
        ),
        _ => None,
    }
}

/// 输入区高度：长文本给足；图片块下面还要放缩略图，矮一点。
fn field_height(block: &BlockDef) -> f32 {
    if block.kind.is_multiline() || block.kind.is_list() {
        if block.kind == BlockKind::Image {
            64.0
        } else {
            104.0
        }
    } else {
        block.size.row_height()
    }
}

/// 标签与输入框是上下排还是左右排。
///
/// 半栏里标签放上面（并排两个字段时左边那 96px 的标签会把输入框挤没）；
/// 居左 + 常规字号才左右排。
fn field_stacked(block: &BlockDef, compact: bool) -> bool {
    compact || block.align != Align::Left || block.size != FontScale::Normal
}

/// 标签 + 单位/说明那一块。
///
/// 单位 / 说明这些小字单独一行：跟标签挤在同一个 flex 行里会把标签压窄，
/// 那样「居中」就变成在一条缝里居中，看着像没生效。
fn field_label_row(block: &BlockDef, compact: bool) -> gpui::Div {
    let stacked = field_stacked(block, compact);
    let label = if block.required {
        format!("{} *", block.title())
    } else {
        block.title().to_string()
    };
    let count_hint = if block.unit.trim().is_empty() {
        String::new()
    } else {
        format!("（{}）", block.unit)
    };
    let hint = if block.hint.trim().is_empty() {
        String::new()
    } else {
        block.hint.clone()
    };

    // 标签也吃排版：字号跟着档位走，加粗照做，对齐靠「占满这一格」才看得出来
    // —— 不占满时 `text_center` 在一个只有文字宽度的盒子里等于没效果。
    let label_div = div()
        .when(stacked, |d| d.w_full())
        .when(!stacked, |d| d.w(px(88.)).flex_none())
        .text_size(px(block.size.label_px()))
        .when(block.bold, |d| d.font_weight(gpui::FontWeight::BOLD))
        .text_color(theme::c(if block.bold {
            theme::TEXT
        } else {
            theme::MUTED
        }))
        .when(block.align == Align::Center, |d| d.text_center())
        .when(block.align == Align::Right, |d| d.text_right())
        .child(label);

    // 只有「标签在上」的排法才占满整格 —— 横排时右边还要留给输入框。
    let mut meta_row = div()
        .flex()
        .items_center()
        .gap_2()
        .flex_wrap()
        .when(stacked, |d| d.w_full())
        .when(stacked && block.align == Align::Center, |d| {
            d.justify_center()
        })
        .when(stacked && block.align == Align::Right, |d| d.justify_end());
    let has_meta = !count_hint.is_empty() || !hint.is_empty();
    if !count_hint.is_empty() {
        meta_row = meta_row.child(
            div()
                .text_size(px(11.))
                .text_color(theme::c(theme::HINT_TEXT))
                .child(count_hint),
        );
    }
    if !hint.is_empty() {
        meta_row = meta_row.child(
            div()
                .text_size(px(11.))
                .text_color(theme::c(theme::HINT_TEXT))
                .child(hint),
        );
    }

    if stacked {
        let mut col = div().flex().flex_col().gap_1().child(label_div);
        if has_meta {
            col = col.child(meta_row);
        }
        col
    } else {
        let mut line = div()
            .flex()
            .items_center()
            .gap_2()
            .child(label_div)
            .child(div().flex_1());
        if has_meta {
            line = line.child(meta_row);
        }
        line
    }
}

mod fields;
mod form;
mod list_panel;
mod table_view;

impl CarreApp {
    pub fn page_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(self.page_list_panel(cx))
            .child(self.page_form_panel(cx))
            .into_any_element()
    }
}

/// 缩略图的三个尺寸：图宽 / 图高 / 单元格宽（含边框）。
#[derive(Clone, Copy)]
pub(crate) struct ThumbGeom {
    thumb_w: f32,
    thumb_h: f32,
    cell_w: f32,
}

impl ThumbGeom {
    fn for_block(block: &BlockDef) -> Self {
        if block.width == BlockWidth::Full {
            Self {
                thumb_w: 360.0,
                thumb_h: 240.0,
                cell_w: 362.0,
            }
        } else {
            Self {
                thumb_w: 110.0,
                thumb_h: 74.0,
                cell_w: 112.0,
            }
        }
    }
}

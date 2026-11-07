//! 表格排版计算（不含界面）。
//!
//! 这些原本写在 `carre-app` 的渲染函数里：列宽估算、按内容自适应、最终列宽。
//! 它们**不碰 gpui**，只是纯算术，但放在 UI 层里就没法单测（本机合成鼠标
//! 事件进不了 gpui，渲染路径基本测不动）。搬到这里以后，宽度规则可以被
//! 普通单测钉住。
//!
//! 估算方式：不量真实字形（那要 `Window::text_system()`，还得每帧算），按
//! 「中文 11.5 px、西文 6 px」估。宁可宽一点也不要把内容压成省略号 —— 表头
//! 一换行整张表的行高都跟着跳，比窄一点更难看。

use crate::template::ColumnDef;

/// 单列宽度的默认值（模板和条目都没定的时候）。
pub const DEFAULT_COL_WIDTH: f32 = 90.0;
/// 内容自适应的下限：再窄就只能看到省略号了。
pub const MIN_AUTO_WIDTH: f32 = 56.0;
/// 编辑态 + 列不固定时的下限：表头格里有列名输入框 + 删列按钮。
pub const MIN_EDIT_WIDTH: f32 = 116.0;
/// 内容自适应的上限：再长就省略，别把整张表顶出屏幕。
pub const MAX_AUTO_WIDTH: f32 = 360.0;
/// 列与列之间的间距（渲染时是 `gap_2`）。
pub const COL_GAP: f32 = 8.0;

/// 一段文字大致要多宽：中文 11.5 px、西文 6 px，两边各留 8 px 内边距。
pub fn text_need(text: &str) -> f32 {
    // 字号 12px 下的实测近似：ASCII 约 6.6px、中文约 12.2px，两边各留 9px 内边距。
    // 以前估的是 6.0 / 11.5 + 16：`规格代号d` 算出 68px，实际文字要 67px，
    // 看着"刚好"，稍微长一点就被省略号吃掉半个字 —— 所以整体放宽一点。
    let mut need = 18.0f32;
    for ch in text.chars() {
        need += if ch.is_ascii() { 6.6 } else { 12.2 };
    }
    need
}

/// 每一列「按内容要多宽」：表头与这一列所有单元格里最长的那个。
///
/// `headers` 与 `rows` 是**已经取好的纯文本** —— 从条目 / 草稿里捞文本属于
/// UI 层的事（要处理各种 JSON 形态），这里只负责算。
///
/// 行比列短（数据缺列）时按已有格算；比列长（多出来的格）忽略。
pub fn column_needs(headers: &[String], rows: &[Vec<String>]) -> Vec<f32> {
    let mut needs: Vec<f32> = headers.iter().map(|header| text_need(header)).collect();
    for row in rows {
        for (col, cell) in row.iter().enumerate() {
            if let Some(slot) = needs.get_mut(col) {
                *slot = slot.max(text_need(cell));
            }
        }
    }
    needs
}

/// 表列宽：列自己写了宽度用它的，否则用模板的统一列宽，再没有才退回
/// `DEFAULT_COL_WIDTH`。
pub fn column_width(column: &ColumnDef, default_width: f32) -> f32 {
    if column.width > 0.0 {
        column.width
    } else if default_width > 0.0 {
        default_width
    } else {
        DEFAULT_COL_WIDTH
    }
}

/// 决定各列最终宽度的几个开关。
#[derive(Clone, Copy, Debug)]
pub struct WidthOpts {
    /// 这一条的「列宽」设置（0 = 用 `column_width` 自己的回退链）。
    pub col_width: f32,
    /// 「自适应列宽」开着：所有列都按内容定宽，忽略列宽数值。
    pub auto_width: bool,
    /// 编辑态。
    pub editing: bool,
    /// 列不固定（编辑态下表头格里有输入框和删列按钮，得留宽些）。
    pub open_cols: bool,
}

impl Default for WidthOpts {
    fn default() -> Self {
        Self {
            col_width: 0.0,
            auto_width: false,
            editing: false,
            open_cols: false,
        }
    }
}

/// 各列最终多宽。
///
/// - 「自适应列宽」开着，或首列 → 按内容算（`needs`），夹在 `MIN_*`～`MAX_AUTO_WIDTH`；
/// - 其余列一律跟随「列宽」设置（列自己的宽度 > 这一条的列宽 > 90）。
///
/// 首列总是自适应：它通常是编号 / 规格代号这类关键列，宽度写死要么挤要么
/// 留一大片空白。
pub fn table_widths(columns: &[ColumnDef], needs: &[f32], opts: WidthOpts) -> Vec<f32> {
    let floor = if opts.editing && opts.open_cols {
        MIN_EDIT_WIDTH
    } else {
        MIN_AUTO_WIDTH
    };
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            if opts.auto_width || index == 0 {
                needs
                    .get(index)
                    .copied()
                    .unwrap_or(floor)
                    .clamp(floor, MAX_AUTO_WIDTH)
            } else {
                let width = column_width(column, opts.col_width);
                if opts.editing && opts.open_cols {
                    width.max(MIN_EDIT_WIDTH)
                } else {
                    width
                }
            }
        })
        .collect()
}

/// 整张表的内容宽度：列宽总和 + 列间距。
///
/// 非整栏时表格就占这么宽（以前写死半宽，列少时右边空一大片）。
pub fn content_width(widths: &[f32]) -> f32 {
    widths.iter().sum::<f32>() + COL_GAP * (widths.len().saturating_sub(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(key: &str, width: f32) -> ColumnDef {
        ColumnDef {
            key: key.to_string(),
            header: vec![key.to_string()],
            width,
            ..ColumnDef::default()
        }
    }

    #[test]
    fn text_need_counts_wide_chars_double() {
        // 全是西文：18 + 6.6 * 4（f32 累加有尾差，按 0.01 比）
        assert!((text_need("M12x") - (18.0 + 6.6 * 4.0)).abs() < 0.01);
        // 中文比西文宽
        assert!(text_need("对边") > text_need("ab"));
        // 空串只剩内边距
        assert!((text_need("") - 18.0).abs() < 0.01);
    }

    #[test]
    fn column_needs_takes_longest_of_header_and_cells() {
        let headers = vec!["编号".to_string(), "名称".to_string()];
        let rows = vec![
            vec!["Q120".to_string(), "很长的名称要撑开这一列".to_string()],
            vec!["Q1".to_string(), "短".to_string()],
        ];
        let needs = column_needs(&headers, &rows);
        assert_eq!(needs.len(), 2);
        // 第一列按 "Q120"（4 个西文）撑开，比表头「编号」宽
        assert!(needs[0] >= text_need("Q120"));
        // 第二列按最长那行撑开
        assert_eq!(needs[1], text_need("很长的名称要撑开这一列"));
    }

    #[test]
    fn column_needs_tolerates_short_and_long_rows() {
        let headers = vec!["a".to_string(), "b".to_string()];
        // 第一行缺列、第二行多一列：都不能 panic，也不能改变列数
        let rows = vec![
            vec!["1".to_string()],
            vec!["2".to_string(), "3".to_string(), "多出来的".to_string()],
        ];
        let needs = column_needs(&headers, &rows);
        assert_eq!(needs.len(), 2);
        assert!(needs[0] >= text_need("2"));
        assert!(needs[1] >= text_need("3"));
    }

    #[test]
    fn column_width_falls_back_in_order() {
        // 列自己写了就用它的
        assert_eq!(column_width(&col("k", 150.0), 120.0), 150.0);
        // 没写就用模板的统一列宽
        assert_eq!(column_width(&col("k", 0.0), 120.0), 120.0);
        // 都没写才退回 90
        assert_eq!(column_width(&col("k", 0.0), 0.0), DEFAULT_COL_WIDTH);
    }

    #[test]
    fn first_column_is_auto_others_follow_setting() {
        let columns = vec![col("编号", 0.0), col("名称", 0.0), col("备注", 0.0)];
        // 首列内容很窄、第二列内容很长 —— 首列仍按内容（不被撑大），
        // 其余列只跟随「列宽」设置，不受内容影响。
        let needs = vec![40.0, 300.0, 300.0];
        let widths = table_widths(
            &columns,
            &needs,
            WidthOpts {
                col_width: 100.0,
                ..Default::default()
            },
        );
        assert_eq!(widths, vec![MIN_AUTO_WIDTH, 100.0, 100.0]);
    }

    #[test]
    fn auto_width_applies_to_every_column() {
        let columns = vec![col("编号", 0.0), col("名称", 0.0)];
        // 300 现在落在上限（360）以内，要用一个明确超上限的值才能验到 clamp
        let needs = vec![40.0, 500.0];
        let widths = table_widths(
            &columns,
            &needs,
            WidthOpts {
                col_width: 100.0,
                auto_width: true,
                ..Default::default()
            },
        );
        // 自适应下限 / 上限都生效
        assert_eq!(widths, vec![MIN_AUTO_WIDTH, MAX_AUTO_WIDTH]);
    }

    #[test]
    fn editing_with_open_columns_keeps_room_for_inputs() {
        let columns = vec![col("编号", 0.0), col("名称", 0.0)];
        let needs = vec![40.0, 20.0];
        let widths = table_widths(
            &columns,
            &needs,
            WidthOpts {
                col_width: 60.0,
                editing: true,
                open_cols: true,
                ..Default::default()
            },
        );
        assert_eq!(widths, vec![MIN_EDIT_WIDTH, MIN_EDIT_WIDTH]);
    }

    #[test]
    fn column_def_width_wins_over_auto_only_when_not_auto() {
        let columns = vec![col("a", 0.0), col("b", 200.0)];
        let needs = vec![60.0, 60.0];
        let widths = table_widths(
            &columns,
            &needs,
            WidthOpts {
                col_width: 100.0,
                ..Default::default()
            },
        );
        assert_eq!(widths[1], 200.0, "列自己写的宽度优先");
    }

    #[test]
    fn content_width_adds_gaps_between_columns_only() {
        assert_eq!(content_width(&[100.0]), 100.0);
        assert_eq!(content_width(&[100.0, 50.0]), 150.0 + COL_GAP);
        assert_eq!(content_width(&[]), 0.0);
    }
}

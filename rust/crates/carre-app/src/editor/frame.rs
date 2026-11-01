//! `CarreApp` 里「frame」这一块（从 editor.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl EditorFrame {
    pub(crate) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        if let Some(hook) = self.hook.as_ref() {
            hook(window, bounds, cx);
        }

        let lines: Vec<&str> = self.text.split('\n').collect();
        let starts = line_starts(&self.text);
        let line_index = starts
            .partition_point(|&s| s <= self.cursor)
            .saturating_sub(1);
        let col = self.cursor - starts[line_index];

        // 局部滚动修正：保证光标可见（编辑时 ensure_visible 已处理，
        // 这里兜住窗口尺寸变化的情况）。
        let view_h = f32::from(bounds.size.height);
        let mut scroll = self.scroll_y;
        let caret_top = line_index as f32 * self.line_height;
        if caret_top < scroll {
            scroll = caret_top;
        } else if caret_top + self.line_height > scroll + view_h {
            scroll = caret_top + self.line_height - view_h;
        }
        scroll = scroll.max(0.0);

        let gutter_w = if self.gutter { GUTTER_W } else { 0.0 };
        let text_x = bounds.origin.x + px(gutter_w + PAD_X);
        let avail = (f32::from(bounds.size.width) - gutter_w - PAD_X * 2.0).max(1.0);
        // 单行输入框：文字垂直居中（框高 26 或 34 都好看）
        let base_y = if self.multiline {
            PAD_Y
        } else {
            ((f32::from(bounds.size.height) - self.line_height) / 2.0).max(2.0)
        };
        let top = bounds.origin.y + px(base_y) - px(scroll);

        let selection = match self.anchor {
            Some(a) if a != self.cursor => Some((a.min(self.cursor), a.max(self.cursor))),
            _ => None,
        };

        let first = (scroll / self.line_height).floor().max(0.0) as usize;
        let visible = (view_h / self.line_height).ceil() as usize + 2;
        let last = (first + visible).min(lines.len());
        let show_caret = self.focused && caret_visible();

        for idx in first..last {
            let y = top + px(idx as f32 * self.line_height);
            let line = lines[idx];
            let shaped = self.shape_line(line, self.color, window);
            let dx = align_offset(self.align, avail, f32::from(shaped.width));
            let line_x = text_x + px(dx);
            let line_start = starts[idx];

            self.paint_selection(
                &shaped,
                line_start,
                line.len(),
                line_x,
                y,
                selection,
                window,
            );
            self.paint_gutter_number(idx, y, bounds, window, cx);
            let _ = shaped.paint(point(line_x, y), px(self.line_height), window, cx);
            self.paint_marked_underline(&shaped, line_start, line.len(), line_x, y, window);

            if show_caret && idx == line_index {
                self.paint_caret(&shaped, col, line.len(), line_x, y, window);
            }
        }

        if !show_caret || line_index >= last {
            // 光标不在可视区时也让输入法有个落点
            if self.caret_rect.get().size.width <= px(0.) {
                self.caret_rect.set(Bounds::new(
                    point(text_x, top),
                    gpui::size(px(2.0), px(self.line_height)),
                ));
            }
        }

        if self.text.is_empty() && !self.placeholder.is_empty() {
            self.paint_placeholder(bounds, text_x, base_y, avail, window, cx);
        }
    }

    /// 排一行字（一个 run，整行同色）。
    pub(crate) fn shape_line(
        &self,
        line: &str,
        color: gpui::Hsla,
        window: &mut Window,
    ) -> gpui::ShapedLine {
        let runs: Vec<TextRun> = if line.is_empty() {
            Vec::new()
        } else {
            vec![TextRun {
                len: line.len(),
                font: self.text_font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }]
        };
        window.text_system().shape_line(
            SharedString::from(line.to_string()),
            px(self.font_size),
            &runs,
            None,
        )
    }

    /// 选区底色（整行空行被选中时补一小段色块，免得看不出选中）。
    pub(crate) fn paint_selection(
        &self,
        shaped: &gpui::ShapedLine,
        line_start: usize,
        line_len: usize,
        line_x: Pixels,
        y: Pixels,
        selection: Option<(usize, usize)>,
        window: &mut Window,
    ) {
        let Some((sel_start, sel_end)) = selection else {
            return;
        };
        let line_end = line_start + line_len;
        let a = sel_start.max(line_start);
        let b = sel_end.min(line_end);
        if a < b {
            let x1 = shaped.x_for_index(a - line_start);
            let x2 = shaped.x_for_index(b - line_start);
            window.paint_quad(fill(
                Bounds::new(
                    point(line_x + x1, y),
                    gpui::size(px(f32::from(x2 - x1)), px(self.line_height)),
                ),
                theme::c(theme::SELECTION_BG),
            ));
        } else if sel_start <= line_start && sel_end >= line_end {
            // 整行为空也被选中
            window.paint_quad(fill(
                Bounds::new(point(line_x, y), gpui::size(px(4.0), px(self.line_height))),
                theme::c(theme::SELECTION_BG),
            ));
        }
    }

    /// 行号：右对齐着贴在左边栏里。
    pub(crate) fn paint_gutter_number(
        &self,
        idx: usize,
        y: Pixels,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.gutter {
            return;
        }
        let num = format!("{}", idx + 1);
        let shaped_num = window.text_system().shape_line(
            SharedString::from(num.clone()),
            px(self.font_size),
            &[TextRun {
                len: num.len(),
                font: self.text_font.clone(),
                color: theme::c(theme::MUTED),
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        );
        let width = shaped_num.width;
        let _ = shaped_num.paint(
            point(bounds.origin.x + px(GUTTER_W - 8.0) - width, y),
            px(self.line_height),
            window,
            cx,
        );
    }

    /// 输入法拼字：给这一段画下划线（代替系统的拼字显示）。
    pub(crate) fn paint_marked_underline(
        &self,
        shaped: &gpui::ShapedLine,
        line_start: usize,
        line_len: usize,
        line_x: Pixels,
        y: Pixels,
        window: &mut Window,
    ) {
        let Some((m_start, m_end)) = self.marked else {
            return;
        };
        let line_end = line_start + line_len;
        let a = m_start.max(line_start).min(line_end);
        let b = m_end.max(line_start).min(line_end);
        if a < b {
            let x1 = shaped.x_for_index(a - line_start);
            let x2 = shaped.x_for_index(b - line_start);
            window.paint_quad(fill(
                Bounds::new(
                    point(line_x + x1, y + px(self.line_height - 2.0)),
                    gpui::size(px(f32::from(x2 - x1)), px(1.5)),
                ),
                theme::c(theme::ACCENT),
            ));
        }
    }

    /// 光标（常亮那半拍由 `caret_visible` 定）。
    pub(crate) fn paint_caret(
        &self,
        shaped: &gpui::ShapedLine,
        col: usize,
        line_len: usize,
        line_x: Pixels,
        y: Pixels,
        window: &mut Window,
    ) {
        let x = shaped.x_for_index(col.min(line_len));
        let caret = Bounds::new(
            point(line_x + x, y + px(2.0)),
            gpui::size(px(1.5), px(self.line_height - 4.0)),
        );
        self.caret_rect.set(caret);
        window.paint_quad(fill(caret, theme::c(theme::ACTIVE_CARET)));
    }

    /// 空框里的提示文字。
    pub(crate) fn paint_placeholder(
        &self,
        bounds: Bounds<Pixels>,
        text_x: Pixels,
        base_y: f32,
        avail: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let shaped = window.text_system().shape_line(
            SharedString::from(self.placeholder.clone()),
            px(self.font_size),
            &[TextRun {
                len: self.placeholder.len(),
                font: self.text_font.clone(),
                color: theme::c(theme::MUTED),
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        );
        let dx = align_offset(self.align, avail, f32::from(shaped.width));
        let _ = shaped.paint(
            point(text_x + px(dx), bounds.origin.y + px(base_y)),
            px(self.line_height),
            window,
            cx,
        );
    }
}

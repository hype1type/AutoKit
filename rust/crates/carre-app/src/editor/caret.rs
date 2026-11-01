//! `CarreApp` 里「caret」这一块（从 editor.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl Editor {
    pub fn move_h(&mut self, delta: isize, extend: bool) {
        let target = if delta < 0 {
            Self::prev_boundary(&self.text, self.cursor)
        } else {
            Self::next_boundary(&self.text, self.cursor)
        };
        self.set_cursor(target, extend);
    }

    pub fn move_v(&mut self, delta: isize, extend: bool) {
        let starts = self.line_starts();
        let (line, col) = self.line_col();
        let target_line = (line as isize + delta).clamp(0, starts.len() as isize - 1) as usize;
        let start = starts[target_line];
        let end = Self::line_end(&starts, &self.text, target_line);
        let target = (start + col).min(end);
        // 落到字符边界上
        let target = if self.text.is_char_boundary(target) {
            target
        } else {
            Self::prev_boundary(&self.text, target)
        };
        self.set_cursor(target, extend);
    }

    pub fn move_home(&mut self, extend: bool) {
        let starts = self.line_starts();
        let (line, _) = self.line_col();
        self.set_cursor(starts[line], extend);
    }

    pub fn move_end(&mut self, extend: bool) {
        let starts = self.line_starts();
        let (line, _) = self.line_col();
        self.set_cursor(Self::line_end(&starts, &self.text, line), extend);
    }

    pub fn set_cursor(&mut self, pos: usize, extend: bool) {
        let pos = pos.min(self.text.len());
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = pos;
        self.ensure_visible();
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
    }

    /// 按下：光标落到 `index`，选区从这儿起。
    ///
    /// 这里用 `floor_boundary` 而不是 `prev_boundary`：`index` 是
    /// `index_for_point` 算出来的字符边界，落在「两个字的缝」上就该停在那儿；
    /// 用 `prev_boundary` 会习惯性往左退一格 —— 点哪儿都少选一个字。
    pub fn begin_select(&mut self, index: usize) {
        let index = self.floor_boundary(index);
        self.cursor = index;
        self.anchor = Some(index);
        self.drag_anchor = Some(index);
    }

    /// 拖动中：从按下的地方一直选到 `index`。
    pub fn extend_select(&mut self, index: usize) {
        let Some(anchor) = self.drag_anchor else {
            return;
        };
        let index = self.floor_boundary(index);
        self.anchor = Some(anchor);
        self.cursor = index;
        self.ensure_visible();
    }

    /// 松手：选区留着，只是不再跟鼠标走。
    pub fn end_select(&mut self) {
        self.drag_anchor = None;
    }

    /// 鼠标是不是正按着在选。
    pub fn selecting(&self) -> bool {
        self.drag_anchor.is_some()
    }

    /// 光标移动后保证它落在可视区（垂直方向）。
    pub fn ensure_visible(&mut self) {
        let height = self.viewport_h.get();
        if height <= 0.0 {
            return;
        }
        let (line, _) = self.line_col();
        let top = line as f32 * self.line_height;
        let bottom = top + self.line_height;
        if top < self.scroll_y {
            self.scroll_y = top;
        } else if bottom > self.scroll_y + height {
            self.scroll_y = bottom - height;
        }
        if self.scroll_y < 0.0 {
            self.scroll_y = 0.0;
        }
    }

    pub fn scroll_by(&mut self, delta_lines: f32) {
        self.scroll_y = (self.scroll_y + delta_lines * self.line_height).max(0.0);
    }
}

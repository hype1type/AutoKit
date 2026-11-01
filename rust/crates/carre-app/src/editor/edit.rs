//! `CarreApp` 里「edit」这一块（从 editor.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl Editor {
    // ------------------------------------------------------------------
    // 编辑
    // ------------------------------------------------------------------
    pub(crate) fn push_undo(&mut self) {
        self.undo.push((self.text.clone(), self.cursor));
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
    }

    pub(crate) fn delete_selection(&mut self) -> bool {
        if let Some((a, b)) = self.selection() {
            let (a, b) = self.clamp_range(a, b);
            self.text.replace_range(a..b, "");
            self.cursor = a;
            self.anchor = None;
            return true;
        }
        false
    }

    pub fn insert_text(&mut self, text: &str) {
        if self.readonly {
            return;
        }
        self.clamp_offsets();
        self.push_undo();
        self.delete_selection();
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = if self.multiline {
            text
        } else {
            text.replace('\n', " ")
        };
        self.text.insert_str(self.cursor, &text);
        self.cursor += text.len();
        self.anchor = None;
        self.marked = None;
        self.ensure_visible();
    }

    /// 用一段文字替换指定区间（输入法上屏 / 拼字都走这里）。
    ///
    /// `range` 为空串表示「输入法没给范围」：优先替换正在拼的那一段，
    /// 其次是选区，最后才是插在光标处 —— 三条来源对应 Windows IME 的三种
    /// 调用方式（GCS_COMPSTR / GCS_RESULTSTR / 直接文本）。
    ///
    /// 返回真正被替换的字节区间 `(start, end)`，拼字时用它记 `marked`。
    pub fn replace_range(&mut self, range: Option<(usize, usize)>, text: &str) -> (usize, usize) {
        if self.readonly {
            return (self.cursor, self.cursor);
        }
        let (raw_start, raw_end) = match range {
            Some((a, b)) => (a, b),
            None => match self.marked.take() {
                Some(m) => m,
                None => self.selection().unwrap_or((self.cursor, self.cursor)),
            },
        };
        let start = self.floor_boundary(raw_start.min(raw_end));
        let end = self.floor_boundary(raw_start.max(raw_end));
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = if self.multiline {
            text
        } else {
            text.replace('\n', " ")
        };
        if start == end && text.is_empty() {
            return (start, end);
        }
        self.push_undo();
        self.text.replace_range(start..end, &text);
        self.cursor = start + text.len();
        self.anchor = None;
        self.marked = None;
        self.ensure_visible();
        (start, self.cursor)
    }

    /// 输入法正在拼的字：插进去并记下这一段，下一次拼字整段替换。
    pub fn replace_marked(&mut self, range: Option<(usize, usize)>, text: &str) -> (usize, usize) {
        let span = self.replace_range(range, text);
        if !text.is_empty() {
            self.marked = Some(span);
        }
        span
    }

    pub fn unmark(&mut self) {
        self.marked = None;
    }

    pub fn backspace(&mut self) {
        if self.readonly {
            return;
        }
        // 先把手上的偏移全收进合法范围：输入法上屏、粘贴、外部改文本都可能让
        // 某次计算落在半个字或越界的位置。这里不兜住的话，下面一句
        // `replace_range` 会 panic —— release 一 panic 整个窗口就没了。
        self.clamp_offsets();
        if let Some(marked) = self.marked.take() {
            // 拼字中按退格：先撤拼的那一段，别动到正文
            let (a, b) = self.clamp_range(marked.0, marked.1);
            self.text.replace_range(a..b, "");
            self.cursor = a;
            self.anchor = None;
            self.ensure_visible();
            return;
        }
        self.push_undo();
        if self.delete_selection() {
            self.ensure_visible();
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let prev = Self::prev_boundary(&self.text, self.cursor);
        self.text.replace_range(prev..self.cursor, "");
        self.cursor = prev;
        self.ensure_visible();
    }

    pub fn delete_forward(&mut self) {
        if self.readonly {
            return;
        }
        self.clamp_offsets();
        self.push_undo();
        if self.delete_selection() {
            self.ensure_visible();
            return;
        }
        if self.cursor >= self.text.len() {
            return;
        }
        let next = Self::next_boundary(&self.text, self.cursor);
        self.text.replace_range(self.cursor..next, "");
        self.ensure_visible();
    }

    pub fn undo(&mut self) {
        if self.readonly {
            return;
        }
        if let Some((text, cursor)) = self.undo.pop() {
            self.text = text;
            self.cursor = cursor.min(self.text.len());
            self.anchor = None;
            self.marked = None;
            self.ensure_visible();
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.cursor = self.text.len();
        self.anchor = None;
        self.drag_anchor = None;
        self.marked = None;
        self.scroll_y = 0.0;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.anchor = None;
        self.drag_anchor = None;
        self.marked = None;
        self.scroll_y = 0.0;
    }
}

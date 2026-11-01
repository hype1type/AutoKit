//! `CarreApp` 里「offsets」这一块（从 editor.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl Editor {
    // ------------------------------------------------------------------
    // 位置计算
    // ------------------------------------------------------------------
    pub fn line_starts(&self) -> Vec<usize> {
        let mut starts = vec![0usize];
        for (i, b) in self.text.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        starts
    }

    pub fn line_col(&self) -> (usize, usize) {
        let starts = self.line_starts();
        let line = starts
            .partition_point(|&s| s <= self.cursor)
            .saturating_sub(1);
        (line, self.cursor - starts[line])
    }

    pub(crate) fn line_end(starts: &[usize], text: &str, line: usize) -> usize {
        match starts.get(line + 1) {
            Some(&next) => next.saturating_sub(1),
            None => text.len(),
        }
    }

    /// 前一个字符的起点。
    ///
    /// 自己先夹一遍：调用方给的 `i` 可能越界或落在汉字中间（光标被外部改过、
    /// 输入法给了奇怪的偏移），`s[..i]` 直接切会 panic。
    pub(crate) fn prev_boundary(s: &str, i: usize) -> usize {
        let mut i = i.min(s.len());
        while i > 0 && !s.is_char_boundary(i) {
            i -= 1;
        }
        s[..i].char_indices().last().map(|(j, _)| j).unwrap_or(0)
    }

    pub(crate) fn next_boundary(s: &str, i: usize) -> usize {
        let mut i = i.min(s.len());
        while i < s.len() && !s.is_char_boundary(i) {
            i += 1;
        }
        s[i..]
            .char_indices()
            .nth(1)
            .map(|(j, _)| i + j)
            .unwrap_or(s.len())
    }

    /// 把一对字节偏移收成「合法 + 字符边界 + 起点在前」的区间。
    pub(crate) fn clamp_range(&self, start: usize, end: usize) -> (usize, usize) {
        let a = self.floor_boundary(start);
        let b = self.floor_boundary(end);
        (a.min(b), a.max(b))
    }

    /// 光标 / 选区 / 拼字段全部夹回文本范围内（每次按键前先来一遍）。
    pub(crate) fn clamp_offsets(&mut self) {
        let len = self.text.len();
        self.cursor = self.floor_boundary(self.cursor.min(len));
        if let Some(anchor) = self.anchor {
            self.anchor = Some(self.floor_boundary(anchor.min(len)));
        }
        if let Some((a, b)) = self.marked {
            self.marked = Some((
                self.floor_boundary(a.min(len)),
                self.floor_boundary(b.min(len)),
            ));
        }
        if let Some(anchor) = self.drag_anchor {
            self.drag_anchor = Some(self.floor_boundary(anchor.min(len)));
        }
    }

    /// 往前找一个字符边界（被输入法/光标恰好落在汉字中间时兜住）。
    ///
    /// 不能借 `prev_boundary`：它内部要切 `s[..i]`，`i` 落在汉字中间时直接 panic。
    /// 输入法给的范围、鼠标点出来的位置都可能是半个字，这里必须自己一格一格退。
    pub(crate) fn floor_boundary(&self, index: usize) -> usize {
        let mut index = index.min(self.text.len());
        while index > 0 && !self.text.is_char_boundary(index) {
            index -= 1;
        }
        index
    }

    /// 当前选区（字节区间，已排序）。
    pub fn selection(&self) -> Option<(usize, usize)> {
        match self.anchor {
            Some(anchor) if anchor != self.cursor => {
                Some((anchor.min(self.cursor), anchor.max(self.cursor)))
            }
            _ => None,
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        self.selection().map(|(a, b)| self.text[a..b].to_string())
    }

    // ------------------------------------------------------------------
    // UTF-16 ↔ 字节（输入法接口要 UTF-16 偏移）
    // ------------------------------------------------------------------
    pub fn byte_to_utf16(&self, byte: usize) -> usize {
        let byte = byte.min(self.text.len());
        self.text[..byte].chars().map(|c| c.len_utf16()).sum()
    }

    pub fn utf16_to_byte(&self, index: usize) -> usize {
        let mut units = 0usize;
        for (byte, ch) in self.text.char_indices() {
            if units >= index {
                return byte;
            }
            units += ch.len_utf16();
        }
        self.text.len()
    }
}

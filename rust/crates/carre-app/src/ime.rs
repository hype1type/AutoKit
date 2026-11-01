//! 平台文本输入（含中文输入法）的接线。
//!
//! Windows 把「拼音串 / 上屏结果」通过 WM_IME_COMPOSITION 送给窗口，gpui 把它
//! 转成 `PlatformInputHandler` 的几个回调；这些回调最终落到实现了
//! `EntityInputHandler` 的视图上。所以中文能不能打，取决于两件事：
//!
//! 1. 有焦点的那一个输入框，在 paint 时调了 `window.handle_input`
//!    （见 `editor.rs` 的 `element_focused` 与 `state.rs` 设的钩子）；
//! 2. 视图实现了本文件这个 trait，并且偏移量按 **UTF-16** 算。
//!
//! 第 2 条最容易踩：gpui / Windows 的选区、拼字区间都是 UTF-16 单元数，
//! 而 `Editor` 内部是字节偏移 —— 一个汉字 3 字节、1 个 UTF-16 单元，
//! 直接拿两边混用，光标会跳到半个汉字中间（然后 panic）。

use std::ops::Range;

use gpui::{Context, EntityInputHandler, UTF16Selection, Window};

use crate::editor;
use crate::state::CarreApp;

impl EntityInputHandler for CarreApp {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let editor = self.editor_for(self.focus)?;
        let start = editor.utf16_to_byte(range_utf16.start);
        let end = editor.utf16_to_byte(range_utf16.end).max(start);
        *adjusted_range = Some(editor.byte_to_utf16(start)..editor.byte_to_utf16(end));
        Some(editor.text[start..end].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let editor = self.editor_for(self.focus)?;
        let (start, end) = editor.selection().unwrap_or((editor.cursor, editor.cursor));
        Some(UTF16Selection {
            range: editor.byte_to_utf16(start)..editor.byte_to_utf16(end),
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        // 这里是只读的 `&self`，所以不能走 `editor_for`（它要 &mut self）
        let editor = self.peek_editor(self.focus)?;
        let (start, end) = editor.marked?;
        Some(editor.byte_to_utf16(start)..editor.byte_to_utf16(end))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_for(self.focus) {
            editor.unmark();
        }
        self.on_editor_changed(cx);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        replacement_range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::env::var("CARRE_IME_DEBUG").is_ok() {
            crate::log_info!("[ime] 上屏 {:?}（焦点 {:?}）", text, self.focus);
        }
        editor::set_caret_visible(true);
        if let Some(editor) = self.editor_for(self.focus) {
            let range = replacement_range
                .map(|r| (editor.utf16_to_byte(r.start), editor.utf16_to_byte(r.end)));
            editor.replace_range(range, text);
        }
        self.on_editor_changed(cx);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::env::var("CARRE_IME_DEBUG").is_ok() {
            crate::log_info!("[ime] 标记组合串 {:?}（焦点 {:?}）", new_text, self.focus);
        }
        editor::set_caret_visible(true);
        if let Some(editor) = self.editor_for(self.focus) {
            let range =
                range_utf16.map(|r| (editor.utf16_to_byte(r.start), editor.utf16_to_byte(r.end)));
            editor.replace_marked(range, new_text);
        }
        self.on_editor_changed(cx);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: gpui::Bounds<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<gpui::Pixels>> {
        let editor = self.editor_for(self.focus)?;
        let caret = editor.caret_bounds();
        // 还没画过（size 为 0）就退回控件本身，候选窗至少贴在框上
        if caret.size.width > gpui::px(0.) && caret.size.height > gpui::px(0.) {
            Some(caret)
        } else {
            Some(element_bounds)
        }
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let editor = self.editor_for(self.focus)?;
        let byte = editor.index_for_point(point, window);
        Some(editor.byte_to_utf16(byte))
    }
}

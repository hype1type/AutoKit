//! `CarreApp` 里「marks」这一块（从 parser.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 标记与撤销
    // ------------------------------------------------------------------
    pub fn parser_focus_card(&mut self, record_index: usize, cx: &mut Context<Self>) {
        self.parser.cards_focus = Some(record_index);
        self.focus = FocusTarget::None;
        cx.notify();
    }

    pub fn parser_move_focus(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.parser.visible.is_empty() {
            return;
        }
        let visible = &self.parser.visible;
        let position = self
            .parser
            .cards_focus
            .and_then(|index| visible.iter().position(|&i| i == index));
        let next = match position {
            Some(pos) => (pos as isize + delta).clamp(0, visible.len() as isize - 1) as usize,
            None => {
                if delta > 0 {
                    0
                } else {
                    visible.len() - 1
                }
            }
        };
        self.parser.cards_focus = Some(visible[next]);
        // 虚拟化后列表里只有可见的那几张：选中的卡片要是跑出视口，
        // 得让它先被扩进这一帧的窗口，再滚过去。
        self.parser.scroll_to = Some(visible[next]);
        self.focus = FocusTarget::None;
        cx.notify();
    }

    pub fn parser_toggle_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.parser.cards_focus {
            self.toggle_record(index, window, cx);
        }
    }

    pub fn toggle_record(
        &mut self,
        record_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(record) = self.parser.records.get(record_index) else {
            return;
        };
        if record.kind == Kind::Error {
            self.set_status("错误记录不能标记为已录入");
            cx.notify();
            return;
        }
        let code = record.code.clone();
        let marked = record.batch_marked;
        let label = if marked {
            format!("取消「{}」的已录入标记", code)
        } else {
            format!("标记「{}」为已录入", code)
        };
        self.apply_marks(&[code], !marked, &label, window, cx);
        self.parser.cards_focus = Some(record_index);
    }

    pub(crate) fn push_undo(&mut self, label: &str) {
        self.parser.undo_stack.push((
            label.to_string(),
            self.parser.batch_marks.clone(),
            self.marks.marks.clone(),
        ));
        if self.parser.undo_stack.len() > 20 {
            self.parser.undo_stack.remove(0);
        }
    }

    pub(crate) fn apply_marks(
        &mut self,
        codes: &[String],
        marked: bool,
        label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if codes.is_empty() {
            return;
        }
        self.push_undo(label);
        for code in codes {
            if marked {
                self.parser.batch_marks.insert(code.clone());
            } else {
                self.parser.batch_marks.remove(code);
            }
        }
        if let Err(err) = self.marks.mark_many(codes, marked) {
            rfd::MessageDialog::new()
                .set_title("提示")
                .set_description(format!("录入标记保存失败：{}", err))
                .show();
            window.activate_window();
        }
        self.sync_marks();
        self.refresh_mark_status();
        cx.notify();
    }

    pub fn mark_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<String> = self
            .parser
            .records
            .iter()
            .filter(|r| r.kind != Kind::Error && !r.batch_marked)
            .map(|r| r.code.clone())
            .collect();
        if targets.is_empty() {
            self.set_status("没有需要标记的记录");
            cx.notify();
            return;
        }
        let label = format!("本批全部标记（{} 条）", targets.len());
        self.apply_marks(&targets, true, &label, window, cx);
    }

    pub fn undo_marks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((label, batch, marks)) = self.parser.undo_stack.pop() else {
            self.set_status("没有可撤销的操作");
            cx.notify();
            return;
        };
        self.parser.batch_marks = batch;
        if let Err(err) = self.marks.replace_all(&marks) {
            rfd::MessageDialog::new()
                .set_title("提示")
                .set_description(format!("撤销保存失败：{}", err))
                .show();
            window.activate_window();
        }
        self.sync_marks();
        self.set_status(format!("已撤销：{}", label));
        cx.notify();
    }

    pub fn clear_marks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marks.marks.is_empty() && self.parser.batch_marks.is_empty() {
            self.set_status("当前没有录入标记");
            cx.notify();
            return;
        }
        let answer = rfd::MessageDialog::new()
            .set_title("确认")
            .set_description("确定要清除全部录入标记吗？\n（可以用 Ctrl+Z 撤销）")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        window.activate_window();
        if answer != rfd::MessageDialogResult::Yes {
            return;
        }
        self.push_undo("清除全部录入标记");
        if let Err(err) = self.marks.clear() {
            rfd::MessageDialog::new()
                .set_title("提示")
                .set_description(format!("清除失败：{}", err))
                .show();
            window.activate_window();
            self.parser.undo_stack.pop();
            return;
        }
        self.parser.batch_marks.clear();
        self.sync_marks();
        self.set_status("已清除全部录入标记");
        cx.notify();
    }
}

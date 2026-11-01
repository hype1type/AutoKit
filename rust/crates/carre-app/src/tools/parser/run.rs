//! `CarreApp` 里「run」这一块（从 parser.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 这一条算不算重复：先查历史库，再看本批前面出现过没有。
    ///
    /// 解析失败的条目不参与查重（字段都没拆出来，拿去比对只会污染结果）。
    fn duplicate_of(
        &self,
        code: &str,
        parse_failed: bool,
        seen_in_batch: usize,
        enabled: bool,
    ) -> DuplicateInfo {
        if parse_failed || !enabled {
            return DuplicateInfo::default();
        }
        let (in_history, count, first_time) = self.history.query(code);
        if in_history {
            DuplicateInfo::new(DupSource::History, count, first_time)
        } else if seen_in_batch > 0 {
            DuplicateInfo::new(DupSource::Batch, (seen_in_batch + 1) as i64, "")
        } else {
            DuplicateInfo::default()
        }
    }

    /// 把这一批里「第一次出现」的编号写进历史库；存盘失败只提示，不中断。
    fn auto_add_new_codes(&mut self, new_codes: &[String], window: &mut Window) {
        if !self.parser.auto_add_history || new_codes.is_empty() {
            return;
        }
        for code in new_codes {
            self.history.add(code, None);
        }
        if let Err(err) = self.history.save() {
            rfd::MessageDialog::new()
                .set_title("提示")
                .set_description(format!("历史库保存失败：{}", err))
                .show();
            window.activate_window();
        }
    }

    // ------------------------------------------------------------------
    // 焦点与滚动
    // ------------------------------------------------------------------
    /// 点进一个输入框：光标落到按下的位置，**并从这儿开始记录拖选**。
    ///
    /// 以前这里是 `set_cursor(index, false)`：按下就把选区清掉、只留一个光标，
    /// 于是「按住往里拖」压根没人接 —— 表现成「框选文字看不到选区」。
    /// 现在按下即 anchor，拖动由根节点的 `drag_moved` 接着延长，松手收尾。
    pub fn focus_editor(
        &mut self,
        target: FocusTarget,
        position: Point<gpui::Pixels>,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.focus = target;
        if let Some(editor) = self.editor_for(target) {
            let index = editor.index_for_point(position, window);
            editor.begin_select(index);
        }
        cx.notify();
    }

    pub fn toggle_input_pane(&mut self, cx: &mut Context<Self>) {
        self.input_pane_visible = !self.input_pane_visible;
        self.persist_ui();
        self.set_status(if self.input_pane_visible {
            "输入栏已展开（Ctrl+I 切换）"
        } else {
            "输入栏已收起（Ctrl+I 切换）"
        });
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 解析
    // ------------------------------------------------------------------
    pub fn parse_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lines = read_input_lines(&self.parser.input.text);
        if lines.is_empty() {
            self.set_status("请输入至少一个编号");
            cx.notify();
            return;
        }
        let fields = self.selected_fields();
        if fields.is_empty() {
            self.set_status("请至少选择一个输出字段（配置输出字段）");
            cx.notify();
            return;
        }
        let field_refs: Vec<&str> = fields.iter().map(|s| s.as_str()).collect();

        self.clear_output();
        self.parser.filter = Filter::All;
        self.parser.search.clear();

        let dup_enabled = self.parser.enable_dup_check;
        let mut success = 0usize;
        let mut fail = 0usize;
        let mut dup_count = 0usize;
        let mut new_codes: Vec<String> = Vec::new();
        let mut new_seen: BTreeSet<String> = BTreeSet::new();
        let mut batch_seen: HashMap<String, usize> = HashMap::new();
        let mut records: Vec<Record> = Vec::new();

        for (idx, (code, remark)) in lines.iter().enumerate() {
            let mut parsed = parse_code(code, Some(&self.catalog));
            attach_to(&mut parsed, &self.specs);

            let occurrences = *batch_seen.get(code).unwrap_or(&0);
            batch_seen.insert(code.clone(), occurrences + 1);

            let dup = self.duplicate_of(code, parsed.is_error(), occurrences, dup_enabled);

            let mut record = build_record(
                idx + 1,
                code,
                remark,
                &parsed,
                &dup,
                &field_refs,
                dup_enabled,
            );
            record.history_marked = self.marks.is_marked(code);

            if record.kind == Kind::Error {
                fail += 1;
            } else {
                success += 1;
            }
            if dup.is_dup() {
                dup_count += 1;
            } else if record.kind != Kind::Error && !new_seen.contains(code) {
                new_seen.insert(code.clone());
                new_codes.push(code.clone());
            }
            records.push(record);
        }

        self.parser.summary = build_summary(lines.len(), success, fail, dup_count, new_codes.len());
        self.parser.records = records;
        self.apply_filter(cx);

        self.auto_add_new_codes(&new_codes, window);

        let tip = if self.parser.fast_mode() {
            "（条目较多，已切换为极速文本模式）"
        } else {
            ""
        };
        crate::log_info!(
            "解析 {} 行：成功 {}，失败 {}，重复 {}，新增 {}{}",
            lines.len(),
            success,
            fail,
            dup_count,
            new_codes.len(),
            if tip.is_empty() {
                ""
            } else {
                "（极速文本模式）"
            }
        );
        self.set_status(format!(
            "解析完成：成功 {}，失败 {}，重复 {}，新增 {}{}",
            success,
            fail,
            dup_count,
            new_codes.len(),
            tip
        ));
        cx.notify();
    }

    pub(crate) fn clear_output(&mut self) {
        self.parser.records.clear();
        self.parser.visible.clear();
        self.parser.summary.clear();
        self.parser.batch_marks.clear();
        self.parser.undo_stack.clear();
        self.parser.cards_focus = None;
        // 列表被清空后上一批的滚动位置毫无意义，回到顶部
        self.parser
            .list_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        self.parser.fast.clear();
    }

    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.parser.input.clear();
        self.parser.search.clear();
        self.clear_output();
        self.parser.filter = Filter::All;
        self.set_status("已清空");
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 筛选 / 搜索
    // ------------------------------------------------------------------
    pub(crate) fn filter_active(&self) -> bool {
        self.parser.filter != Filter::All || !self.parser.search.text.trim().is_empty()
    }

    pub(crate) fn filter_label(&self) -> String {
        let mut parts = Vec::new();
        if self.parser.filter != Filter::All {
            parts.push(self.parser.filter.label().to_string());
        }
        let keyword = self.parser.search.text.trim();
        if !keyword.is_empty() {
            parts.push(format!("搜索「{}」", keyword));
        }
        if parts.is_empty() {
            "全部".to_string()
        } else {
            parts.join(" + ")
        }
    }

    pub(crate) fn filter_note(&self) -> String {
        if !self.filter_active() {
            return String::new();
        }
        format!(
            "（当前筛选：{}，显示 {}/{} 条）",
            self.filter_label(),
            self.parser.visible.len(),
            self.parser.records.len()
        )
    }

    pub fn apply_filter(&mut self, cx: &mut Context<Self>) {
        let keyword = self.parser.search.text.trim().to_string();
        let mut visible = Vec::new();
        for (index, record) in self.parser.records.iter().enumerate() {
            if matches_filter(record, self.parser.filter) && matches_search(record, &keyword) {
                visible.push(index);
            }
        }
        if let Some(focus) = self.parser.cards_focus {
            if !visible.contains(&focus) {
                self.parser.cards_focus = None;
            }
        }
        self.parser.visible = visible;
        // 可见集合变了，之前量到的高度就作废。只比长度是不够的：
        // 先搜「5783」剩 6 条、再搜「70.1」也剩 6 条时，长度没变但根本不是
        // 同一批卡片（错误卡片 3 行、正常卡片 10 行），沿用旧高度会让占位
        // 算错、滚动条比例失真、滚到底又开始裁卡片。
        self.parser.invalidate_measurements();
        self.sync_fast_text();
        self.refresh_mark_status();
        cx.notify();
    }

    pub fn schedule_filter(&mut self, cx: &mut Context<Self>) {
        self.search_epoch += 1;
        let epoch = self.search_epoch;
        let Some(window) = crate::tick::window(cx) else {
            self.apply_filter(cx);
            return;
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(150))
                .await;
            loop {
                let tick = crate::tick::run(window, &this, cx, |this, cx| {
                    if this.search_epoch == epoch {
                        this.apply_filter(cx);
                    }
                });
                match tick {
                    // 模态框占着 App：等一小会儿再来，别把这次筛选丢了
                    crate::tick::Tick::Busy => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    _ => break,
                }
            }
        })
        .detach();
    }

    pub(crate) fn sync_fast_text(&mut self) {
        if !self.parser.fast_mode() {
            return;
        }
        let mut text = String::new();
        for &index in &self.parser.visible {
            if let Some(record) = self.parser.records.get(index) {
                text.push_str(&record.plain);
            }
        }
        text.push('\n');
        text.push_str(SEP);
        text.push('\n');
        text.push_str(&self.parser.summary);
        text.push_str(&self.filter_note());
        text.push('\n');
        if self.parser.fast.text != text {
            let scroll = self.parser.fast.scroll_y;
            self.parser.fast.set_text(&text);
            self.parser.fast.scroll_y = scroll;
        }
    }
}

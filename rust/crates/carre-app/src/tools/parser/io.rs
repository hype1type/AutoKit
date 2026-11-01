//! `CarreApp` 里「io」这一块（从 parser.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 跳目录
    // ------------------------------------------------------------------
    pub fn jump_to_catalog(&mut self, record_index: usize, cx: &mut Context<Self>) {
        let Some(record) = self.parser.records.get(record_index) else {
            return;
        };
        let code = record.code.clone();
        if self
            .catalog_tool
            .resolve_code(&self.catalog, &code)
            .is_none()
        {
            self.set_status(format!("标准件目录里没有「{}」对应的条目。", code));
            cx.notify();
            return;
        }
        self.switch_tool(crate::tools::catalog::TOOL_CATALOG, cx);
        self.catalog_show(&code, cx);
        self.set_status(format!(
            "已跳到标准件目录：{} → {}",
            code,
            self.catalog_tool.active_code.clone().unwrap_or_default()
        ));
    }

    // ------------------------------------------------------------------
    // 导入 / 导出
    // ------------------------------------------------------------------
    pub fn import_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 上次用过的目录：一天导十次，不用每次从头点路径
        let mut dialog = rfd::FileDialog::new()
            .set_title("导入编号清单")
            .add_filter("表格文件", &["csv", "xlsx", "xlsm"])
            .add_filter("所有文件", &["*"]);
        if let Some(dir) = self.last_dir() {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.pick_file() else {
            return;
        };
        self.remember_dir(&path);
        let entries = match load_entries(&path) {
            Ok(entries) => entries,
            Err(err) => {
                rfd::MessageDialog::new()
                    .set_title("导入失败")
                    .set_description(err)
                    .show();
                window.activate_window();
                return;
            }
        };
        if entries.is_empty() {
            rfd::MessageDialog::new()
                .set_title("提示")
                .set_description("未从文件中读取到任何编号")
                .show();
            window.activate_window();
            return;
        }

        if !self.input_pane_visible {
            self.input_pane_visible = true;
            self.persist_ui();
        }

        let text = entries
            .iter()
            .map(|(code, remark)| {
                if remark.is_empty() {
                    code.clone()
                } else {
                    format!("{} {}", code, remark)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";

        let existing = self.parser.input.text.trim().to_string();
        let mut replaced = false;
        if !existing.is_empty() {
            let answer = rfd::MessageDialog::new()
                .set_title("导入方式")
                .set_description(format!(
                    "共读取到 {} 条编号。\n\n是：替换当前输入\n否：追加到现有输入之后\n取消：放弃导入",
                    entries.len()
                ))
                .set_buttons(rfd::MessageButtons::YesNoCancel)
                .show();
            window.activate_window();
            match answer {
                rfd::MessageDialogResult::Yes => {
                    self.parser.input.clear();
                    replaced = true;
                }
                rfd::MessageDialogResult::No => {}
                _ => return,
            }
        }
        let _ = replaced;

        if self.parser.input.text.is_empty() {
            self.parser.input.set_text(&text);
        } else {
            let mut merged = self.parser.input.text.clone();
            if !merged.ends_with('\n') {
                merged.push('\n');
            }
            merged.push_str(&text);
            self.parser.input.set_text(&merged);
        }
        self.focus = FocusTarget::ParserInput;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        self.set_status(format!("已导入 {} 条编号：{}", entries.len(), name));
        cx.notify();
    }

    pub(crate) fn confirm_filtered_export(&self) -> bool {
        if !self.filter_active() {
            return true;
        }
        rfd::MessageDialog::new()
            .set_title("确认导出")
            .set_description(format!(
                "当前有筛选：{}\n\n将只导出 {} / {} 条。\n要导出全部结果，请先把筛选切回「全部」并清空搜索。\n\n继续导出？",
                self.filter_label(),
                self.parser.visible.len(),
                self.parser.records.len()
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
    }

    pub(crate) fn export_text(&self) -> String {
        if self.parser.visible.is_empty() {
            return String::new();
        }
        let any_marked = self
            .parser
            .visible
            .iter()
            .filter_map(|&i| self.parser.records.get(i))
            .any(|r| r.batch_marked || r.history_marked);
        let mut out = String::new();
        for &index in &self.parser.visible {
            if let Some(record) = self.parser.records.get(index) {
                out.push_str(&record.plain);
                if any_marked {
                    out.push_str(&format!("  录入状态：{}\n", record.mark_text()));
                }
            }
        }
        out.push('\n');
        out.push_str(SEP);
        out.push('\n');
        out.push_str(&self.parser.summary);
        out.push_str(&self.filter_note());
        out.push('\n');
        out
    }

    pub fn export_txt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.export_text().trim().to_string();
        if content.is_empty() {
            self.set_status("没有可导出的结果");
            cx.notify();
            return;
        }
        if !self.confirm_filtered_export() {
            window.activate_window();
            return;
        }
        window.activate_window();
        let mut dialog = rfd::FileDialog::new()
            .set_title("保存解析结果")
            .set_file_name("解析结果.txt")
            .add_filter("文本文件", &["txt"]);
        if let Some(dir) = self.last_dir() {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else {
            window.activate_window();
            return;
        };
        self.remember_dir(&path);
        match std::fs::write(&path, content) {
            Ok(_) => {
                self.set_status(format!(
                    "已导出 TXT（{} 条）：{}",
                    self.parser.visible.len(),
                    path.display()
                ));
                crate::log_info!(
                    "导出 TXT：{} 条 → {}",
                    self.parser.visible.len(),
                    path.display()
                );
                rfd::MessageDialog::new()
                    .set_title("成功")
                    .set_description(format!("已导出到：\n{}", path.display()))
                    .show();
            }
            Err(err) => {
                crate::log_error!("导出 TXT 失败（{}）：{err}", path.display());
                rfd::MessageDialog::new()
                    .set_title("错误")
                    .set_description(format!("导出失败：{}", err))
                    .show();
            }
        }
        window.activate_window();
        cx.notify();
    }

    pub fn export_csv(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.parser.visible.is_empty() {
            self.set_status("没有可导出的结果");
            cx.notify();
            return;
        }
        if !self.confirm_filtered_export() {
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .set_title("导出 CSV")
            .set_file_name("解析结果.csv")
            .add_filter("CSV 文件", &["csv"]);
        if let Some(dir) = self.last_dir() {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        self.remember_dir(&path);
        let fields = self.selected_fields();
        let mut headers: Vec<String> = fields.clone();
        headers.push(MARK_COLUMN.to_string());
        let mut rows: Vec<Vec<String>> = Vec::new();
        for &index in &self.parser.visible {
            if let Some(record) = self.parser.records.get(index) {
                let mut row: Vec<String> = fields
                    .iter()
                    .map(|f| record.values.get(f).cloned().unwrap_or_default())
                    .collect();
                row.push(record.mark_text().to_string());
                rows.push(row);
            }
        }
        let row_count = rows.len();
        match write_csv(&path, &headers, &rows) {
            Ok(_) => {
                self.set_status(format!(
                    "已导出 CSV（{} 条）：{}",
                    row_count,
                    path.display()
                ));
                crate::log_info!("导出 CSV：{} 条 → {}", row_count, path.display());
                rfd::MessageDialog::new()
                    .set_title("成功")
                    .set_description(format!("已导出到：\n{}", path.display()))
                    .show();
                window.activate_window();
            }
            Err(err) => {
                crate::log_error!("导出 CSV 失败（{}）：{err}", path.display());
                rfd::MessageDialog::new()
                    .set_title("错误")
                    .set_description(format!("导出失败：{}", err))
                    .show();
                window.activate_window();
            }
        }
        cx.notify();
    }

    pub fn save_config_now(&mut self, cx: &mut Context<Self>) {
        self.save_full_config();
        self.set_status("配置已保存");
        cx.notify();
    }

    pub fn open_history(&mut self, cx: &mut Context<Self>) {
        self.parser.show_history = true;
        cx.notify();
    }
}

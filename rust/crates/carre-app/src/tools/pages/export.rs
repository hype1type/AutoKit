//! `CarreApp` 里「export」这一块（从 pages.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 把整页导出成 Markdown（图片写成相对路径，`.md` 和 media 一起拷走也能看）。
    ///
    /// Markdown 是「给人看」的那一份：一条数据里有文字、长文本、图片、链接、
    /// 表，Markdown 都能表达，Word/Typora/VS Code 都能打开；纯文本也方便进版本库。
    /// 要「导出去再导回来」请用 JSON（见 `page_export_json`）。
    pub fn page_export_markdown(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page_tool.current.clone() else {
            self.set_status("还没有打开任何页");
            cx.notify();
            return;
        };
        self.page_tool.export_menu = false;
        let default_name = format!("{}.md", page.name);
        let Some(path) = rfd::FileDialog::new()
            .set_title("导出为 Markdown（给人看）")
            .set_file_name(&default_name)
            .add_filter("Markdown", &["md"])
            .save_file()
        else {
            return;
        };
        let dir = path
            .parent()
            .map(|parent| parent.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let text =
            carre_core::export::export_markdown(&page, self.page_tool.template.as_ref(), &dir);
        match std::fs::write(&path, text.as_bytes()) {
            Ok(_) => self.set_status(format!(
                "已导出 {} 条到 {}（图片按相对路径写）",
                page.entries.len(),
                path.display()
            )),
            Err(err) => self.set_status(format!("导出失败：{err}")),
        }
        cx.notify();
    }

    /// 导出成**能再导入**的 JSON（带模板快照）。
    ///
    /// 这是给「换台机器继续录」「导出去批量改再导回来」用的：Markdown 只适合看，
    /// 它把人看得懂的东西摊出来了，机器读回去就只剩一堆加粗符号。
    pub fn page_export_json(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page_tool.current.clone() else {
            self.set_status("还没有打开任何页");
            cx.notify();
            return;
        };
        self.page_tool.export_menu = false;
        let default_name = format!("{}.json", page.name);
        let Some(path) = rfd::FileDialog::new()
            .set_title("导出为 JSON（可以再导入）")
            .set_file_name(&default_name)
            .add_filter("CarRe 数据", &["json"])
            .save_file()
        else {
            return;
        };
        let text = match carre_core::export::export_json(&page, self.page_tool.template.as_ref()) {
            Ok(text) => text,
            Err(err) => {
                self.set_status(format!("导出失败：{err}"));
                cx.notify();
                return;
            }
        };
        match std::fs::write(&path, text.as_bytes()) {
            Ok(_) => self.set_status(format!(
                "已导出 {} 条（含模板）到 {} · 这份可以用「导入」读回来",
                page.entries.len(),
                path.display()
            )),
            Err(err) => self.set_status(format!("导出失败：{err}")),
        }
        cx.notify();
    }

    /// 导入一份 JSON：**并进当前这一页**，内容相同的条目跳过。
    ///
    /// 以前是「另存成新页」—— 导一次就多出一页 `xx（导入）`，同一份数据翻成
    /// 两三份，谁也说不清哪份最新。现在按内容判重：新条目加进来，已有的原样
    /// 不动（导入是「补新数据」，不是「用旧文件覆盖现状」）。
    ///
    /// 没有打开的页时（比如还没选页）才退回「另存新页」。
    pub fn page_import_json(&mut self, cx: &mut Context<Self>) {
        self.page_tool.export_menu = false;
        let Some(path) = rfd::FileDialog::new()
            .set_title("导入数据（JSON）")
            .add_filter("CarRe 数据", &["json"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                self.set_status(format!("文件读不出来：{err}"));
                cx.notify();
                return;
            }
        };
        let imported = match carre_core::export::read_import(&text) {
            Ok(imported) => imported,
            Err(err) => {
                self.set_status(format!("导入失败：{err}"));
                cx.notify();
                return;
            }
        };
        // ---- 有打开的页：并进去 ----
        if let Some(mut page) = self.page_tool.current.clone() {
            let template_note = if !imported.page.template.trim().is_empty()
                && imported.page.template.trim() != page.template.trim()
            {
                format!(
                    "（这份来自「{}」，字段可能对不上，留意一眼）",
                    imported.page.template.trim()
                )
            } else {
                String::new()
            };
            let report = carre_core::export::merge_into_page(&mut page, &imported.page.entries);
            if report.added == 0 {
                self.set_status(format!(
                    "导入的 {} 条都已经在「{}」里了（内容一样就跳过）{}",
                    report.skipped,
                    page.title(),
                    template_note
                ));
                cx.notify();
                return;
            }
            if page.entries.is_empty() {
                page.entries = imported.page.entries.clone();
            }
            let name = page.name.clone();
            let keep = self.page_tool.active_id.clone();
            if let Err(err) = carre_core::page::save_page(&page) {
                self.set_status(format!("导入失败：{err}"));
                cx.notify();
                return;
            }
            // 逼着从盘上重读（`page_ensure_loaded` 见到同名会直接返回）
            self.page_tool.current = None;
            self.page_tool.draft = None;
            self.page_tool.loaded = false;
            self.page_reload_list();
            self.page_ensure_loaded(&name);
            // 原来选着的那条还在就继续选着，别让人重新找
            if let Some(id) = keep {
                if self
                    .page_tool
                    .current
                    .as_ref()
                    .map(|p| p.entry(&id).is_some())
                    .unwrap_or(false)
                {
                    self.page_select(&id, cx);
                }
            }
            self.set_status(format!(
                "导入完成：新增 {} 条，跳过 {} 条已有的{}",
                report.added, report.skipped, template_note
            ));
            cx.notify();
            return;
        }

        // ---- 没打开的页：退回「另存新页」 ----
        let count = imported.page.entries.len();
        match carre_core::export::save_import(imported) {
            Ok((page, notes)) => {
                self.page_reload_list();
                // 切到刚导进来的那一页：不然还停在上一个页上，看着像「什么都没发生」
                let target = format!("{PAGE_PREFIX}{}", page.name);
                if self.active != target {
                    self.switch_tool(&target, cx);
                }
                self.page_ensure_loaded(&page.name);
                self.set_status(format!(
                    "导入「{}」{count} 条：{}",
                    page.title(),
                    notes.join("；")
                ));
            }
            Err(err) => self.set_status(format!("导入失败：{err}")),
        }
        cx.notify();
    }

    /// 导出**当前选中**的这一条（不是整页）：给同事一条、或者留档一份。
    pub fn page_export_entry(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.page_tool.active_id.clone() else {
            self.set_status("先在左边选一条，再导出");
            cx.notify();
            return;
        };
        let Some(entry) = self
            .page_tool
            .current
            .as_ref()
            .and_then(|page| page.entry(&id))
            .cloned()
        else {
            self.set_status("这条已经不在页里了");
            cx.notify();
            return;
        };
        let template = self.page_tool.template.clone();
        let default_name = format!("{}.json", entry.title.trim());
        let default_name = if default_name == ".json" {
            "条目.json".to_string()
        } else {
            default_name
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title("导出这一条（JSON）")
            .set_file_name(&default_name)
            .add_filter("CarRe 单条目", &["json"])
            .save_file()
        else {
            return;
        };
        let text = match carre_core::export::export_single_entry(&entry, template.as_ref()) {
            Ok(text) => text,
            Err(err) => {
                self.set_status(format!("导出失败：{err}"));
                cx.notify();
                return;
            }
        };
        match std::fs::write(&path, text.as_bytes()) {
            Ok(_) => self.set_status(format!(
                "已导出「{}」到 {}（可用「导入一条」读回来）",
                entry.title,
                path.display()
            )),
            Err(err) => self.set_status(format!("导出失败：{err}")),
        }
        cx.notify();
    }

    /// 导入**一条**条目到当前页（复用整页导入的判重逻辑）。
    pub fn page_import_entry(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("导入一条（JSON）")
            .add_filter("CarRe 单条目", &["json"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                self.set_status(format!("文件读不出来：{err}"));
                cx.notify();
                return;
            }
        };
        let (entry, _template) = match carre_core::export::read_entry_import(&text) {
            Ok(entry) => entry,
            Err(err) => {
                self.set_status(format!("导入失败：{err}"));
                cx.notify();
                return;
            }
        };

        let Some(page) = self.page_tool.current.as_ref() else {
            self.set_status("还没有打开任何页，先开一页再导入");
            cx.notify();
            return;
        };
        // 撞了相同条目：先问「覆盖还是跳过」，别一声不吭覆盖掉本机那条
        let dupes: Vec<String> = carre_core::export::duplicate_positions(page, &entry)
            .into_iter()
            .filter_map(|index| {
                page.entries.get(index).map(|existing| {
                    let title = existing.title.trim();
                    if title.is_empty() {
                        existing.id.clone()
                    } else {
                        title.to_string()
                    }
                })
            })
            .collect();
        if !dupes.is_empty() {
            self.page_tool.import_conflict = Some(ImportConflict {
                entry,
                duplicates: dupes,
            });
            cx.notify();
            return;
        }
        self.page_import_entry_commit(entry, cx);
    }

    /// 确认无冲突（或用户选了覆盖/跳过）之后真正执行导入。
    pub(crate) fn page_import_entry_commit(
        &mut self,
        entry: carre_core::page::Entry,
        cx: &mut Context<Self>,
    ) {
        let Some(mut page) = self.page_tool.current.clone() else {
            self.set_status("还没有打开任何页，先开一页再导入");
            cx.notify();
            return;
        };
        let report = carre_core::export::merge_entry_into_page(&mut page, &entry);
        if report.added == 0 {
            self.set_status(format!(
                "这一条已经在「{}」里了（内容一样就跳过）",
                page.title()
            ));
            cx.notify();
            return;
        }
        let name = page.name.clone();
        if let Err(err) = carre_core::page::save_page(&page) {
            self.set_status(format!("导入失败：{err}"));
            cx.notify();
            return;
        }
        // 逼着从盘上重读，并跳到刚导入的那一条
        self.page_tool.current = None;
        self.page_tool.draft = None;
        self.page_tool.loaded = false;
        self.page_reload_list();
        self.page_ensure_loaded(&name);
        let newest = self
            .page_tool
            .current
            .as_ref()
            .and_then(|p| p.entries.last())
            .map(|e| e.id.clone());
        if let Some(id) = newest {
            self.page_select(&id, cx);
        }
        self.finder.dirty = true;
        self.set_status(format!("已导入「{}」到「{name}」", entry.title));
        cx.notify();
    }

    /// 覆盖：删掉页里所有和待导入条目相同的，再导入这条。
    pub(crate) fn page_import_conflict_overwrite(&mut self, cx: &mut Context<Self>) {
        let Some(conflict) = self.page_tool.import_conflict.take() else {
            return;
        };
        let Some(mut page) = self.page_tool.current.take() else {
            return;
        };
        // 删掉所有相同的（同 id / 同指纹），再补这条新的
        let dupes = carre_core::export::duplicate_positions(&page, &conflict.entry);
        for &index in dupes.iter().rev() {
            page.entries.remove(index);
        }
        self.page_tool.current = Some(page);
        self.page_import_entry_commit(conflict.entry, cx);
    }

    /// 跳过：什么都不做，关掉确认框。
    pub(crate) fn page_import_conflict_skip(&mut self, cx: &mut Context<Self>) {
        self.page_tool.import_conflict = None;
        self.set_status("已跳过：没有导入");
        cx.notify();
    }
}

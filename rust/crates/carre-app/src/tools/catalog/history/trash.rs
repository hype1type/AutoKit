//! `CarreApp` 里「trash」这一块（从 history.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn open_trash(&mut self, cx: &mut Context<Self>) {
        self.refresh_trash(cx);
        let Some(view) = self.catalog_tool.trash.as_ref() else {
            return;
        };
        let [images, pages, templates, entries] = view.counts();
        let status = if images + pages + templates + entries == 0 {
            "回收站是空的：移除的图、删掉的工具页、模板和条目都会进这里，不会真删".to_string()
        } else {
            format!("回收站：图片 {images} · 工具页 {pages} · 模板 {templates} · 条目 {entries}（弹窗顶上切 tab）")
        };
        self.set_status(status);
        cx.notify();
    }

    pub fn close_trash(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.trash = None;
        cx.notify();
    }

    pub fn trash_switch_tab(&mut self, tab: TrashTab, cx: &mut Context<Self>) {
        if let Some(view) = self.catalog_tool.trash.as_mut() {
            view.tab = tab;
        }
        cx.notify();
    }

    /// 把回收站里第 `index` 张图挂回原编号 / 槽位（回滚也能再撤销）。
    pub fn restore_trash_item(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self
            .catalog_tool
            .trash
            .as_ref()
            .and_then(|view| view.images.get(index))
            .cloned()
        else {
            return;
        };
        let pending = carre_core::history::begin(&item.code, &item.slot);
        match carre_core::specs::restore_from_trash(&item) {
            Ok(summary) => {
                crate::log_info!("回收站：挂回图片 {summary}");
                carre_core::history::end(&item.code, &item.slot, "回收站挂回", &summary, pending);
                self.reload_specs();
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                self.catalog_tool.left.clear();
                self.catalog_tool.right.clear();
                if let Some(code) = self.catalog_tool.active_code.clone() {
                    self.catalog_select(&code, cx);
                }
                self.refresh_trash(cx);
                self.set_status(format!("{summary}（也可以从「历史…」里撤销）"));
            }
            Err(err) => self.set_status(format!("挂回去失败：{err}")),
        }
        cx.notify();
    }

    /// 还原回收站里第 `index` 个工具页（连同图片目录）。
    pub fn restore_trash_page(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self
            .catalog_tool
            .trash
            .as_ref()
            .and_then(|view| view.pages.get(index))
            .cloned()
        else {
            return;
        };
        match carre_core::page::restore_from_trash(&item) {
            Ok((name, warn)) => {
                crate::log_info!("回收站：还原工具页「{name}」");
                self.page_reload_list();
                self.refresh_trash(cx);
                self.set_status(match warn {
                    Some(warn) => format!("「{name}」回来了：{warn}"),
                    None => format!("「{name}」回来了，侧栏里能直接打开"),
                });
            }
            Err(err) => self.set_status(format!("还原失败：{err}")),
        }
        cx.notify();
    }

    /// 还原回收站里第 `index` 个模板。
    pub fn restore_trash_template(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self
            .catalog_tool
            .trash
            .as_ref()
            .and_then(|view| view.templates.get(index))
            .cloned()
        else {
            return;
        };
        match carre_core::template::restore_from_trash(&item) {
            Ok(name) => {
                crate::log_info!("回收站：还原模板「{name}」");
                self.template_tool.list = carre_core::template::list_templates();
                self.refresh_trash(cx);
                self.set_status(format!("模板「{name}」回来了（模板页里能看到）"));
            }
            Err(err) => self.set_status(format!("还原失败：{err}")),
        }
        cx.notify();
    }

    /// 还原回收站里第 `index` 条数据（回到它原来的工具页末尾）。
    pub fn restore_trash_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self
            .catalog_tool
            .trash
            .as_ref()
            .and_then(|view| view.entries.get(index))
            .cloned()
        else {
            return;
        };
        match carre_core::page::restore_entry_from_trash(&item) {
            Ok(summary) => {
                crate::log_info!("回收站：还原条目 {summary}");
                // 条目回到某页了，侧栏里那页的条数要跟着刷
                self.page_reload_list();
                self.finder.dirty = true;
                self.refresh_trash(cx);
                self.set_status(summary);
            }
            Err(err) => self.set_status(format!("还原失败：{err}")),
        }
        cx.notify();
    }

    /// 永久清空当前 tab（不可恢复）。只在用户点「清空这一栏…」并确认后调用。
    pub fn empty_trash_tab(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.catalog_tool.trash.as_ref() else {
            return;
        };
        let tab = view.tab;
        let [images, pages, templates, entries] = view.counts();
        let (count, done) = match tab {
            TrashTab::Images => (images, carre_core::specs::purge_trash()),
            TrashTab::Pages => (pages, carre_core::page::purge_all()),
            TrashTab::Templates => (templates, carre_core::template::purge_all()),
            TrashTab::Entries => (entries, carre_core::page::purge_entry_trash()),
        };
        if count == 0 {
            self.set_status("这一栏已经是空的");
            cx.notify();
            return;
        }
        match done {
            Ok((n, bytes)) => {
                crate::log_info!("回收站：清空 {:?} {n} 份", tab);
                // 工具页 / 模板 / 条目被清掉后，侧栏和模板页的清单要跟着重新读
                match tab {
                    TrashTab::Pages => self.page_reload_list(),
                    TrashTab::Templates => {
                        self.template_tool.list = carre_core::template::list_templates()
                    }
                    TrashTab::Entries => {
                        self.page_reload_list();
                        self.finder.dirty = true;
                    }
                    TrashTab::Images => {
                        self.reload_specs();
                        self.rebuild_row_items();
                        self.catalog_tool.coverage_cache = None;
                        self.catalog_tool.left.clear();
                        self.catalog_tool.right.clear();
                        if let Some(code) = self.catalog_tool.active_code.clone() {
                            self.catalog_select(&code, cx);
                        }
                    }
                }
                self.refresh_trash(cx);
                self.set_status(match tab {
                    TrashTab::Images => format!("已永久删除 {n} 张（回收站里不再有）"),
                    _ => format!("已永久删除 {n} 份 · {}", bytes_text(bytes)),
                });
            }
            Err(err) => {
                self.refresh_trash(cx);
                self.set_status(format!("清空失败：{err}"));
            }
        }
        cx.notify();
    }

    pub fn trash_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(view) = self.catalog_tool.trash.as_ref() else {
            return div();
        };
        let tab = view.tab;
        let counts = view.counts();
        let images = view.images.clone();
        let pages = view.pages.clone();
        let templates = view.templates.clone();
        let entries = view.entries.clone();
        let bytes: u64 = images.iter().map(|item| item.size).sum();

        let summary = match tab {
            TrashTab::Images => format!("{} 张 · {}", images.len(), bytes_text(bytes)),
            TrashTab::Pages => format!("{} 页", pages.len()),
            TrashTab::Templates => format!("{} 个", templates.len()),
            TrashTab::Entries => format!("{} 条", entries.len()),
        };
        let here = match tab {
            TrashTab::Images => counts[0],
            TrashTab::Pages => counts[1],
            TrashTab::Templates => counts[2],
            TrashTab::Entries => counts[3],
        };
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.trash_tab_row(tab, counts, cx))
            .child(tool_sep())
            .child(widgets::hint(summary))
            .child(div().flex_1())
            .child(self.trash_actions(tab, here, cx));

        let body_list = match tab {
            TrashTab::Images => self.trash_image_list(&images, cx),
            TrashTab::Pages => self.trash_file_list(&pages, TrashTab::Pages, cx),
            TrashTab::Templates => self.trash_file_list(&templates, TrashTab::Templates, cx),
            TrashTab::Entries => self.trash_file_list(&entries, TrashTab::Entries, cx),
        };

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(head)
            .child(body_list)
            .child(widgets::hint(trash_hint(tab, images.is_empty())))
            .child(
                div().flex().justify_end().child(
                    widgets::button("trash-close", "关闭")
                        .on_click(cx.listener(|this, _, _, cx| this.close_trash(cx))),
                ),
            );
        self.overlay_frame("回收站".to_string(), 820.0, body)
    }
}

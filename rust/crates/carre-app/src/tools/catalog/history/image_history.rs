//! `CarreApp` 里「image_history」这一块（从 history.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 打开历史弹窗：默认只看当前编号，没选编号就看全部。
    pub fn open_image_history(&mut self, cx: &mut Context<Self>) {
        let code = self.catalog_tool.active_code.clone().unwrap_or_default();
        self.catalog_tool.history = Some(ImageHistoryView {
            code,
            rows: Vec::new(),
        });
        self.refresh_image_history();
        let total = self
            .catalog_tool
            .history
            .as_ref()
            .map(|view| view.rows.len())
            .unwrap_or(0);
        self.set_status(if total == 0 {
            "还没有图片编辑记录（挂图 / 裁剪 / 移除之后才有）"
        } else {
            "点某条右边的「回滚」就换回改之前那张图（Esc 关闭，不会误回滚）"
        });
        cx.notify();
    }

    pub fn close_image_history(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.history = None;
        self.set_status("已关闭历史记录（记录还在 carre/data/specs/_history/）");
        cx.notify();
    }

    /// 在「只看当前编号 / 看全部」之间切换。
    pub fn toggle_history_scope(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.catalog_tool.history.as_ref() else {
            return;
        };
        let next = if view.code.is_empty() {
            self.catalog_tool.active_code.clone().unwrap_or_default()
        } else {
            String::new()
        };
        if let Some(view) = self.catalog_tool.history.as_mut() {
            view.code = next;
        }
        self.refresh_image_history();
        cx.notify();
    }

    /// 回滚某一条：把那张图换回这条记录**之前**的样子。
    pub fn rollback_image_edit(&mut self, index: usize, cx: &mut Context<Self>) {
        match carre_core::history::rollback(index) {
            Ok(summary) => {
                self.reload_specs();
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                // 图片文件换过了：两栏的位图缓存必须清掉，否则还显示旧图
                self.catalog_tool.left.clear();
                self.catalog_tool.right.clear();
                if let Some(code) = self.catalog_tool.active_code.clone() {
                    self.catalog_select(&code, cx);
                }
                self.refresh_image_history();
                crate::log_info!("回滚图片编辑 #{index}：{summary}");
                self.set_status(format!(
                    "已回滚：{summary}（这次回滚也记了一条，可再退回去）"
                ));
            }
            Err(err) => {
                crate::log_error!("回滚图片编辑 #{index} 失败：{err}");
                self.set_status(format!("回滚失败：{err}"));
            }
        }
        cx.notify();
    }

    /// 删掉一条历史记录：只划掉这条流水，**不动已经改好的图**。
    pub fn forget_image_edit(&mut self, index: usize, cx: &mut Context<Self>) {
        match carre_core::history::forget(index) {
            Ok(summary) => {
                self.refresh_image_history();
                crate::log_info!("删除图片历史 #{index}：{summary}");
                self.set_status(summary);
            }
            Err(err) => {
                crate::log_error!("删除图片历史 #{index} 失败：{err}");
                self.set_status(format!("删除失败：{err}"));
            }
        }
        cx.notify();
    }

    /// 清空历史（备份文件按引用关系一并回收，图本身不动）。
    pub fn clear_image_history(&mut self, cx: &mut Context<Self>) {
        let total = self
            .catalog_tool
            .history
            .as_ref()
            .map(|view| view.rows.len())
            .unwrap_or(0);
        if total == 0 {
            self.set_status("历史本来就是空的");
            cx.notify();
            return;
        }
        match carre_core::history::forget_all() {
            Ok(count) => {
                self.refresh_image_history();
                self.set_status(format!("已清空 {count} 条历史记录（图本身没动）"));
            }
            Err(err) => self.set_status(format!("清空失败：{err}")),
        }
        cx.notify();
    }

    pub fn image_history_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(view) = self.catalog_tool.history.as_ref() else {
            return div();
        };
        let scope = view.code.clone();
        let rows = view.rows.clone();
        let total = rows.len();

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.history_head(&scope, total, cx))
            .child(self.history_list(&scope, &rows, total, cx))
            .child(widgets::hint(
                "回滚只改「这个槽位指向哪张图」，不动别的槽位。\
                 旧图被裁掉/移除时，会从 _history/files/ 里的备份把文件还原。\
                 旋转角度另有记录（image_rotation.json），不在这里。",
            ))
            .child(self.history_footer(cx));
        self.overlay_frame_max("历史编辑记录".to_string(), 780.0, 600.0, body)
    }
}

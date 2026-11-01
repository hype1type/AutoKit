//! `CarreApp` 上属于「overlays」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    /// 「移除」确认窗：说明会进回收站，再问一句。
    pub fn remove_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some((code, slot)) = self.catalog_tool.confirm_remove.clone() else {
            return div();
        };
        let file = self
            .specs
            .get(&code)
            .and_then(|part| carre_core::specs::part_image_decl(part, &slot))
            .map(|decl| carre_core::specs::text_of(decl.get("文件")))
            .unwrap_or_default();
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(13.))
                    .child(format!("把 {code} 的「{slot}」图移除？")),
            )
            .child(widgets::hint(format!("文件：{file}")))
            .child(widgets::hint(
                "图片会被移动到 carre/data/specs/.trash/，需要时可以再挂回来；规格数据里这条记录会删掉。",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::danger_button("remove-ok", "移除到回收站")
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_remove(cx))),
                    )
                    .child(
                        widgets::button("remove-cancel", "取消")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_remove(cx))),
                    ),
            );
        self.overlay_frame("移除图片".to_string(), 440.0, body)
    }

    /// 去重确认窗：把「内容完全相同」的副本列出来，确认才动。
    pub fn dedupe_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(plan) = self.catalog_tool.dedupe.clone() else {
            return div();
        };
        let total = plan.items.len();
        let shown = total.min(8);
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(13.))
                    .child(format!("清理 {} 组的 {} 张重复图？", plan.group, total)),
            )
            .child(widgets::hint(
                "同一槽位上内容逐字节相同的副本只留一份，清掉不丢信息。\
                 图片会移到 carre/data/specs/.trash/，需要时能再挂回来。",
            ));
        for item in plan.items.iter().take(shown) {
            body = body.child(widgets::hint(format!(
                "{} · {} ← 与 {} 的那张相同（{}）",
                item.code, item.slot, item.source, item.name
            )));
        }
        if total > shown {
            body = body.child(widgets::hint(format!("……还有 {} 张", total - shown)));
        }
        body = body.child(
            div()
                .flex()
                .gap_2()
                .child(
                    widgets::danger_button("dedupe-ok", "移入回收站")
                        .on_click(cx.listener(|this, _, _, cx| this.confirm_dedupe(cx))),
                )
                .child(
                    widgets::button("dedupe-cancel", "取消")
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_dedupe(cx))),
                ),
        );
        self.overlay_frame("组内去重".to_string(), 540.0, body)
    }

    /// Ctrl+Z：把最近一次图片操作退回去。
    ///
    /// 回滚本身也会记一条，所以连按 Ctrl+Z 就是一路往回退（和「历史…」里点回滚是一回事，
    /// 只是不用开弹窗找）。
    pub fn undo_last_image_edit(&mut self, cx: &mut Context<Self>) {
        let Some(last) = carre_core::history::load().into_iter().next() else {
            self.set_status("没有可撤销的图片操作（挂图 / 裁剪 / 移除之后才有）");
            cx.notify();
            return;
        };
        match carre_core::history::rollback(0) {
            Ok(summary) => {
                self.reload_specs();
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                self.catalog_tool.left.clear();
                self.catalog_tool.right.clear();
                if let Some(code) = self.catalog_tool.active_code.clone() {
                    self.catalog_select(&code, cx);
                }
                self.set_status(format!(
                    "已撤销「{} · {} · {}」→ {summary}（再按一次继续往前退）",
                    last.code, last.slot, last.action
                ));
            }
            Err(err) => self.set_status(format!("撤销失败：{err}")),
        }
        cx.notify();
    }

    pub fn catalog_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let index = self.catalog_tool.active_pane;
        match key {
            "h" => {
                self.catalog_tool.pane_mut(index).add_guide(true);
                true
            }
            "v" => {
                self.catalog_tool.pane_mut(index).add_guide(false);
                true
            }
            "c" => {
                self.catalog_tool.pane_mut(index).clear_guides();
                true
            }
            "r" => {
                // 走同一条路：旋转 + 记录角度（以前只转不记，切走回来又躺下了）
                self.catalog_rotate();
                true
            }
            "+" | "=" => {
                self.catalog_tool.pane_mut(index).zoom_by(1);
                true
            }
            "-" => {
                self.catalog_tool.pane_mut(index).zoom_by(-1);
                true
            }
            "0" => {
                self.catalog_tool.pane_mut(index).fit();
                true
            }
            "up" | "down" => {
                if self.catalog_tool.rows.is_empty() {
                    return false;
                }
                self.catalog_move_selection(if key == "up" { -1 } else { 1 }, cx);
                true
            }
            _ => false,
        }
    }
}

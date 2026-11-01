//! `CarreApp` 里「audit」这一块（从 history.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn open_audit(&mut self, cx: &mut Context<Self>) {
        self.refresh_audit(cx);
        let count = self
            .catalog_tool
            .audit
            .as_ref()
            .map(|issues| issues.len())
            .unwrap_or(0);
        self.set_status(if count == 0 {
            "体检通过：没有发现借不到 / 文件丢了的情况"
        } else {
            "体检发现问题：每条右边都有「修」，动手前先看一眼说明"
        });
        cx.notify();
    }

    pub fn refresh_audit(&mut self, cx: &mut Context<Self>) {
        let issues = carre_core::audit::audit(&self.catalog, &self.specs);
        self.catalog_tool.audit = Some(issues);
        cx.notify();
    }

    pub fn close_audit(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.audit = None;
        cx.notify();
    }

    /// 修第 `index` 条：只做体检给出的那一个动作，不顺手改别的。
    pub fn apply_audit_fix(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(issue) = self
            .catalog_tool
            .audit
            .as_ref()
            .and_then(|issues| issues.get(index))
            .cloned()
        else {
            return;
        };
        let Some(fix) = issue.fix.clone() else {
            return;
        };
        match fix {
            Fix::ClearShare { code, purpose } => {
                self.catalog.clear_group_share(&code, Some(&purpose));
                match self.catalog.save_groups() {
                    Ok(()) => self.set_status(format!(
                        "已取消 {} 那一组的「{purpose}」共用指定（改回「自己 → 同组 → 同标准」）",
                        self.catalog.group_key(&code)
                    )),
                    Err(err) => self.set_status(format!("取消共用后存盘失败：{err}")),
                }
                self.reload_specs();
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                if let Some(active) = self.catalog_tool.active_code.clone() {
                    self.catalog_select(&active, cx);
                }
            }
            Fix::DetachMissing { code, slot } => {
                let pending = carre_core::history::begin(&code, &slot);
                match carre_core::specs::detach_image(&code, &slot) {
                    Ok(_) => {
                        carre_core::history::end(
                            &code,
                            &slot,
                            "摘除失效声明",
                            "文件本来就不在了",
                            pending,
                        );
                        self.reload_specs();
                        self.rebuild_row_items();
                        self.catalog_tool.coverage_cache = None;
                        self.catalog_tool.left.clear();
                        self.catalog_tool.right.clear();
                        if let Some(active) = self.catalog_tool.active_code.clone() {
                            self.catalog_select(&active, cx);
                        }
                        self.set_status(format!(
                            "已摘掉 {code} 的「{slot}」声明（记录进了「历史…」，能撤销）"
                        ));
                    }
                    Err(err) => self.set_status(format!("摘除失败：{err}")),
                }
            }
        }
        self.refresh_audit(cx);
        cx.notify();
    }

    pub fn audit_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let issues = self.catalog_tool.audit.clone().unwrap_or_default();
        let total = issues.len();

        let head = div()
            .flex()
            .items_center()
            .gap_2()
            .child(widgets::hint(if total == 0 {
                "没有问题：组共用都指得对，声明过的图文件也都在".to_string()
            } else {
                format!("查出 {total} 处 · 都是「不报错、但用不上」的那种问题")
            }))
            .child(div().flex_1())
            .child(
                widgets::button("audit-refresh", "重新体检")
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_audit(cx))),
            );

        let mut list = div()
            .id("audit-list")
            .flex()
            .flex_col()
            .gap_1()
            .h(px(((total as f32) * 62.0 + 24.0).clamp(96.0, 440.0)))
            .min_h_0()
            .overflow_y_scroll();
        if issues.is_empty() {
            list = list.child(
                div()
                    .p_2()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("这一轮没查出问题。挂图 / 并组之后可以再点一次「重新体检」。"),
            );
        }
        for (index, issue) in issues.iter().enumerate() {
            list = list.child(self.audit_row(index, issue, cx));
        }

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(head)
            .child(list)
            .child(widgets::hint(
                "体检只读：不点「修」不会改动任何数据。修完会重新体检一次，可以连着修。",
            ))
            .child(
                div().flex().justify_end().child(
                    widgets::button("audit-close", "关闭")
                        .on_click(cx.listener(|this, _, _, cx| this.close_audit(cx))),
                ),
            );
        self.overlay_frame("数据体检".to_string(), 780.0, body)
    }
}

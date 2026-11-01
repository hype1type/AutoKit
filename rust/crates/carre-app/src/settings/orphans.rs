//! `CarreApp` 里「orphans」这一块（从 settings.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 打开面板：先扫一遍再显示（每次打开都是最新的）。
    pub fn orphan_open(&mut self, cx: &mut Context<Self>) {
        self.show_orphan_cleaner = true;
        self.orphan_scan(cx);
    }

    /// 重新扫描 `pages/media` + `specs/images`，找出没有任何工具页/规格分片引用的图片。
    pub fn orphan_scan(&mut self, cx: &mut Context<Self>) {
        self.orphan_files = carre_core::media::scan_all_orphans();
        self.orphan_picked = vec![false; self.orphan_files.len()];
        let count = self.orphan_files.len();
        let size: u64 = self.orphan_files.iter().map(|file| file.size).sum();
        self.set_status(if count == 0 {
            "扫描完成：没有没人用的图片".to_string()
        } else {
            format!("扫描完成：{count} 张没人用的图片，共 {}", human_size(size))
        });
        cx.notify();
    }

    pub(crate) fn orphan_toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(picked) = self.orphan_picked.get_mut(index) {
            *picked = !*picked;
        }
        cx.notify();
    }

    pub(crate) fn orphan_pick_all(&mut self, on: bool, cx: &mut Context<Self>) {
        for picked in self.orphan_picked.iter_mut() {
            *picked = on;
        }
        cx.notify();
    }

    /// 挪一张进回收目录，并从清单里去掉。
    pub(crate) fn orphan_trash(&mut self, index: usize) -> bool {
        let Some(file) = self.orphan_files.get(index) else {
            return false;
        };
        let path = file.path.clone();
        match carre_core::media::trash_file(&path) {
            Ok(_) => true,
            Err(err) => {
                self.set_status(format!("没能挪走「{}」：{err}", path.display()));
                false
            }
        }
    }

    pub(crate) fn orphan_delete_one(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.orphan_trash(index) {
            self.orphan_files.remove(index);
            self.orphan_picked.remove(index);
            self.set_status("挪进回收目录一张（.trash）");
        }
        cx.notify();
    }

    /// 删掉所有勾选的。逐个挪，失败的不从清单里移除 —— 免得看着删了其实还在。
    pub(crate) fn orphan_delete_picked(&mut self, cx: &mut Context<Self>) {
        let picked: Vec<usize> = self
            .orphan_picked
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(index, _)| index)
            .collect();
        if picked.is_empty() {
            self.set_status("先勾几张（或者点「全选」）");
            cx.notify();
            return;
        }
        let mut done = 0usize;
        let mut failed = Vec::new();
        let mut freed = 0u64;
        // 从后往前删，下标才不会串
        for index in picked.into_iter().rev() {
            let size = self.orphan_files.get(index).map(|f| f.size).unwrap_or(0);
            if self.orphan_trash(index) {
                self.orphan_files.remove(index);
                self.orphan_picked.remove(index);
                done += 1;
                freed += size;
            } else {
                failed.push(index);
            }
        }
        for index in failed {
            if let Some(slot) = self.orphan_picked.get_mut(index) {
                *slot = false;
            }
        }
        self.set_status(if done == 0 {
            "一张都没挪走（看看是不是被别的程序占着）".to_string()
        } else {
            format!(
                "已挪走 {done} 张（{}）到 .trash 回收目录",
                human_size(freed)
            )
        });
        cx.notify();
    }

    pub fn orphan_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let total: u64 = self.orphan_files.iter().map(|file| file.size).sum();
        let picked = self.orphan_picked.iter().filter(|on| **on).count();

        let list = self.orphan_list(cx);
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!(
                "这些图片在 pages/media 或 specs/images 下，但没有任何工具页或规格分片引用：\
                 {count} 个文件，{size}。删除＝挪进对应的 .trash（不真删，后悔了能拿回来）。",
                count = self.orphan_files.len(),
                size = human_size(total)
            )))
            .child(self.orphan_toolbar(picked, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .child(list),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        widgets::button("orphan-close", "关闭").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.show_orphan_cleaner = false;
                                cx.notify();
                            },
                        )),
                    )
                    .child(div().flex_1())
                    .child(widgets::hint("点一行是勾选 · 右上「打开」可以先看一眼")),
            );

        self.overlay_frame("清理未使用的图片".to_string(), 640.0, body)
    }

    /// 文件清单（含空状态）。
    pub(crate) fn orphan_list(&mut self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("orphan-list")
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(300.))
            .overflow_y_scroll();
        if self.orphan_files.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("pages/media 和 specs/images 下都没有没人用的图片。"),
            );
        }
        // 先拷出来：下面要 &mut self 建每一行
        let files: Vec<(String, u64, std::path::PathBuf)> = self
            .orphan_files
            .iter()
            .map(|file| (file.rel.clone(), file.size, file.path.clone()))
            .collect();
        for (index, (rel, size, path)) in files.into_iter().enumerate() {
            let on = self.orphan_picked.get(index).copied().unwrap_or(false);
            list = list.child(self.orphan_row(index, on, rel, size, path, cx));
        }
        list
    }

    /// 清单里的一行：勾选框 + 文件名 + 体积 + 打开 / 删除。
    pub(crate) fn orphan_row(
        &mut self,
        index: usize,
        on: bool,
        rel: String,
        size: u64,
        path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(format!("orphan-{index}")))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(theme::c(if on { theme::ACCENT_SOFT } else { theme::PANEL }))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.orphan_toggle(index, cx)))
            .child(
                div()
                    .w(px(14.))
                    .h(px(14.))
                    .flex_none()
                    .rounded_xs()
                    .border_1()
                    .border_color(theme::c(if on { theme::ACCENT } else { theme::BORDER }))
                    .bg(if on {
                        theme::accent_fill()
                    } else {
                        theme::c(theme::PANEL)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
                    .child(if on { "✓" } else { "" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.))
                    .child(rel),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(human_size(size)),
            )
            .child(
                widgets::tool(SharedString::from(format!("orphan-open-{index}")), "打开").on_click(
                    cx.listener(move |this, _, _, cx| {
                        // 别让点到行上：行是「勾选」，两个按钮各有自己的事
                        cx.stop_propagation();
                        let target = path.to_string_lossy().to_string();
                        this.page_open_link(&target, cx);
                    }),
                ),
            )
            .child(
                widgets::tool(SharedString::from(format!("orphan-del-{index}")), "删除").on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.orphan_delete_one(index, cx)
                    }),
                ),
            )
    }

    /// 全选 / 全不选 / 重新扫描 / 删除选中。
    pub(crate) fn orphan_toolbar(&mut self, picked: usize, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                widgets::button("orphan-all", "全选")
                    .on_click(cx.listener(|this, _, _, cx| this.orphan_pick_all(true, cx))),
            )
            .child(
                widgets::button("orphan-none", "全不选")
                    .on_click(cx.listener(|this, _, _, cx| this.orphan_pick_all(false, cx))),
            )
            .child(
                widgets::button("orphan-rescan", "重新扫描")
                    .on_click(cx.listener(|this, _, _, cx| this.orphan_scan(cx))),
            )
            .child(div().flex_1())
            .child(
                widgets::danger_button("orphan-del-picked", format!("删除选中（{picked}）"))
                    .on_click(cx.listener(|this, _, _, cx| this.orphan_delete_picked(cx))),
            )
    }
}

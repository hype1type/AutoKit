//! 图片的「流水与善后」：历史编辑记录（可回滚）、回收站、数据体检。

use gpui::prelude::*;
use gpui::{div, px, Context};

use crate::state::CarreApp;
use crate::theme;
use crate::widgets;

use super::*;

/// 回收站列表的固定高度。
///
/// 弹窗是居中的：列表高度随条目数变，就会「刚点的那颗按钮跑到别处」。
/// 高度定死、内容多了内部滚动，切 tab 时弹窗一动不动。
const TRASH_LIST_H: f32 = 420.0;

mod audit;
mod image_history;
mod trash;

impl CarreApp {
    // ------------------------------------------------------------------
    // 历史编辑记录（图片回滚）
    // ------------------------------------------------------------------

    /// 按当前范围重读一次历史：记录在磁盘上，回滚后下标会整体错位，必须重来。
    pub(crate) fn refresh_image_history(&mut self) {
        let Some(scope) = self
            .catalog_tool
            .history
            .as_ref()
            .map(|view| view.code.clone())
        else {
            return;
        };
        let rows: Vec<(usize, carre_core::history::ImageEdit)> = carre_core::history::load()
            .into_iter()
            .enumerate()
            .filter(|(_, edit)| scope.is_empty() || edit.code == scope)
            .collect();
        if let Some(view) = self.catalog_tool.history.as_mut() {
            view.rows = rows;
        }
    }

    /// 历史弹层的标题行：范围说明 + 「只看当前编号 / 看全部」。
    pub(crate) fn history_head(
        &mut self,
        scope: &str,
        total: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(widgets::hint(if scope.is_empty() {
                format!("全部编号 · 最近 {total} 条（最多留 100 条）")
            } else {
                format!("只看 {scope} · {total} 条")
            }))
            .child(div().flex_1())
            .child(
                widgets::button(
                    "hist-scope",
                    if scope.is_empty() {
                        "只看当前编号"
                    } else {
                        "看全部"
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_history_scope(cx))),
            )
    }

    /// 记录列表（可滚）：一行一条，点缩略图看大图。
    pub(crate) fn history_list(
        &mut self,
        scope: &str,
        rows: &[(usize, carre_core::history::ImageEdit)],
        total: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("hist-list")
            .flex()
            .flex_col()
            .gap_1()
            // 行数少时不留一大片空白，多了才长到上限再滚动（一行 40px 缩略图 + 边距 ≈ 48）。
            // 上限不能给太高：再往下是说明文字和「关闭」，撑过头就顶出窗口了。
            .h(px(((total as f32) * 48.0 + 24.0).clamp(96.0, 320.0)))
            .min_h_0()
            .overflow_y_scroll();
        if rows.is_empty() {
            list = list.child(
                div()
                    .p_2()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child(if scope.is_empty() {
                        "还没有记录：挂图 / 裁剪 / 移除之后这里才会有东西".to_string()
                    } else {
                        format!("{scope} 还没有图片编辑记录（可以点右上角看全部）")
                    }),
            );
        }
        for (index, edit) in rows.iter() {
            list = list.child(self.history_row(*index, edit.clone(), cx));
        }
        list
    }

    /// 一条历史记录：缩略图 + 时间 / 编号 / 槽位 / 动作 / 变化 + 回滚 / 删除。
    pub(crate) fn history_row(
        &mut self,
        index: usize,
        edit: carre_core::history::ImageEdit,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let thumb = self.history_row_thumb(index, &edit, cx);
        let cells = history_row_cells(&edit);
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(thumb)
            // 五列文字直接挂在行上（不再包一层 flex），列宽与间距跟以前完全一致
            .children(cells)
            .child(
                widgets::button(SharedString::from(format!("hist-undo-{index}")), "回滚").on_click(
                    cx.listener(move |this, _, _, cx| this.rollback_image_edit(index, cx)),
                ),
            )
            // 记录一条条攒着，翻不动的那些得能扔掉（只删记录，不动已经生效的图）
            .child(
                widgets::tool(SharedString::from(format!("hist-forget-{index}")), "删除")
                    .on_click(cx.listener(move |this, _, _, cx| this.forget_image_edit(index, cx))),
            )
    }

    /// 缩略图：点开看大图（40px 分不清是哪一页，回滚前总得看一眼）。
    fn history_row_thumb(
        &mut self,
        index: usize,
        edit: &carre_core::history::ImageEdit,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let preview_path = edit.backup_path();
        let title = format!(
            "{} · {} · {}",
            edit.code,
            if edit.slot.is_empty() {
                "—"
            } else {
                &edit.slot
            },
            if edit.action.is_empty() {
                "编辑"
            } else {
                &edit.action
            }
        );
        let info = format!(
            "{} · 改之前那张：{} · 备份 {}{}",
            edit.time,
            edit.file_before().unwrap_or("（原来没挂图）"),
            bytes_text(edit.backup_size()),
            if edit.note.is_empty() {
                String::new()
            } else {
                format!(" · {}", edit.note)
            }
        );
        thumb_cell(
            SharedString::from(format!("hist-thumb-{index}")),
            edit.thumb_path()
                .and_then(|path| crate::image_view::thumb_render(&path)),
            40.0,
            preview_path.is_some(),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            let Some(path) = preview_path.clone() else {
                this.set_status("这一条没有备份图可看（当时没覆盖文件，只改了声明）");
                cx.notify();
                return;
            };
            this.open_image_preview(vec![path], 0, title.clone(), info.clone(), cx);
        }))
    }

    /// 底部：清空全部历史 + 关闭。
    pub(crate) fn history_footer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                widgets::button("hist-clear", "清空全部历史…").on_click(cx.listener(
                    |this, _, window, cx| {
                        let answer = rfd::MessageDialog::new()
                            .set_title("确认清空")
                            .set_description(
                                "删掉全部历史记录（含备份图）？\n\
                                 已经改好的图不会变，只是以后没得回滚了。",
                            )
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show();
                        window.activate_window();
                        if answer == rfd::MessageDialogResult::Yes {
                            this.clear_image_history(cx);
                        }
                    },
                )),
            )
            .child(div().flex_1())
            .child(
                widgets::button("hist-close", "关闭")
                    .on_click(cx.listener(|this, _, _, cx| this.close_image_history(cx))),
            )
    }

    // ------------------------------------------------------------------
    // 回收站（图 / 工具页 / 模板：一个入口，按功能分 tab）
    // ------------------------------------------------------------------

    /// 四个 tab 的清单一次读齐；保留用户当前看的那个 tab。
    ///
    /// 都是本地小目录（几十个文件），一次读全比「切一次 tab 读一次」省事，
    /// 也不会出现「切回去数字没更新」。
    pub(crate) fn refresh_trash(&mut self, cx: &mut Context<Self>) {
        let tab = self
            .catalog_tool
            .trash
            .as_ref()
            .map(|view| view.tab)
            .unwrap_or(TrashTab::Images);
        self.catalog_tool.trash = Some(TrashView {
            tab,
            images: carre_core::specs::trash_items(),
            pages: carre_core::page::trash_list(),
            templates: carre_core::template::trash_list(),
            entries: carre_core::page::entry_trash_list(),
        });
        cx.notify();
    }

    /// tab 行：按功能分，数字跟着各目录里的实际份数走。
    pub(crate) fn trash_tab_row(
        &mut self,
        tab: TrashTab,
        counts: [usize; 4],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut tabs = div().flex().items_center().gap_1();
        for (index, (which, count)) in [
            (TrashTab::Images, counts[0]),
            (TrashTab::Pages, counts[1]),
            (TrashTab::Templates, counts[2]),
            (TrashTab::Entries, counts[3]),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                widgets::tool_toggle(
                    SharedString::from(format!("trash-tab-{index}")),
                    format!("{} {count}", which.label()),
                    tab == which,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.trash_switch_tab(which, cx))),
            );
        }
        tabs
    }

    /// 「刷新」+「清空这一栏…」。
    ///
    /// 清空是**不可恢复**的那一步：只在有东西时出现，而且先弹确认。
    /// 三个 tab 都有 —— 以前只有图片那条能逐张「挂回去」，页面和模板只能一条条点，
    /// 想彻底扔掉一批就没路可走。
    pub(crate) fn trash_actions(
        &mut self,
        tab: TrashTab,
        here: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut actions = div().flex().items_center().gap_1().child(
            widgets::button("trash-refresh", "刷新")
                .on_click(cx.listener(|this, _, _, cx| this.refresh_trash(cx))),
        );
        if here > 0 {
            let what = match tab {
                TrashTab::Images => format!("{here} 张图"),
                TrashTab::Pages => format!("{here} 个工具页"),
                TrashTab::Templates => format!("{here} 个模板"),
                TrashTab::Entries => format!("{here} 条数据"),
            };
            actions = actions.child(
                widgets::danger_button("trash-empty", "清空这一栏…").on_click(cx.listener(
                    move |this, _, window, cx| {
                        let answer = rfd::MessageDialog::new()
                            .set_title("确认清空")
                            .set_description(format!(
                                "永久删掉回收站里的 {what}？\n\n\
                             这一步不可恢复：删了就不在回收站里了，也没法从「历史…」撤回。\n\
                             还想留着的先点「还原」。"
                            ))
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show();
                        window.activate_window();
                        if answer == rfd::MessageDialogResult::Yes {
                            this.empty_trash_tab(cx);
                        }
                    },
                )),
            );
        }
        actions
    }

    /// 图那一栏：缩略图 + 编号 + 槽位 + 原名 + 时间 + 大小 + 「挂回去」。
    pub(crate) fn trash_image_list(
        &mut self,
        items: &[TrashItem],
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("trash-list")
            .flex()
            .flex_col()
            .gap_1()
            // 固定高度：切 tab 时弹窗不跟着长高/变矮（居中弹窗一改高度就整体跳一下，
            // 刚点过的按钮会跑到别处去），内容多用滚动。
            .h(px(TRASH_LIST_H))
            .min_h_0()
            .overflow_y_scroll();
        if items.is_empty() {
            list = list.child(
                div()
                    .p_2()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("这一栏是空的。移除一张图、或者跑一次「组内去重」，这里就会有东西。"),
            );
        }
        for (index, item) in items.iter().enumerate() {
            list = list.child(self.trash_image_row(index, item, cx));
        }
        list
    }

    /// 回收站里的一张图。
    pub(crate) fn trash_image_row(
        &mut self,
        index: usize,
        item: &TrashItem,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let can_restore = item.can_restore();
        // 点缩略图 → 看大图（挂回去之前先确认这张是不是要的那张）
        let item_path = item.path();
        let preview_path = item_path.is_file().then(|| item_path.clone());
        let (preview_title, preview_info) = trash_preview_labels(item);
        let thumb = thumb_cell(
            SharedString::from(format!("trash-thumb-{index}")),
            crate::image_view::thumb_render(&carre_core::thumb::thumb_path_for(&item_path)),
            40.0,
            preview_path.is_some(),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            let Some(path) = preview_path.clone() else {
                this.set_status("这张图的文件已经不在回收站里了");
                cx.notify();
                return;
            };
            this.open_image_preview(
                vec![path],
                0,
                preview_title.clone(),
                preview_info.clone(),
                cx,
            );
        }));
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(thumb)
            .child(
                div()
                    .w(px(56.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(if item.code.is_empty() {
                        "—".to_string()
                    } else {
                        item.code.clone()
                    }),
            )
            .child(
                div()
                    .w(px(52.))
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(if item.slot.is_empty() {
                        "—".to_string()
                    } else {
                        item.slot.clone()
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.))
                    .child(item.original.clone()),
            )
            .child(
                div()
                    .w(px(116.))
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(item.time.clone()),
            )
            .child(
                div()
                    .w(px(64.))
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(item.size_text()),
            )
            .child(if can_restore {
                widgets::button(SharedString::from(format!("trash-back-{index}")), "挂回去")
                    .on_click(cx.listener(move |this, _, _, cx| this.restore_trash_item(index, cx)))
            } else {
                widgets::button(SharedString::from(format!("trash-no-{index}")), "手动处理")
            })
    }

    /// 页面 / 模板那一栏：名字 + 摘要 + 时间 + 大小 + 「还原」。
    pub(crate) fn trash_file_list(
        &mut self,
        items: &[carre_core::trash::FileItem],
        kind: TrashTab,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("trash-files")
            .flex()
            .flex_col()
            .gap_1()
            .h(px(TRASH_LIST_H))
            .min_h_0()
            .overflow_y_scroll();
        if items.is_empty() {
            list = list.child(
                div()
                    .p_2()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child(match kind {
                        TrashTab::Pages => "还没有删掉的工具页。",
                        TrashTab::Entries => "还没有删掉的条目。",
                        _ => "还没有删掉的模板。",
                    }),
            );
        }
        for (index, item) in items.iter().enumerate() {
            let name = item.name.clone();
            let button = widgets::button(
                SharedString::from(format!("trash-file-back-{index}")),
                "还原",
            );
            let button = match kind {
                TrashTab::Pages => button.on_click(
                    cx.listener(move |this, _, _, cx| this.restore_trash_page(index, cx)),
                ),
                TrashTab::Entries => button.on_click(
                    cx.listener(move |this, _, _, cx| this.restore_trash_entry(index, cx)),
                ),
                _ => button.on_click(
                    cx.listener(move |this, _, _, cx| this.restore_trash_template(index, cx)),
                ),
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .child(
                        div()
                            .w(px(180.))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(name),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(item.note.clone()),
                    )
                    .child(
                        div()
                            .w(px(116.))
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(item.time.clone()),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .text_size(px(11.))
                            .text_color(theme::c(theme::MUTED))
                            .child(item.size_text()),
                    )
                    .child(button),
            );
        }
        list
    }

    // ------------------------------------------------------------------
    // 数据体检（借不到 / 文件丢了这类「不报错的错」）
    // ------------------------------------------------------------------

    /// 一条体检结果：标题 + 右端「修 / 看看」+ 下面一行详情。
    pub(crate) fn audit_row(
        &mut self,
        index: usize,
        issue: &carre_core::audit::Issue,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let fix_label = issue.fix.as_ref().map(|fix| fix.label());
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .px_2()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(issue.title.clone()),
                    )
                    .child(match fix_label {
                        Some(label) => widgets::button(
                            SharedString::from(format!("audit-fix-{index}")),
                            SharedString::from(label.to_string()),
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.apply_audit_fix(index, cx)),
                        ),
                        None => widgets::button(
                            SharedString::from(format!("audit-fix-{index}")),
                            "看看",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let code = this
                                .catalog_tool
                                .audit
                                .as_ref()
                                .and_then(|issues| issues.get(index))
                                .map(|issue| issue.code.clone());
                            if let Some(code) = code {
                                this.close_audit(cx);
                                this.catalog_show(&code, cx);
                            }
                        })),
                    }),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(issue.detail.clone()),
            )
    }
}

/// 回收站每个 tab 底下那段说明（怎么还原、清空意味着什么）。
fn trash_hint(tab: TrashTab, images_empty: bool) -> String {
    match tab {
        TrashTab::Images => {
            if images_empty {
                "回收站目录：carre/data/specs/.trash/".to_string()
            } else {
                "挂回去 = 把文件放回 images/<编号>/ 并把「图.<槽位>」写回去，同时记一条历史（点错了能撤销）。\
                 不知道原编号的（早期版本挪进去的）只能手动把文件放回去。\
                 「清空这一栏」是真删，删了只能重新去手册里找图。"
                    .to_string()
            }
        }
        TrashTab::Pages => "删掉工具页时，页面和它的图片目录一起挪进来；还原会把图片目录也搬回去。\
             清空 = 连图片一起永久删掉。丢掉的模板在「模板」那一栏。"
            .to_string(),
        TrashTab::Templates => "删模板只挪不删：还原回去，原来引用它的页面立刻又能打开。\
             「清空这一栏」才是真删。"
            .to_string(),
        TrashTab::Entries => {
            "删条目只挪不删：还原会把它放回原来的工具页末尾（id 会重新分配，避免和现有条目撞车）。\
             原来那页已经不在了就还原不了，得手动处理。"
                .to_string()
        }
    }
}

/// 历史记录行的五列文字：时间 / 编号 / 槽位 / 动作 / 变化。
///
/// 返回一串直接子元素而不是包一层容器：包了就会多一层 flex，列宽与
/// `flex_1` 的分配都会跟着变，界面上看不出但布局确实动了。
fn history_row_cells(edit: &carre_core::history::ImageEdit) -> Vec<gpui::Div> {
    vec![
        div()
            .w(px(116.))
            .text_size(px(11.))
            .text_color(theme::c(theme::MUTED))
            .child(edit.time.clone()),
        div()
            .w(px(56.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .child(edit.code.clone()),
        div()
            .w(px(52.))
            .text_size(px(11.))
            .text_color(theme::c(theme::MUTED))
            .child(edit.slot.clone()),
        div()
            .w(px(68.))
            .text_size(px(11.))
            .text_color(theme::c(theme::ACCENT))
            .whitespace_nowrap()
            .child(edit.action.clone()),
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(11.))
            .child(edit.delta_text()),
    ]
}

/// 回收站预览弹层的标题 / 说明（空字段用「—」占位）。
fn trash_preview_labels(item: &TrashItem) -> (String, String) {
    let title = format!(
        "{} · {}",
        if item.code.is_empty() {
            "（不知道原编号）"
        } else {
            &item.code
        },
        if item.slot.is_empty() {
            "—"
        } else {
            &item.slot
        }
    );
    let info = format!(
        "{} · {} · 原名 {}{}",
        item.time,
        item.size_text(),
        item.original,
        if item.code.is_empty() {
            " · 不知道是谁的：只能手动放回去"
        } else {
            ""
        }
    );
    (title, info)
}

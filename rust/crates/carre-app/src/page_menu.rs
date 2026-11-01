//! 侧栏工具页的右键菜单。
//!
//! 原来「改名 / 导出 / 删除」都只能点进工具页之后在页面里找，侧栏那一列
//! 工具页只能点一下打开。这里给每个工具页项挂右键，弹一个小菜单，直接做
//! 这些操作 —— 不用先切过去。
//!
//! 菜单里的操作大多依赖「页已经加载」（`page_tool.current` 是那页、`template`
//! 读好了），所以每个动作进去前先 `page_ensure_loaded` 把页顶上来，再做原
//! 来那一套。导出 / 导入要弹系统文件对话框，所以顺手把菜单关了再弹。

use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, SharedString};

use crate::state::CarreApp;
use crate::theme;

/// 菜单里的一项。
enum Action {
    Open,
    Rename,
    ExportMarkdown,
    ExportJson,
    ImportJson,
    Delete,
}

impl CarreApp {
    /// 关闭右键菜单。
    pub fn page_menu_close(&mut self, cx: &mut Context<Self>) {
        self.page_menu = None;
        cx.notify();
    }

    /// 菜单动作的统一入口：先把目标页顶上来（加载），再按动作分派。
    fn page_menu_run(&mut self, page: String, action: Action, cx: &mut Context<Self>) {
        self.page_menu = None;
        self.page_ensure_loaded(&page);
        match action {
            Action::Open => {
                self.switch_tool(&format!("{}{}", crate::tools::pages::PAGE_PREFIX, page), cx);
            }
            Action::Rename => self.page_rename_start(cx),
            Action::ExportMarkdown => self.page_export_markdown(cx),
            Action::ExportJson => self.page_export_json(cx),
            Action::ImportJson => self.page_import_json(cx),
            Action::Delete => {
                self.page_tool.confirm_delete_page = true;
                cx.notify();
            }
        }
    }

    /// 右键菜单面板（绝对定位，盖在侧栏那一列上方）。
    pub fn page_menu_overlay(&self, cx: &mut Context<Self>) -> gpui::Div {
        let Some((page, anchor)) = self.page_menu.clone() else {
            return div();
        };

        // 菜单项：`(标签, 危险与否)`。导出/导入不进菜单里弹对话框，
        // 而是关闭菜单后走各自的 FileDialog。
        let items: Vec<(&str, Action, bool)> = vec![
            ("打开", Action::Open, false),
            ("改名…", Action::Rename, false),
            ("导出 Markdown…", Action::ExportMarkdown, false),
            ("导出 JSON…", Action::ExportJson, false),
            ("导入 JSON…", Action::ImportJson, false),
            ("删除这一页…", Action::Delete, true),
        ];

        let mut list = div().flex().flex_col().py_1();
        for (label, action, danger) in items {
            let page_for_item = page.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("page-menu-{label}")))
                    .px_3()
                    .py_1p5()
                    .text_size(px(12.))
                    .text_color(theme::c(if danger { theme::DANGER } else { theme::TEXT }))
                    .cursor_pointer()
                    .rounded_sm()
                    .hover(|s| s.bg(theme::c(theme::SIDEBAR_HOVER)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page_menu_run(page_for_item.clone(), action, cx);
                    })),
            );
        }

        // 菜单定在锚点右下，夹回窗口内
        let x = anchor.x.min(self.view_w - 180.0).max(4.0);
        let y = anchor.y.min(self.view_h - 220.0).max(4.0);

        div()
            .absolute()
            .inset_0()
            // 点菜单外任意处就关掉（半透明遮罩不挡视觉，但吃掉外面的点击）
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.page_menu_close(cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.page_menu_close(cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(168.))
                    .bg(theme::c(theme::PANEL))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_md()
                    .shadow_sm()
                    // 点在菜单面板上别冒泡到遮罩：否则 mouse-down 先关了菜单，
                    // 菜单项自己的 on_click（mouse-up 后才算）永远没机会触发。
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _: &gpui::MouseDownEvent, _, cx| cx.stop_propagation()),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|_, _: &gpui::MouseDownEvent, _, cx| cx.stop_propagation()),
                    )
                    .child(list),
            )
    }
}

/// 菜单项需要 Copy，否则闭包里 move 不掉。枚举本身 Copy。
impl Copy for Action {}
impl Clone for Action {
    fn clone(&self) -> Self {
        *self
    }
}

// ---------------------------------------------------------------------------
// 条目右键菜单：编辑 / 删除 / 导出（这几件事原来在条目表单标题行上，现在
// 收进右键菜单，标题行只留「保存 / 放弃」）。
// ---------------------------------------------------------------------------

/// 条目菜单里的一项。
#[derive(Clone, Copy, PartialEq)]
enum EntryAction {
    Edit,
    Delete,
    Export,
}

impl CarreApp {
    /// 关闭条目右键菜单。
    pub fn entry_menu_close(&mut self, cx: &mut Context<Self>) {
        self.entry_menu = None;
        cx.notify();
    }

    /// 条目菜单动作的统一入口：先选中这条，再按动作分派。
    fn entry_menu_run(&mut self, id: String, action: EntryAction, cx: &mut Context<Self>) {
        self.entry_menu = None;
        // 选中的未必是右键的那条：先把右键的那条顶上来，再操作
        self.page_select(&id, cx);
        match action {
            EntryAction::Edit => self.page_start_edit(cx),
            EntryAction::Delete => {
                self.page_tool.confirm_delete = true;
                cx.notify();
            }
            EntryAction::Export => self.page_export_entry(cx),
        }
    }

    /// 条目右键菜单面板（绝对定位，盖在条目列表上方）。
    pub fn entry_menu_overlay(&self, cx: &mut Context<Self>) -> gpui::Div {
        let Some((id, anchor)) = self.entry_menu.clone() else {
            return div();
        };

        // 菜单项：编辑（只读时才有意义）、删除、导出。编辑态下「编辑」置灰。
        let editing = self.page_tool.editing;
        let items: Vec<(&str, EntryAction, bool)> = vec![
            ("编辑", EntryAction::Edit, false),
            ("删除…", EntryAction::Delete, true),
            ("导出这一条…", EntryAction::Export, false),
        ];

        let mut list = div().flex().flex_col().py_1();
        for (label, action, danger) in items {
            let id_for_item = id.clone();
            let disabled = action == EntryAction::Edit && editing;
            let mut item = div()
                .id(SharedString::from(format!("entry-menu-{label}")))
                .px_3()
                .py_1p5()
                .text_size(px(12.))
                .text_color(theme::c(if danger {
                    theme::DANGER
                } else if disabled {
                    theme::MUTED
                } else {
                    theme::TEXT
                }))
                .cursor_pointer()
                .rounded_sm()
                .hover(|s| s.bg(theme::c(theme::SIDEBAR_HOVER)))
                .child(label);
            if !disabled {
                item = item.on_click(cx.listener(move |this, _, _, cx| {
                    this.entry_menu_run(id_for_item.clone(), action, cx);
                }));
            }
            list = list.child(item);
        }

        let x = anchor.x.min(self.view_w - 180.0).max(4.0);
        let y = anchor.y.min(self.view_h - 140.0).max(4.0);

        div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.entry_menu_close(cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.entry_menu_close(cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(160.))
                    .bg(theme::c(theme::PANEL))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_md()
                    .shadow_sm()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _: &gpui::MouseDownEvent, _, cx| cx.stop_propagation()),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|_, _: &gpui::MouseDownEvent, _, cx| cx.stop_propagation()),
                    )
                    .child(list),
            )
    }
}

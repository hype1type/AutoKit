//! `CarreApp` 上属于「pick」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    /// 「选型夹」：把零件临时收成一组。
    ///
    /// **只在内存里**（`CatalogState::picks`），不写 config、不落盘，退出就清空。
    /// 选型本来就是「这一会儿要比对 / 报出去的几个件」，存下来只会让下次打开时
    /// 冒出一堆不认识的旧选择。清单可以一键复制，要留存就贴到自己的表里。
    /// 选型夹里的一个小代号格（规格 / T / F）。
    ///
    /// 渲染用的是**克隆出来的那份** `picks`（挂在参数里）：面板里既要遍历
    /// `self.catalog_tool.picks` 又要 `cx.listener`，直接借着会打架。
    /// 焦点/输入仍然落在真身上（`FocusTarget::Pick*`），每帧重新克隆，不会不同步。
    pub(crate) fn pick_input(
        &self,
        picks: &[Pick],
        at: usize,
        field: PickField,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let target = match field {
            PickField::Size => crate::state::FocusTarget::PickSize(at),
            PickField::Material => crate::state::FocusTarget::PickMaterial(at),
            PickField::Surface => crate::state::FocusTarget::PickSurface(at),
        };
        let focused = self.focus == target;
        let Some(pick) = picks.get(at) else {
            return div();
        };
        let editor = match field {
            PickField::Size => &pick.size,
            PickField::Material => &pick.material,
            PickField::Surface => &pick.surface,
        };
        let width = match field {
            PickField::Size => 46.,
            _ => 32.,
        };
        div()
            .w(px(width))
            .h(px(18.))
            .border_1()
            .border_color(theme::c(if focused {
                theme::ACCENT
            } else {
                theme::BORDER
            }))
            .rounded_sm()
            .overflow_hidden()
            .cursor_text()
            .child(editor.element_focused(
                SharedString::from(format!("pick-input-{at}-{field:?}")),
                focused,
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.focus_editor(target, ev.position, window, cx);
                }),
            )
            // 候选项在**抬起**时才摊开：按下就摊的话，同一次点击的抬起
            // 会落在第一行候选上，等于替用户点了一个值。
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _: &gpui::MouseUpEvent, window, cx| {
                    this.catalog_pick_open(at, field, window, cx)
                }),
            )
    }

    /// 点了一格代号格：把它的候选摊开。
    ///
    /// 挂在**抬起**上（见 `pick_input`）：按下就摊的话，同一次点击的抬起
    /// 会落在刚画出来的第一行候选上，用户还没选就填了一个值进去。
    pub(crate) fn catalog_pick_open(
        &mut self,
        at: usize,
        field: PickField,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self
            .catalog_tool
            .pick_menu
            .is_some_and(|(row, f)| row == at && f == field)
        {
            self.catalog_tool.pick_menu = Some((at, field));
        }
        cx.notify();
    }

    /// 一格能有哪几个值。
    ///
    /// 依据分两处，都不是瞎猜的：
    /// - **规格**：这一件规格表里「规格代号」那一列（`specs/parts/<编号>.json`），
    ///   那是手册上印着的一档档尺寸；
    /// - **T / F**：编号规则里的「机械性能/材料代号」「表面处理代号」两张表
    ///   （`carre_core::constants`，Q/CAM 标准件的编号构成就是这么定的）。
    pub(crate) fn pick_options(&self, pick: &Pick, field: PickField) -> Vec<(String, String)> {
        match field {
            PickField::Size => match self.specs.get(&pick.code) {
                Some(spec) => size_options_of(spec),
                None => Vec::new(),
            },
            PickField::Material => carre_core::constants::MATERIAL_MAP
                .iter()
                .map(|(code, note)| (code.to_string(), note.to_string()))
                .collect(),
            PickField::Surface => carre_core::constants::SURFACE_MAP
                .iter()
                .map(|(code, note)| (code.to_string(), note.to_string()))
                .collect(),
        }
    }

    /// 正在填的那一格下面摊开的候选（就是「下拉框」）。
    ///
    /// 打字的字母会跟着过滤，所以「记得开头一个 T」也能一路缩下去；
    /// 没候选时返回 `None`，不留一块空白占位。
    pub(crate) fn pick_menu(
        &mut self,
        picks: &[Pick],
        at: usize,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let pick = picks.get(at)?;
        let field = match self.catalog_tool.pick_menu {
            Some((row, field)) if row == at => field,
            _ => return None,
        };
        let typed = match field {
            PickField::Size => pick.size.text.trim().to_uppercase(),
            PickField::Material => pick.material.text.trim().to_uppercase(),
            PickField::Surface => pick.surface.text.trim().to_uppercase(),
        };
        let options = self.pick_options(pick, field);
        let shown: Vec<(String, String)> = options
            .into_iter()
            .filter(|(value, _)| {
                typed.is_empty()
                    || value.to_uppercase().starts_with(&typed)
                    || value.to_uppercase().contains(&typed)
            })
            .take(60)
            .collect();
        if shown.is_empty() {
            return None;
        }
        let code = pick.code.clone();
        let mut list = div()
            .id(SharedString::from(format!("pick-menu-{at}")))
            .flex()
            .flex_col()
            .w_full()
            .mt_0p5()
            .max_h(px(150.))
            .overflow_y_scroll()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL));
        for (value, note) in shown {
            let value_for_click = value.clone();
            let id = format!("pick-opt-{at}-{code}-{value}");
            list = list.child(
                div()
                    .id(SharedString::from(id))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .text_size(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.catalog_pick_set(at, field, &value_for_click, cx)
                    }))
                    .child(
                        div()
                            .w(px(44.))
                            .flex_none()
                            .font_family(theme::FONT_MONO)
                            .child(value),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(theme::c(theme::MUTED))
                            .child(note),
                    ),
            );
        }
        Some(list.into_any_element())
    }

    /// 下拉里点了一条：写进那一格，然后收起候选。
    pub(crate) fn catalog_pick_set(
        &mut self,
        at: usize,
        field: PickField,
        value: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(pick) = self.catalog_tool.picks.get_mut(at) else {
            return;
        };
        let editor = match field {
            PickField::Size => &mut pick.size,
            PickField::Material => &mut pick.material,
            PickField::Surface => &mut pick.surface,
        };
        editor.text = value.to_string();
        editor.cursor = editor.text.len();
        editor.anchor = None;
        self.catalog_tool.pick_menu = None;
        self.focus = FocusTarget::None;
        cx.notify();
    }

    pub(crate) fn pick_panel(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let picks = self.catalog_tool.picks.clone();
        let count = picks.len();
        let header = self.pick_header(count, cx);
        let body = self.pick_body(&picks, cx);

        let mut panel = div()
            .flex()
            .flex_col()
            .flex_none()
            .border_t_1()
            .border_color(theme::c(theme::BORDER))
            .child(header);
        // 「占左栏多少」用最小高度表达：里面装得下就照这个高度留白，
        // 装不下（比如候选列表摊开）再往上长，不会把列表挤没。
        // 空的时候不给下限 —— 一个空盒子占掉三成高度很怪。
        if count > 0 {
            let ratio = self.catalog_tool.pick_ratio.clamp(
                carre_core::storage::PICK_RATIO_MIN,
                carre_core::storage::PICK_RATIO_MAX,
            );
            panel = panel.min_h(gpui::relative(ratio));
        }
        panel.child(body)
    }

    /// 选型夹标题行：件数 + 复制清单 / 清空。
    pub(crate) fn pick_header(&mut self, count: usize, cx: &mut Context<Self>) -> gpui::Div {
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .child("选型夹"),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(if count > 0 {
                        theme::ACCENT
                    } else {
                        theme::MUTED
                    }))
                    .child(format!("{count} 个")),
            )
            .child(div().flex_1());
        if count > 0 {
            header = header
                .child(
                    widgets::tool("pick-copy", "复制清单")
                        .on_click(cx.listener(|this, _, _, cx| this.catalog_copy_picks(cx))),
                )
                .child(
                    widgets::tool("pick-clear", "清空")
                        .on_click(cx.listener(|this, _, _, cx| this.catalog_clear_picks(cx))),
                );
        }
        header
    }

    /// 选型夹内容：空的时候一句提示，有货就一条条列。
    pub(crate) fn pick_body(&mut self, picks: &[Pick], cx: &mut Context<Self>) -> gpui::AnyElement {
        if picks.is_empty() {
            return div()
                .px_2()
                .pb_1()
                .text_size(px(10.))
                .text_color(theme::c(theme::MUTED))
                .child("点行首的小方框，把零件收进这一组（只在内存里，退出就清空）")
                .into_any_element();
        }
        // 高度交给外面那层（由「设置 · 选型夹高度」的比例定）：
        // 这里只负责「占满剩下的地方，多了自己滚」。以前写死 110 px，
        // 三件以上就得盲滚，下拉更是直接被裁掉。
        let mut rows = div()
            .id("pick-scroll")
            .flex()
            .flex_col()
            .gap_0p5()
            .px_1()
            .pb_1()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for at in 0..picks.len() {
            rows = rows.child(self.pick_row(picks, at, cx));
        }
        rows.into_any_element()
    }

    /// 选型夹里的一件：型号行（点跳到这件）+ 规格/机械性能/表面处理三段。
    pub(crate) fn pick_row(
        &mut self,
        picks: &[Pick],
        at: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let pick = &picks[at];
        let name = self
            .catalog
            .get(&pick.code)
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        let model = pick.model();
        let go = pick.code.clone();
        let drop = pick.code.clone();
        let bare = pick.bare();
        // 候选先算好再拼这一行：下面的长链里还借着 `self`（`pick_input`）
        let menu = self.pick_menu(picks, at, cx);
        let mut row = div()
            .id(SharedString::from(format!("pick-row-{at}-{}", pick.code)))
            .flex()
            .flex_col()
            .gap_0p5()
            .px_1()
            .py_0p5()
            .rounded_sm()
            .text_size(px(11.))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            // 第一行：完整型号 + 名称（点一下跳到这件）
            .child(
                div()
                    .id(SharedString::from(format!("pick-go-{at}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(18.))
                    .cursor_pointer()
                    .whitespace_nowrap()
                    .on_click(cx.listener(move |this, _, _, cx| this.catalog_show(&go, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .font_family(theme::FONT_MONO)
                            .when(!bare, |d| d.text_color(theme::c(theme::ACCENT_DEEP)))
                            .child(model),
                    )
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(120.))
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(10.))
                            .text_color(theme::c(theme::MUTED))
                            .child(name),
                    )
                    .child(
                        widgets::tool(SharedString::from(format!("pick-drop-{at}")), "×").on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.catalog_toggle_pick(&drop, cx);
                            }),
                        ),
                    ),
            )
            // 第二行：规格 / 机械性能 / 表面处理三段代号
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(pick_label("规格▾"))
                    .child(self.pick_input(picks, at, PickField::Size, cx))
                    .child(pick_label("T▾"))
                    .child(self.pick_input(picks, at, PickField::Material, cx))
                    .child(pick_label("F▾"))
                    .child(self.pick_input(picks, at, PickField::Surface, cx)),
            );
        if let Some(menu) = menu {
            row = row.child(menu);
        }
        row
    }
}

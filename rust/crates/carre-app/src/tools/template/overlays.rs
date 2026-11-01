//! `CarreApp` 里「overlays」这一块（从 template.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn template_starter_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(
                "起点决定一开始有哪些块，之后随便加减。名字会自动起，建完再改。",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::button("tpl-start-clause", "标准条文").on_click(cx.listener(
                            |this, _, _, cx| this.template_new(Starter::Clause, cx),
                        )),
                    )
                    .child(
                        widgets::button("tpl-start-part", "零件数据").on_click(cx.listener(
                            |this, _, _, cx| this.template_new(Starter::Part, cx),
                        )),
                    )
                    .child(
                        widgets::button("tpl-start-blank", "空白").on_click(cx.listener(
                            |this, _, _, cx| this.template_new(Starter::Blank, cx),
                        )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(widgets::hint(
                        "「标准条文」= 标准号 + 名称 + 正文 + 示意图 + 出处；「零件数据」= 名称 + 材料 + 备注 + 尺寸表",
                    ))
                    .child(widgets::button("tpl-start-cancel", "取消").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.template_tool.starter_open = false;
                            cx.notify();
                        }),
                    )),
            );
        self.overlay_frame("新建模板".to_string(), 520.0, body)
    }

    pub fn template_block_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(dialog) = self.template_tool.block.as_ref() else {
            return div();
        };
        let kind = dialog.kind.clone();
        let required = dialog.required;
        let full = dialog.width == BlockWidth::Full;
        let index = dialog.index;
        let align = dialog.align;
        let size = dialog.size;
        let bold = dialog.bold;

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.tpl_input_row("显示名", "block-label", FocusTarget::BlockLabel, 56., cx))
            .child(self.tpl_input_row("键", "block-key", FocusTarget::BlockKey, 56., cx))
            .child(widgets::hint(
                "键是数据的落点，模板内唯一。改键不会搬走旧值 —— 旧键的数据会变成孤儿（体检能查到）。",
            ))
            .child(self.tpl_input_row("单位", "block-unit", FocusTarget::BlockUnit, 56., cx))
            .child(self.tpl_input_row("说明", "block-hint", FocusTarget::BlockHint, 56., cx))
            .child(self.template_block_kind_row(&kind, cx))
            .child(self.template_block_flags_row(required, full, bold, cx))
            .child(self.template_block_layout_row(align, size, cx))
            .child(widgets::hint(
                "对齐 / 字号 / 加粗决定录入时「长什么样」；半栏的相邻两块会并排显示",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::primary_button("block-ok", "确定").on_click(
                            cx.listener(|this, _, _, cx| this.template_confirm_block(cx)),
                        ),
                    )
                    .child(
                        widgets::button("block-cancel", "取消").on_click(
                            cx.listener(|this, _, _, cx| this.template_cancel_block(cx)),
                        ),
                    )
                    .child(widgets::hint(format!("第 {} 个块", index + 1))),
            );
        self.overlay_frame("编辑块".to_string(), 520.0, body)
    }

    /// 「类型」那一行：编辑块弹窗里的类型选择。
    pub(crate) fn template_block_kind_row(
        &mut self,
        kind: &BlockKind,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut kinds = div().flex().flex_wrap().gap_1();
        for option in [
            BlockKind::Text,
            BlockKind::LongText,
            BlockKind::Number,
            BlockKind::Date,
            BlockKind::Select,
            BlockKind::Link,
            BlockKind::Image,
            BlockKind::Heading,
            BlockKind::Divider,
        ] {
            let picked = option.clone();
            let active = option == *kind;
            kinds = kinds.child(
                widgets::tool_toggle(
                    SharedString::from(format!("tpl-kind-{}", option.as_str())),
                    option.as_str().to_string(),
                    active,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.template_block_kind(picked.clone(), cx)),
                ),
            );
        }
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(template_form_label("类型"))
            .child(kinds)
    }

    /// 必填 / 整栏 / 加粗三个开关。
    pub(crate) fn template_block_flags_row(
        &mut self,
        required: bool,
        full: bool,
        bold: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .gap_2()
            .child(
                widgets::checkbox("block-required", "必填", required).on_click(cx.listener(
                    move |this, _, _, cx| this.template_block_flags(!required, full, cx),
                )),
            )
            .child(widgets::checkbox("block-full", "整栏", full).on_click(
                cx.listener(move |this, _, _, cx| this.template_block_flags(required, !full, cx)),
            ))
            .child(
                widgets::checkbox("block-bold", "加粗", bold).on_click(cx.listener(
                    move |this, _, _, cx| this.template_block_layout(None, None, Some(!bold), cx),
                )),
            )
    }

    /// 对齐 + 字号（两段并排）。
    pub(crate) fn template_block_layout_row(
        &mut self,
        align: Align,
        size: FontScale,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut aligns = div().flex().gap_1();
        for (id, label, value) in [
            ("left", "左", Align::Left),
            ("center", "居中", Align::Center),
            ("right", "靠右", Align::Right),
        ] {
            aligns = aligns.child(
                widgets::tool_toggle(
                    SharedString::from(format!("block-align-{id}")),
                    label,
                    align == value,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.template_block_layout(Some(value), None, None, cx)
                })),
            );
        }
        let mut sizes = div().flex().gap_1();
        for (id, label, value) in [
            ("s", "小", FontScale::Small),
            ("m", "正常", FontScale::Normal),
            ("l", "大", FontScale::Large),
        ] {
            sizes = sizes.child(
                widgets::tool_toggle(
                    SharedString::from(format!("block-size-{id}")),
                    label,
                    size == value,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.template_block_layout(None, Some(value), None, cx)
                })),
            );
        }
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(template_form_label("对齐"))
            .child(aligns)
            .child(template_form_label("字号"))
            .child(sizes)
    }

    pub fn template_column_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        if self.template_tool.column.is_none() {
            return div();
        }
        let body =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.tpl_input_row("键", "col-key", FocusTarget::ColumnKey, 56., cx))
                .child(self.tpl_input_row("表头", "col-header", FocusTarget::ColumnHeader, 56., cx))
                .child(widgets::hint("表头可以分好几段，用空格隔开：`对边 s max`"))
                .child(self.tpl_input_row("单位", "col-unit", FocusTarget::ColumnUnit, 56., cx))
                .child(self.tpl_input_row("宽度", "col-width", FocusTarget::ColumnWidth, 56., cx))
                .child(widgets::hint("宽度填数字（像素），留空自动分"))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(widgets::primary_button("col-ok", "确定").on_click(
                            cx.listener(|this, _, _, cx| this.template_confirm_column(cx)),
                        ))
                        .child(widgets::button("col-cancel", "取消").on_click(
                            cx.listener(|this, _, _, cx| this.template_cancel_column(cx)),
                        )),
                );
        self.overlay_frame("编辑列".to_string(), 460.0, body)
    }

    pub fn template_delete_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let origin = self.template_tool.origin.clone();
        let used = carre_core::page::pages_using_template(&origin);
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!(
                "「{origin}」会被挪进 templates/.trash，不是直接删；想找回可以手动搬回来。"
            )))
            .when(!used.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::c(theme::DANGER))
                        .child(format!(
                            "注意：{} 个页面正在用它（{}），删了这些页面就不知道按什么录了。",
                            used.len(),
                            used.join("、")
                        )),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::danger_button("tpl-del-ok", "删除")
                            .on_click(cx.listener(|this, _, _, cx| this.template_delete(cx))),
                    )
                    .child(
                        widgets::button("tpl-del-cancel", "取消").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.template_tool.confirm_delete = false;
                                cx.notify();
                            },
                        )),
                    ),
            );
        self.overlay_frame("删除模板".to_string(), 480.0, body)
    }
}

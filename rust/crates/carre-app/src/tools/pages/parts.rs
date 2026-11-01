//! 数据页「标准件」块：左边搜型号，右边看规格，顺手生成螺纹名称。
//!
//! 为什么要拆成左右两栏：录一条检测记录时，最常做的两件事是「挑零件」和
//! 「确认挑的是不是那个零件」—— 以前只有一列搜索 + 列表，挑完还得跳去目录看
//! 规格再跳回来。现在点一条就在右边显出它的标准件图 / 规格表，不用来回跳。
//!
//! 块里一行存成 `型号` 或 `型号<Tab>名称`：
//! - 只存型号时，名称现查目录（目录里改了名，页面上跟着变）；
//! - 带名称时是「这一条自己的叫法」—— 比如螺纹生成的 `螺母-M05*0.8`。

use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, SharedString};

use carre_core::block::BlockDef;
// 编号 / 选型文本的解析规则已经搬进 `carre_core::partcode`（那边有单测），
// 这里转出去，模块内和调用方都还按 `parts::xxx` 用。
pub use carre_core::partcode::{
    auto_diameter, catalog_code_of, join_part_line, parse_parts_text, split_part_line,
};
use carre_core::thread;

use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::widgets;

/// 螺纹区有哪两个输入框（渲染时按字段取那一个）。
#[derive(Debug, Clone, Copy)]
pub(super) enum ThreadField {
    Noun,
    Dia,
}

/// 一行的显示名称：自己带名字就用它，否则现查目录。
pub fn part_display_name(app: &CarreApp, model: &str, own_name: &str) -> String {
    if !own_name.trim().is_empty() {
        return own_name.trim().to_string();
    }
    let code = catalog_code_of(&app.catalog, model);
    app.catalog
        .get(&code)
        .map(|entry| entry.name.clone())
        .unwrap_or_default()
}

impl CarreApp {
    /// 「标准件」块：编辑态左挑选右看规格，只读态一行一条可点。
    pub(super) fn page_parts_field(
        &mut self,
        index: usize,
        block: &BlockDef,
        readonly: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let lines = self.parts_lines(index);
        if readonly {
            return self.parts_readonly_list(index, &lines, cx);
        }

        let title = div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(if lines.is_empty() {
                        "还没有：左边输型号，点一条加进来".to_string()
                    } else {
                        format!("已加 {} 个 · 点一行右边看规格", lines.len())
                    }),
            )
            .child(div().flex_1())
            .child(
                widgets::button(
                    SharedString::from(format!("part-paste-{index}")),
                    "粘贴选型…",
                )
                .on_click(cx.listener(move |this, _, _, cx| this.page_parts_paste(index, cx))),
            );

        let left = div()
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .min_w_0()
            .child(self.parts_search_box(index, cx))
            .child(self.parts_hits_box(index, cx))
            .child(self.parts_added_list(index, &lines, cx));

        let picked = self.parts_picked(&lines);
        let right = self.parts_spec_panel(index, &lines, picked.as_deref(), cx);

        let mut panel = div().flex().flex_col().gap_1().w_full().child(title).child(
            div()
                .flex()
                .gap_2()
                .w_full()
                .items_start()
                .child(left)
                .child(right),
        );

        // 螺纹名生成器独占一整行：挤在 268 px 的右栏里，件名框只剩几十像素，
        // 输入框和螺距 chips 换行换到看不见 —— 它本来就是个「填三步看结果」的东西。
        if let Some(model) = picked {
            let own_name = lines
                .iter()
                .find(|line| split_part_line(line).0 == model)
                .map(|line| split_part_line(line).1)
                .unwrap_or_default();
            let name = part_display_name(self, &model, &own_name);
            panel = panel.child(self.parts_thread_box(index, &model, &name, &own_name, cx));
        }
        let _ = block;
        panel
    }

    /// 块里存的行（去掉空行）。
    fn parts_lines(&self, index: usize) -> Vec<String> {
        self.page_tool
            .draft
            .as_ref()
            .and_then(|draft| draft.blocks.get(index))
            .map(|editor| {
                editor
                    .text
                    .lines()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 只读态：一行一条，点一下就跳到目录看原图。
    fn parts_readonly_list(
        &mut self,
        index: usize,
        lines: &[String],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut column = div().flex().flex_col().gap_1().w_full();
        if lines.is_empty() {
            return column.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("（还没挂标准件）"),
            );
        }
        for (at, line) in lines.iter().enumerate() {
            let (model, own) = split_part_line(line);
            let name = part_display_name(self, &model, &own);
            let model_for_click = model.clone();
            // 只读态最常干的一件事是「把这条报出去」：`型号 名称` 一整行复制
            let copy_text = format!("{} {}", model, name).trim().to_string();
            column = column.child(
                div()
                    .id(SharedString::from(format!("part-row-{index}-{model}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .text_size(px(12.))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page_open_in_catalog(&model_for_click, cx)
                    }))
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(model),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(theme::c(theme::MUTED))
                            .child(name),
                    )
                    .child(
                        widgets::tool(
                            SharedString::from(format!("part-ro-copy-{index}-{at}")),
                            "复制名称",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // 行本身是「跳目录」，复制按钮不能再顺带把页面跳走
                            cx.stop_propagation();
                            this.copy_text(&copy_text, cx)
                        })),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::ACCENT))
                            .child("查看 ↗"),
                    ),
            );
        }
        column
    }

    /// 搜索框（旁边是「回车加第一条」的提示）。
    fn parts_search_box(&mut self, index: usize, cx: &mut Context<Self>) -> gpui::Div {
        let focused = self.focus == FocusTarget::EntryParts(index);
        let input = div()
            .flex_1()
            .min_w_0()
            .h(px(28.))
            .border_1()
            .border_color(theme::c(if focused {
                theme::ACCENT
            } else {
                theme::BORDER
            }))
            .rounded_sm()
            .overflow_hidden()
            .cursor_text()
            .child(
                self.page_tool
                    .parts_search
                    .element_focused(SharedString::from(format!("entry-parts-{index}")), focused),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::EntryParts(index), ev.position, window, cx);
                    this.page_parts_focus(index, cx);
                }),
            );
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(input)
            .child(widgets::hint(if focused {
                "回车加第一条"
            } else {
                "输型号（Q3）或名称（螺栓）"
            }))
    }

    /// 候选列表（只有搜索框有焦点、且有命中才显示）。
    fn parts_hits_box(&mut self, index: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.focus != FocusTarget::EntryParts(index) || self.page_tool.parts_hits.is_empty() {
            return div().into_any_element();
        }
        let hits = self.page_tool.parts_hits.clone();
        let mut list = div()
            .id(SharedString::from(format!("part-hits-{index}")))
            .flex()
            .flex_col()
            .w_full()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .max_h(px(180.))
            .overflow_y_scroll();
        for code in hits {
            let name = self
                .catalog
                .get(&code)
                .map(|entry| entry.name.clone())
                .unwrap_or_default();
            let code_for_add = code.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("part-hit-{index}-{code}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .text_size(px(12.))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::c(theme::ROW_HOVER)))
                    .child(
                        div()
                            .w(px(64.))
                            .flex_none()
                            .font_family(theme::FONT_MONO)
                            .child(code.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(theme::c(theme::MUTED))
                            .child(name),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page_parts_add(index, &code_for_add, cx)
                    })),
            );
        }
        list.into_any_element()
    }

    /// 已加入的列表：点一行右边看它的规格，↗ 跳目录，× 移出。
    fn parts_added_list(
        &mut self,
        index: usize,
        lines: &[String],
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let picked = self.page_tool.parts_pick.clone();
        // 不再自己限高：整个表单现在是能滚的，列表长了就跟着页面往下走 ——
        // 套一层看不见条的内部滚动，用户只会以为「下面就这些了」。
        let mut list = div()
            .id(SharedString::from(format!("part-added-{index}")))
            .flex()
            .flex_col()
            .gap_0p5()
            .w_full();
        if lines.is_empty() {
            return list
                .child(
                    div()
                        .p_2()
                        .text_size(px(11.))
                        .text_color(theme::c(theme::HINT_TEXT))
                        .child("空的：上面搜型号，点一条就进来"),
                )
                .into_any_element();
        }
        for line in lines {
            let (model, own) = split_part_line(line);
            let name = part_display_name(self, &model, &own);
            let selected = picked.as_deref() == Some(model.as_str());
            let model_for_click = model.clone();
            let model_for_jump = model.clone();
            let model_for_remove = model.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!(
                        "part-added-row-{index}-{model}"
                    )))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(if selected {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    }))
                    .when(selected, |d| d.bg(theme::c(theme::ACCENT_SOFT)))
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.page_parts_pick(&model_for_click, cx)
                        }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(model.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(theme::c(theme::MUTED))
                            .child(name),
                    )
                    .child(
                        widgets::tool(
                            SharedString::from(format!("part-jump-{index}-{model}")),
                            "↗",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.page_open_in_catalog(&model_for_jump, cx)
                        })),
                    )
                    .child(
                        widgets::tool(
                            SharedString::from(format!("part-drop-{index}-{model}")),
                            "×",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.page_parts_remove(index, &model_for_remove, cx)
                        })),
                    ),
            );
        }
        list.into_any_element()
    }

    /// 现在右栏该看哪一件：显式点过的优先，否则看最近加的那一件。
    fn parts_picked(&self, lines: &[String]) -> Option<String> {
        self.page_tool
            .parts_pick
            .clone()
            .filter(|pick| lines.iter().any(|line| split_part_line(line).0 == *pick))
            .or_else(|| lines.last().map(|line| split_part_line(line).0))
    }

    /// 右栏：选中那一件的标准件图（没有就摊规格表）。
    fn parts_spec_panel(
        &mut self,
        index: usize,
        lines: &[String],
        picked: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(model) = picked.map(str::to_string) else {
            return div()
                .w(px(268.))
                .flex_none()
                .p_2()
                .rounded_sm()
                .border_1()
                .border_color(theme::c(theme::BORDER))
                .text_size(px(11.))
                .text_color(theme::c(theme::HINT_TEXT))
                .child("点左边一条，这里显示它的标准件图");
        };

        let own_name = lines
            .iter()
            .find(|line| split_part_line(line).0 == model)
            .map(|line| split_part_line(line).1)
            .unwrap_or_default();
        let name = part_display_name(self, &model, &own_name);
        let code = catalog_code_of(&self.catalog, &model);
        let (standard, page_no) = self
            .catalog
            .get(&code)
            .map(|entry| (entry.standard.clone(), entry.page))
            .unwrap_or_default();
        let mut meta = format!("页次 {}", page_no);
        if !standard.is_empty() {
            meta = format!("{standard} · {meta}");
        }
        // ---- 标题：型号 + 名称 ----
        let copy_text = format!("{} {}", model, part_display_name(self, &model, &own_name));
        let head = self.parts_spec_head(index, &model, &name, &meta, copy_text, cx);

        // ---- 图：放**标准件图**（就是这件本身长什么样）----
        // 以前取的是「规格」图：那是一页手册上的尺寸表，缩到 268 px 宽根本认不出
        // 是哪个件，还常常是同一页扫描件被几件共用。标准件图是单件实物 / 简图，
        // 才是「确认挑的是不是这个」要看的东西。没有标准件图就摊规格表。
        let spec = self.specs.get(&code).cloned();
        let image = spec.as_ref().and_then(|value| {
            carre_core::specs::part_image_path(value, carre_core::specs::SLOT_PART, Some(&code))
        });
        let body = match image {
            Some(path) if path.is_file() => self.parts_spec_image(&path, cx),
            _ => self.parts_spec_fallback(spec.as_ref()),
        };

        div()
            .w(px(268.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .child(head)
            .child(body)
    }

    /// 右栏标题：型号 + 名称 + 标准/页次。
    fn parts_spec_head(
        &mut self,
        index: usize,
        model: &str,
        name: &str,
        meta: &str,
        copy_text: String,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut head = div().flex().flex_col().gap_0p5().w_full().child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(theme::FONT_MONO)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(12.))
                        .child(model.to_string()),
                )
                // 复制「型号 + 名称」：报料、写记录都是这个格式
                .child(
                    widgets::tool(SharedString::from(format!("part-copy-{index}")), "复制名称")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.copy_text(&copy_text, cx)),
                        ),
                ),
        );
        if !name.is_empty() {
            head = head.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(name.to_string()),
            );
        }
        head.child(
            div()
                .text_size(px(10.))
                .text_color(theme::c(theme::MUTED))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(meta.to_string()),
        )
    }

    /// 标准件图（等比铺在 268×150 的框里）。
    fn parts_spec_image(&mut self, path: &std::path::Path, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .w_full()
            .h(px(150.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::SHEET_BG))
            .overflow_hidden()
            .child(match crate::image_view::page_thumb_async(path, cx) {
                crate::image_view::PageThumb::Ready(texture) => gpui::img(texture)
                    .max_w_full()
                    .max_h_full()
                    .object_fit(gpui::ObjectFit::Contain)
                    .into_any_element(),
                crate::image_view::PageThumb::Pending => div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .child("解码中…")
                    .into_any_element(),
                crate::image_view::PageThumb::Failed => div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::DANGER))
                    .child("标准件图读不出来")
                    .into_any_element(),
            })
    }

    /// 没有标准件图：把规格表的前几行摊出来（有表总比一片空白强）。
    fn parts_spec_fallback(&mut self, spec: Option<&serde_json::Value>) -> gpui::Div {
        let table = spec
            .and_then(|value| value.get("表"))
            .and_then(|value| value.as_array())
            .and_then(|tables| tables.first());
        match table {
            Some(table) => self.parts_spec_table(table),
            None => div()
                .p_2()
                .rounded_sm()
                .bg(theme::c(theme::SHEET_BG))
                .text_size(px(10.))
                .text_color(theme::c(theme::HINT_TEXT))
                .child("这件还没有标准件图（去目录挂「标准件」图）"),
        }
    }

    /// 规格表的前几行（列名 + 5 行数据，够认出「是不是这个件」）。
    fn parts_spec_table(&self, table: &serde_json::Value) -> gpui::Div {
        let columns: Vec<(String, String)> = table
            .get("列")
            .and_then(|value| value.as_array())
            .map(|columns| {
                columns
                    .iter()
                    .map(|column| {
                        let key = column
                            .get("键")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let header = column
                            .get("表头")
                            .and_then(|v| v.as_array())
                            .map(|parts| {
                                parts
                                    .iter()
                                    .filter_map(|p| p.as_str())
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            })
                            .filter(|text| !text.trim().is_empty())
                            .unwrap_or_else(|| key.clone());
                        (key, header)
                    })
                    .collect()
            })
            .unwrap_or_default();
        if columns.is_empty() {
            return div();
        }

        // 只摊前 4 列：右栏就 268 px，列一多就被裁掉半截（看得出「这一列是 M10」
        // 就够认件了，再多也没地方放）
        let columns: Vec<(String, String)> = columns.into_iter().take(4).collect();
        let mut head = div()
            .flex()
            .gap_1()
            .px_1()
            .py_1()
            .bg(theme::c(theme::SHEET_BG))
            .text_size(px(10.))
            .text_color(theme::c(theme::MUTED));
        for (_, header) in columns.iter() {
            head = head.child(
                div()
                    .w(px(50.))
                    .flex_none()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(header.clone()),
            );
        }

        let mut body = div().flex().flex_col().w_full();
        let rows = table
            .get("行")
            .and_then(|value| value.as_array())
            .map(|rows| rows.iter().take(5).collect::<Vec<_>>())
            .unwrap_or_default();
        for row in rows {
            let mut line = div().flex().gap_1().px_1().py_0p5().text_size(px(10.));
            for (key, _) in columns.iter() {
                let cell = row
                    .get(key)
                    .map(|value| match value {
                        serde_json::Value::String(text) => text.clone(),
                        other => other.to_string().trim_matches('"').to_string(),
                    })
                    .unwrap_or_default();
                line = line.child(
                    div()
                        .w(px(50.))
                        .flex_none()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(cell),
                );
            }
            body = body.child(line);
        }

        div()
            .w_full()
            .rounded_sm()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .overflow_hidden()
            .child(head)
            .child(body)
    }

    /// 螺纹名称：件名 + 公称直径 + 粗牙/细牙 → `螺母-M05*0.8`。
    fn parts_thread_box(
        &mut self,
        index: usize,
        model: &str,
        name: &str,
        own_name: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        // 公称直径按这一件的型号自动解析（手动改＝纠错，见 `page_thread_sync_dia`）。
        // 放在渲染前再同步一次：进编辑态、从列表恢复选中的路径都能覆盖到。
        // 返回值：Some(true)=这格是人改的，Some(false)=还是解析值，None=看不出直径。
        let dia_source = self.page_thread_sync_dia(model);
        let dia = self.page_tool.thread_dia.text.trim().to_string();
        let noun = self.page_tool.thread_noun.text.trim().to_string();
        let pitches = thread::pitches(&dia);
        let picked = self.page_tool.thread_pitch.clone();
        // 选中的螺距不在这一档里就退回第一个（换了直径不该留着一个不存在的螺距）
        let current = if pitches.iter().any(|(p, _)| p == &picked) {
            picked
        } else {
            pitches.first().map(|(p, _)| p.clone()).unwrap_or_default()
        };
        let preview = thread::part_name(&noun, &dia, &current);
        let hint = if own_name.trim().is_empty() && !name.trim().is_empty() {
            format!("现在用目录名「{name}」，点「用这个名称」换成螺纹写法")
        } else {
            "件名可以改（默认取这一件的产品名称）".to_string()
        };

        let noun_focused = self.focus == FocusTarget::EntryThreadNoun(index);
        let dia_focused = self.focus == FocusTarget::EntryThreadDia(index);
        let (noun_box, dia_box) = self.parts_thread_inputs(index, noun_focused, dia_focused, cx);
        let chips = self.parts_thread_chips(index, &pitches, &current, cx);
        let actions = self.parts_thread_actions(index, model, &preview, cx);

        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .pt_1()
            .border_t_1()
            .border_color(theme::c(theme::BORDER))
            // 直径一行、件名一行：挤在一行时件名会被压成「件名，如 螺…」
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .child("公称直径")
                    .child(dia_box)
                    // 自动解析出来的标「自动」，手改过（纠错）标「手填」
                    .children(dia_source.map(|manual| {
                        div()
                            .flex_none()
                            .text_size(px(9.))
                            .text_color(theme::c(if manual {
                                theme::ACCENT
                            } else {
                                theme::HINT_TEXT
                            }))
                            .child(if manual { "手填" } else { "自动" })
                    })),
            )
            .child(chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .child("件名")
                    .child(noun_box),
            )
            // 预览单独占一行：件名长的时候（`六角法兰面承面带齿螺母-M05*0.8`）
            // 跟按钮挤一行会被截成「…-M0」，看不出生成的是不是对的。
            // 这里**不要**省略号：放在 `flex_col` 里的 `w_full + text_ellipsis`
            // 量出来的可用宽度是 0，整行只剩一个「…」。宁可换行也要看得见全文。
            .child(
                div()
                    .w_full()
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .font_family(theme::FONT_MONO)
                    .child(if preview.is_empty() {
                        "—".to_string()
                    } else {
                        preview
                    }),
            )
            .child(actions)
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child(hint),
            )
    }

    /// 螺纹区的两个输入框：件名（占剩余宽度）+ 公称直径（固定 58px）。
    fn parts_thread_inputs(
        &mut self,
        index: usize,
        noun_focused: bool,
        dia_focused: bool,
        cx: &mut Context<Self>,
    ) -> (gpui::Div, gpui::Div) {
        let noun_box = div()
            .flex_1()
            .min_w_0()
            .h(px(24.))
            .border_1()
            .border_color(theme::c(if noun_focused {
                theme::ACCENT
            } else {
                theme::BORDER
            }))
            .rounded_sm()
            .overflow_hidden()
            .cursor_text()
            .child(self.editor_box(index, ThreadField::Noun, noun_focused))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::EntryThreadNoun(index), ev.position, window, cx);
                }),
            );
        let dia_box = div()
            .w(px(58.))
            .h(px(24.))
            .border_1()
            .border_color(theme::c(if dia_focused {
                theme::ACCENT
            } else {
                theme::BORDER
            }))
            .rounded_sm()
            .overflow_hidden()
            .cursor_text()
            .child(self.editor_box(index, ThreadField::Dia, dia_focused))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::EntryThreadDia(index), ev.position, window, cx);
                }),
            );
        (noun_box, dia_box)
    }

    /// 螺距小标签：粗牙/细牙各一个，点一下换。
    fn parts_thread_chips(
        &mut self,
        index: usize,
        pitches: &[(String, bool)],
        current: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut chips = div().flex().flex_wrap().gap_1().w_full();
        for (pitch, coarse) in pitches.iter() {
            let selected = pitch == current;
            let label = if *coarse {
                format!("{pitch} 粗")
            } else {
                format!("{pitch} 细")
            };
            let pitch_for_click = pitch.clone();
            chips = chips.child(
                div()
                    .id(SharedString::from(format!(
                        "thread-pitch-{index}-{pitch}-{coarse}"
                    )))
                    .px_1()
                    .py_0p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::c(if selected {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    }))
                    .when(selected, |d| {
                        d.bg(theme::c(theme::ACCENT_SOFT))
                            .text_color(theme::c(theme::ACCENT_DEEP))
                    })
                    .text_size(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page_thread_set_pitch(&pitch_for_click, cx)
                    }))
                    .child(label),
            );
        }
        if pitches.is_empty() {
            chips = chips.child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::HINT_TEXT))
                    .child("输一个公称直径（如 M5 / M10）"),
            );
        }
        chips
    }

    /// 「用这个名称 / 复制」那一行。
    fn parts_thread_actions(
        &mut self,
        index: usize,
        model: &str,
        preview: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let name_for_apply = preview.to_string();
        let name_for_copy = format!("{model} {preview}");
        let model_for_apply = model.to_string();
        div()
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .child(div().flex_1())
            .child(
                widgets::tool(
                    SharedString::from(format!("thread-apply-{index}")),
                    "用这个名称",
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page_parts_apply_name(&model_for_apply, &name_for_apply, cx)
                })),
            )
            .child(
                widgets::tool(SharedString::from(format!("thread-copy-{index}")), "复制").on_click(
                    cx.listener(move |this, _, _, cx| this.copy_text(&name_for_copy, cx)),
                ),
            )
    }

    /// 螺纹区两个输入框的渲染（借 `page_tool` 里那两个 Editor）。
    fn editor_box(&self, index: usize, field: ThreadField, focused: bool) -> gpui::AnyElement {
        let editor = match field {
            ThreadField::Noun => &self.page_tool.thread_noun,
            ThreadField::Dia => &self.page_tool.thread_dia,
        };
        editor
            .element_focused(
                SharedString::from(format!("thread-{index}-{field:?}")),
                focused,
            )
            .into_any_element()
    }
}

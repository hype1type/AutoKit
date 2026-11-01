//! 「新建工具页」向导：字段定义、向导里的增删改、以及它自己的弹层。

use gpui::prelude::*;
use gpui::{div, px, Context, SharedString};

use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::widgets;

use super::*;

/// 向导里可以翻的三个开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardToggle {
    Bold,
    Full,
    Required,
}

pub struct WizardField {
    /// 字段名 = 显示名；键在创建时按它去重生成。
    pub label: Editor,
    pub kind: BlockKind,
    pub required: bool,
    pub width: BlockWidth,
    pub align: Align,
    pub size: FontScale,
    pub bold: bool,
}

impl WizardField {
    fn new(label: &str, kind: BlockKind) -> Self {
        let defaults = BlockDef::new(label, kind.clone()).with_layout_defaults();
        let mut label_editor = Editor::new(false, label);
        label_editor.family = SharedString::from(theme::FONT_UI);
        label_editor.font_size = 12.5;
        label_editor.line_height = 18.0;
        Self {
            label: label_editor,
            kind,
            required: false,
            width: defaults.width,
            align: defaults.align,
            size: defaults.size,
            bold: defaults.bold,
        }
    }
}

/// 新建工具页的向导：页名 + 说明 + 一串字段。
///
/// 建完这一页的模板就**锁定**了（`Template::locked`），所以字段必须在这里
/// 一次定全 —— 界面上会把这句话写在按钮旁边。
pub struct PageWizard {
    pub name: Editor,
    pub note: Editor,
    pub fields: Vec<WizardField>,
    /// 下面「字段设置」里正在改第几个。
    pub selected: usize,
    /// 要不要带一张表（尺寸表那种多行数据）。
    pub with_table: bool,
}

impl CarreApp {
    // 界面
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 新建工具页（向导）
    //
    // 「该工具页的模板定死、无法更改」是用户的要求，也是数据安全的要求：
    // 字段中途变了，老条目就有一半对不上表单。所以字段只在这里定一次，
    // 建完立即锁定（模板文件里 `锁定: true`），模板页只能看不能改。
    // ------------------------------------------------------------------
    pub fn wizard_open(&mut self, cx: &mut Context<Self>) {
        let mut name = Editor::new(false, "");
        name.family = SharedString::from(theme::FONT_UI);
        name.font_size = 14.0;
        name.line_height = 20.0;
        name.placeholder = "例如：检验记录 / 供应商价目".to_string();
        let mut note = Editor::new(false, "");
        note.family = SharedString::from(theme::FONT_UI);
        note.font_size = 12.5;
        note.line_height = 18.0;
        note.placeholder = "一句话说明这一页收什么（可不填）".to_string();

        let mut fields = vec![
            WizardField::new("名称", BlockKind::Text),
            WizardField::new("备注", BlockKind::LongText),
        ];
        fields[0].required = true;
        self.page_tool.wizard = Some(PageWizard {
            name,
            note,
            fields,
            selected: 0,
            with_table: false,
        });
        self.focus = FocusTarget::WizardName;
        self.set_status("新建工具页：页名 + 字段一次定全，建好后字段随页锁定");
        cx.notify();
    }

    pub fn wizard_cancel(&mut self, cx: &mut Context<Self>) {
        self.page_tool.wizard = None;
        self.focus = FocusTarget::None;
        self.set_status("没建：工具页向导已关掉");
        cx.notify();
    }

    /// Tab / Enter 在「页名 → 说明 → 各字段名」之间走，同时把下面的
    /// 「字段设置」切到刚跳到的那一行。
    pub fn wizard_next_field(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(wizard) = self.page_tool.wizard.as_ref() else {
            return;
        };
        let total = 2 + wizard.fields.len();
        let current = match self.focus {
            FocusTarget::WizardName => 0,
            FocusTarget::WizardNote => 1,
            FocusTarget::WizardField(index) => 2 + index,
            _ => 0,
        };
        let next = if back {
            (current + total - 1) % total
        } else {
            (current + 1) % total
        };
        self.focus = match next {
            0 => FocusTarget::WizardName,
            1 => FocusTarget::WizardNote,
            n => FocusTarget::WizardField(n - 2),
        };
        if let FocusTarget::WizardField(index) = self.focus {
            if let Some(wizard) = self.page_tool.wizard.as_mut() {
                wizard.selected = index.min(wizard.fields.len().saturating_sub(1));
            }
        }
        cx.notify();
    }

    pub fn wizard_select(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(wizard) = self.page_tool.wizard.as_mut() {
            if index < wizard.fields.len() {
                wizard.selected = index;
            }
        }
        self.focus = FocusTarget::WizardField(index);
        cx.notify();
    }

    pub fn wizard_add_field(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        let Some(wizard) = self.page_tool.wizard.as_mut() else {
            return;
        };
        let base = match kind {
            BlockKind::Heading => "小标题",
            BlockKind::Divider => "分隔线",
            BlockKind::Number => "数值",
            BlockKind::Date => "日期",
            BlockKind::Select => "选择",
            BlockKind::Link => "参考链接",
            BlockKind::Image => "示意图",
            BlockKind::Parts => "标准件",
            BlockKind::LongText => "正文",
            _ => "字段",
        };
        let mut n = 1;
        let label = loop {
            let candidate = if n == 1 {
                base.to_string()
            } else {
                format!("{base}{n}")
            };
            if !wizard
                .fields
                .iter()
                .any(|f| f.label.text.trim() == candidate)
            {
                break candidate;
            }
            n += 1;
        };
        wizard.fields.push(WizardField::new(&label, kind));
        wizard.selected = wizard.fields.len() - 1;
        let index = wizard.selected;
        self.focus = FocusTarget::WizardField(index);
        cx.notify();
    }

    pub fn wizard_remove_field(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(wizard) = self.page_tool.wizard.as_mut() {
            if index < wizard.fields.len() {
                wizard.fields.remove(index);
                wizard.selected = wizard.selected.min(wizard.fields.len().saturating_sub(1));
            }
        }
        let selected = self
            .page_tool
            .wizard
            .as_ref()
            .map(|w| w.selected)
            .unwrap_or(0);
        self.focus = FocusTarget::WizardField(selected);
        cx.notify();
    }

    pub fn wizard_move_field(&mut self, index: usize, delta: isize, cx: &mut Context<Self>) {
        if let Some(wizard) = self.page_tool.wizard.as_mut() {
            let len = wizard.fields.len();
            if len == 0 || index >= len {
                return;
            }
            let target = (index as isize + delta).clamp(0, (len - 1) as isize) as usize;
            if target != index {
                let field = wizard.fields.remove(index);
                wizard.fields.insert(target, field);
                wizard.selected = target;
            }
        }
        let selected = self
            .page_tool
            .wizard
            .as_ref()
            .map(|w| w.selected)
            .unwrap_or(0);
        self.focus = FocusTarget::WizardField(selected);
        cx.notify();
    }

    /// 改「选中那个字段」的某一项。`patch` 拿到可变引用，改完统一 notify。
    fn wizard_patch(&mut self, patch: impl FnOnce(&mut WizardField)) {
        if let Some(wizard) = self.page_tool.wizard.as_mut() {
            if let Some(field) = wizard.fields.get_mut(wizard.selected) {
                patch(field);
            }
        }
    }

    pub fn wizard_set_kind(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        // 换类型时顺手给一套该类型的默认排版（大标题 / 数字靠右…），
        // 但显示名保留用户写的那个 —— 那是他自己起的名字。
        let defaults = BlockDef::new("", kind.clone()).with_layout_defaults();
        self.wizard_patch(|field| {
            field.kind = kind.clone();
            field.width = defaults.width;
            field.align = defaults.align;
            field.size = defaults.size;
            field.bold = defaults.bold;
        });
        cx.notify();
    }

    pub fn wizard_set_align(&mut self, align: Align, cx: &mut Context<Self>) {
        self.wizard_patch(|field| field.align = align);
        cx.notify();
    }

    pub fn wizard_set_size(&mut self, size: FontScale, cx: &mut Context<Self>) {
        self.wizard_patch(|field| field.size = size);
        cx.notify();
    }

    pub fn wizard_toggle(&mut self, which: WizardToggle, cx: &mut Context<Self>) {
        self.wizard_patch(|field| match which {
            WizardToggle::Bold => field.bold = !field.bold,
            WizardToggle::Full => {
                field.width = if field.width == BlockWidth::Full {
                    BlockWidth::Half
                } else {
                    BlockWidth::Full
                }
            }
            WizardToggle::Required => field.required = !field.required,
        });
        cx.notify();
    }

    pub fn wizard_toggle_table(&mut self, cx: &mut Context<Self>) {
        if let Some(wizard) = self.page_tool.wizard.as_mut() {
            wizard.with_table = !wizard.with_table;
        }
        cx.notify();
    }

    /// 提交：把向导里的字段拼成模板（锁定），再建页面。
    pub fn wizard_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.page_tool.wizard.as_ref() else {
            return;
        };
        let page_name = wizard.name.text.trim().to_string();
        if page_name.is_empty() {
            self.set_status("先给工具页起个名字");
            self.focus = FocusTarget::WizardName;
            cx.notify();
            return;
        }
        let note = wizard.note.text.trim().to_string();
        let with_table = wizard.with_table;

        let mut used: Vec<String> = Vec::new();
        let mut blocks: Vec<BlockDef> = Vec::new();
        for field in &wizard.fields {
            let label = field.label.text.trim().to_string();
            let base = if label.is_empty() {
                field.kind.as_str().to_string()
            } else {
                label
            };
            let mut key = base.clone();
            let mut n = 2;
            while used.iter().any(|k| k == &key) {
                key = format!("{base}{n}");
                n += 1;
            }
            used.push(key.clone());
            blocks.push(BlockDef {
                key,
                label: base,
                kind: field.kind.clone(),
                required: field.required,
                width: field.width,
                align: field.align,
                size: field.size,
                bold: field.bold,
                ..BlockDef::default()
            });
        }
        if !blocks.iter().any(|b| b.is_input()) {
            self.set_status("至少加一个要录入的字段（小标题、分隔线只是排版）");
            cx.notify();
            return;
        }

        let table = if with_table {
            // 带表＝一张「列不固定」的空表：列多少、列叫什么由每个条目自己定。
            // 不预设「规格代号 / 基本尺寸 / 公差」三列 —— 那套键是给零件数据
            // 专用的，别的工具页（比如标准条文、检测记录）硬套上反而要逐个删。
            Some(TableDef {
                key: "尺寸".to_string(),
                key_column: String::new(),
                open_columns: true,
                columns: Vec::new(),
                default_col_width: 0.0,
                row_height: 0.0,
                ..TableDef::default()
            })
        } else {
            None
        };

        match page::create_tool_page(&page_name, &note, blocks, table) {
            Ok(page) => {
                self.page_tool.wizard = None;
                self.focus = FocusTarget::None;
                self.page_reload_list();
                let name = page.name.clone();
                self.page_ensure_loaded(&name);
                self.switch_tool(&format!("{PAGE_PREFIX}{name}"), cx);
                self.set_status(format!(
                    "建好「{name}」：{} 个字段，模板已随这一页锁定",
                    page::load_page(&name)
                        .ok()
                        .and_then(|p| carre_core::template::load_template(&p.template).ok())
                        .map(|t| t.blocks.len())
                        .unwrap_or(0)
                ));
                cx.notify();
            }
            Err(err) => {
                self.set_status(format!("建工具页失败：{err}"));
                cx.notify();
            }
        }
    }

    // ------------------------------------------------------------------
    // 新建工具页 · 向导界面
    // ------------------------------------------------------------------

    pub fn page_wizard_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(wizard) = self.page_tool.wizard.as_ref() else {
            return div();
        };
        let selected = wizard.selected;
        let with_table = wizard.with_table;
        let fields: Vec<WizardFieldView> = wizard.fields.iter().map(WizardFieldView::of).collect();

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.wizard_head_rows(cx))
            .child(self.wizard_field_list(&fields, selected, cx))
            .child(self.wizard_adders(cx))
            .child(self.wizard_settings(&fields, selected, cx))
            .child(self.wizard_footer(with_table, cx));

        self.overlay_frame("新建工具页".to_string(), 720.0, body)
    }

    /// 页名 / 说明两行。
    fn wizard_head_rows(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let name_focused = self.focus == FocusTarget::WizardName;
        let name_element = self
            .editor_for(FocusTarget::WizardName)
            .map(|editor| editor.element_focused("wiz-name", name_focused))
            .unwrap_or_else(|| div().id("wiz-name-empty"));
        let note_focused = self.focus == FocusTarget::WizardNote;
        let note_element = self
            .editor_for(FocusTarget::WizardNote)
            .map(|editor| editor.element_focused("wiz-note", note_focused))
            .unwrap_or_else(|| div().id("wiz-note-empty"));

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(wizard_label("页名"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .border_1()
                            .border_color(theme::c(if name_focused {
                                theme::ACCENT
                            } else {
                                theme::BORDER
                            }))
                            .rounded_sm()
                            .overflow_hidden()
                            .cursor_text()
                            .child(name_element)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                                    this.focus_editor(
                                        FocusTarget::WizardName,
                                        ev.position,
                                        window,
                                        cx,
                                    );
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(wizard_label("说明"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(26.))
                            .border_1()
                            .border_color(theme::c(if note_focused {
                                theme::ACCENT
                            } else {
                                theme::BORDER
                            }))
                            .rounded_sm()
                            .overflow_hidden()
                            .cursor_text()
                            .child(note_element)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                                    this.focus_editor(
                                        FocusTarget::WizardNote,
                                        ev.position,
                                        window,
                                        cx,
                                    );
                                }),
                            ),
                    ),
            )
    }

    /// 字段列表（可滚）：一行一个字段，尾端 ↑ ↓ ×。
    fn wizard_field_list(
        &mut self,
        fields: &[WizardFieldView],
        selected: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut rows = div().flex().flex_col().gap_1();
        for (index, view) in fields.iter().enumerate() {
            rows = rows.child(self.wizard_field_row(index, view, index == selected, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pt_1()
                    .child(widgets::section_title(format!("字段（{}）", fields.len())))
                    .child(widgets::hint("点一行改它；半栏的相邻两块会并排显示")),
            )
            .child(
                div()
                    .id("wiz-field-list")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_h(px(190.))
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    /// 字段列表里的一行。
    fn wizard_field_row(
        &mut self,
        index: usize,
        view: &WizardFieldView,
        active: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let shown = if view.label.trim().is_empty() {
            view.kind.as_str().to_string()
        } else {
            view.label.clone()
        };
        div()
            .id(SharedString::from(format!("wiz-row-{index}")))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py(px(5.))
            .rounded_md()
            .cursor_pointer()
            .bg(theme::c(if active {
                theme::ACCENT_SOFT
            } else {
                theme::PANEL
            }))
            .border_1()
            .border_color(theme::c(if active { theme::ACCENT } else { theme::BORDER }))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.wizard_select(index, cx)))
            .child(
                div()
                    .w(px(18.))
                    .flex_none()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .child(format!("{}", index + 1)),
            )
            .child(div().w(px(150.)).flex_none().child(shown))
            .child(
                div()
                    .w(px(64.))
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(view.kind.as_str().to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::ACCENT))
                    .child(view.tags()),
            )
            .child(
                mini(SharedString::from(format!("wiz-up-{index}")), "↑").on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.wizard_move_field(index, -1, cx)
                    },
                )),
            )
            .child(
                mini(SharedString::from(format!("wiz-down-{index}")), "↓").on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.wizard_move_field(index, 1, cx)
                    },
                )),
            )
            .child(
                mini(SharedString::from(format!("wiz-del-{index}")), "×").on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.wizard_remove_field(index, cx)
                    },
                )),
            )
    }

    /// 「＋ 字段类型」那一排：点了就加一个并选中它。
    fn wizard_adders(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let mut adders = div().flex().flex_wrap().gap_1();
        for kind in WIZARD_KINDS {
            let label = format!("+ {}", kind.as_str());
            let picked = kind.clone();
            adders = adders.child(
                widgets::tool_toggle(
                    SharedString::from(format!("wiz-add-{}", kind.as_str())),
                    label,
                    false,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.wizard_add_field(picked.clone(), cx)),
                ),
            );
        }
        adders
    }

    /// 「选中字段的排版」那个盒子。
    fn wizard_settings(
        &mut self,
        fields: &[WizardFieldView],
        selected: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let content = match fields.get(selected) {
            Some(view) => self.wizard_field_settings(selected, view, cx),
            None => div().child(widgets::hint("上面加一个字段，这里就能改它的排版")),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_sm()
            .bg(theme::c(theme::SHEET_BG))
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .child(widgets::section_title("选中字段的排版"))
            .child(content)
    }

    /// 单个字段的设置：字段名 / 类型 / 对齐 / 字号 / 三个开关。
    fn wizard_field_settings(
        &mut self,
        selected: usize,
        view: &WizardFieldView,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let field_focused = matches!(self.focus, FocusTarget::WizardField(_));
        let label_element = self
            .editor_for(FocusTarget::WizardField(selected))
            .map(|editor| editor.element_focused("wiz-field-label", field_focused))
            .unwrap_or_else(|| div().id("wiz-field-label-empty"));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(wizard_label("字段名"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(26.))
                            .border_1()
                            .border_color(theme::c(if field_focused {
                                theme::ACCENT
                            } else {
                                theme::BORDER
                            }))
                            .rounded_sm()
                            .overflow_hidden()
                            .cursor_text()
                            .child(label_element)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                                    this.focus_editor(
                                        FocusTarget::WizardField(selected),
                                        ev.position,
                                        window,
                                        cx,
                                    );
                                }),
                            ),
                    )
                    .child(widgets::hint("字段名就是录入时的标题，也是数据键的来由")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(wizard_label("类型"))
                    .child(self.wizard_kind_picker(&view.kind, cx)),
            )
            .child(self.wizard_layout_row(view, cx))
    }

    /// 字段类型选择：和「＋ 字段」同一批类型，点一下就换掉这个字段。
    fn wizard_kind_picker(&mut self, current: &BlockKind, cx: &mut Context<Self>) -> gpui::Div {
        let mut kinds = div().flex().flex_wrap().gap_1();
        for option in WIZARD_KINDS {
            let picked = option.clone();
            kinds = kinds.child(
                widgets::tool_toggle(
                    SharedString::from(format!("wiz-kind-{}", option.as_str())),
                    option.as_str().to_string(),
                    option == *current,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.wizard_set_kind(picked.clone(), cx)),
                ),
            );
        }
        kinds
    }

    /// 对齐 / 字号 / 加粗 / 整栏 / 必填，排成一行。
    fn wizard_layout_row(&mut self, view: &WizardFieldView, cx: &mut Context<Self>) -> gpui::Div {
        let mut aligns = div().flex().gap_1();
        for (option, text) in [
            (Align::Left, "左对齐"),
            (Align::Center, "居中"),
            (Align::Right, "靠右"),
        ] {
            aligns = aligns.child(
                widgets::tool_toggle(
                    SharedString::from(format!("wiz-align-{}", option.as_str())),
                    text,
                    view.align == option,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.wizard_set_align(option, cx))),
            );
        }
        let mut sizes = div().flex().gap_1();
        for (option, text) in [
            (FontScale::Small, "小"),
            (FontScale::Normal, "正常"),
            (FontScale::Large, "大"),
        ] {
            sizes = sizes.child(
                widgets::tool_toggle(
                    SharedString::from(format!("wiz-size-{}", option.as_str())),
                    text,
                    view.size == option,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.wizard_set_size(option, cx))),
            );
        }
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(wizard_hint_label("对齐"))
            .child(aligns)
            .child(wizard_hint_label("字号"))
            .child(sizes)
            .child(div().w(px(1.)).h(px(14.)).bg(theme::c(theme::BORDER)))
            .child(
                widgets::checkbox("wiz-bold", "加粗", view.bold).on_click(
                    cx.listener(|this, _, _, cx| this.wizard_toggle(WizardToggle::Bold, cx)),
                ),
            )
            .child(
                widgets::checkbox("wiz-full", "整栏", view.width == BlockWidth::Full).on_click(
                    cx.listener(|this, _, _, cx| this.wizard_toggle(WizardToggle::Full, cx)),
                ),
            )
            .child(
                widgets::checkbox("wiz-required", "必填", view.required).on_click(
                    cx.listener(|this, _, _, cx| this.wizard_toggle(WizardToggle::Required, cx)),
                ),
            )
    }

    /// 底部：带不带表 + 创建 / 取消 + 那句「建完就锁定」。
    fn wizard_footer(&mut self, with_table: bool, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                widgets::checkbox(
                    "wiz-table",
                    "再带一张表（列由条目自己定，不预设）",
                    with_table,
                )
                .on_click(cx.listener(|this, _, _, cx| this.wizard_toggle_table(cx))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        widgets::primary_button("wiz-ok", "创建工具页")
                            .on_click(cx.listener(|this, _, _, cx| this.wizard_confirm(cx))),
                    )
                    .child(
                        widgets::button("wiz-cancel", "取消")
                            .on_click(cx.listener(|this, _, _, cx| this.wizard_cancel(cx))),
                    )
                    .child(widgets::hint(
                        "建好后字段随这一页锁定，不能再改；要另一种字段就再建一页",
                    )),
            )
    }
}

/// 向导里能加的字段类型（顺序就是按钮顺序）。
const WIZARD_KINDS: [BlockKind; 10] = [
    BlockKind::Text,
    BlockKind::LongText,
    BlockKind::Number,
    BlockKind::Date,
    BlockKind::Select,
    BlockKind::Link,
    BlockKind::Image,
    BlockKind::Parts,
    BlockKind::Heading,
    BlockKind::Divider,
];

/// 向导弹层画一行时要的字段快照。
///
/// 为什么不在渲染里直接用 `WizardField`：下面要 `&mut self` 去取输入框，
/// 借着 `wizard.fields` 的不可变引用会打架，所以先抄一份出来。
struct WizardFieldView {
    label: String,
    kind: BlockKind,
    required: bool,
    width: BlockWidth,
    align: Align,
    size: FontScale,
    bold: bool,
}

impl WizardFieldView {
    fn of(field: &WizardField) -> Self {
        Self {
            label: field.label.text.clone(),
            kind: field.kind.clone(),
            required: field.required,
            width: field.width,
            align: field.align,
            size: field.size,
            bold: field.bold,
        }
    }

    /// 行尾那串灰底小标签：`必填 整栏 居中 大字 粗`。
    fn tags(&self) -> String {
        let mut tags = String::new();
        if self.required {
            tags.push_str(" 必填");
        }
        if self.width == BlockWidth::Full {
            tags.push_str(" 整栏");
        }
        if self.align != Align::Left {
            tags.push_str(if self.align == Align::Center {
                " 居中"
            } else {
                " 靠右"
            });
        }
        if self.size != FontScale::Normal {
            tags.push_str(if self.size == FontScale::Large {
                " 大字"
            } else {
                " 小字"
            });
        }
        if self.bold {
            tags.push_str(" 粗");
        }
        tags
    }
}

/// 表单左边那个固定宽的标签（「页名」「类型」这一列）。
fn wizard_label(text: &'static str) -> gpui::Div {
    div()
        .w(px(56.))
        .flex_none()
        .text_size(px(12.))
        .text_color(theme::c(theme::MUTED))
        .child(text)
}

/// 行内的小号灰字标签（「对齐」「字号」）。
fn wizard_hint_label(text: &'static str) -> gpui::Div {
    div()
        .text_size(px(11.))
        .text_color(theme::c(theme::MUTED))
        .child(text)
}

/// 向导行尾的小方块按钮（↑ ↓ ×）。
fn mini(id: impl Into<gpui::ElementId>, label: &str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(20.))
        .h(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .text_size(px(12.))
        .cursor_pointer()
        .text_color(theme::c(theme::MUTED))
        .hover(|s| {
            s.bg(theme::c(theme::ACCENT_SOFT))
                .text_color(theme::c(theme::ACCENT))
        })
        .child(label.to_string())
}

//! 挂图相关：技术条件⇄规格 对调、选文件挂图、粘贴、导入确认、编辑目录条目。

use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, Window};

use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::widgets;

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 技术条件 ⇄ 规格 对调
    // ------------------------------------------------------------------
    /// 手册里这两张图常常挨着排，导入时标反是常见错误。一键对调。
    pub fn swap_tech_spec(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.catalog_tool.active_code.clone() else {
            self.set_status("先在左边选一个编号");
            cx.notify();
            return;
        };
        // 对调会同时改两个槽位的声明：两边各记一条，回滚能一对一退回去
        let hist_tech = carre_core::history::begin(&code, SLOT_TECH);
        let hist_spec = carre_core::history::begin(&code, SLOT_SPEC);
        match carre_core::specs::swap_slots(&code, SLOT_TECH, SLOT_SPEC) {
            Ok(true) => {
                carre_core::history::end(&code, SLOT_TECH, "对调", "技术条件 ⇄ 规格", hist_tech);
                carre_core::history::end(&code, SLOT_SPEC, "对调", "技术条件 ⇄ 规格", hist_spec);
                self.reload_specs();
                self.rebuild_row_items();
                self.catalog_tool.coverage_cache = None;
                self.catalog_select(&code, cx);
                self.set_status(format!("{code}：技术条件 ⇄ 规格 已对调"));
            }
            Ok(false) => {
                carre_core::history::end(&code, SLOT_TECH, "对调", "", hist_tech);
                carre_core::history::end(&code, SLOT_SPEC, "对调", "", hist_spec);
                self.set_status(format!("{code} 的这两个槽位都还没挂图"))
            }
            Err(err) => {
                carre_core::history::end(&code, SLOT_TECH, "对调", "", hist_tech);
                carre_core::history::end(&code, SLOT_SPEC, "对调", "", hist_spec);
                self.set_status(format!("对调失败：{err}"))
            }
        }
        cx.notify();
    }

    /// 给当前编号的某一栏挂一张本地图片（先选文件，再弹「导入确认」）。
    ///
    /// 真正的活儿在 `carre_core::specs::attach_image`（拷文件 + 写「图」段 + 原子存盘），
    /// 这里只负责选文件、确认参数、重读规格、把结果说清楚。
    pub fn import_slot_image(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((code, slot)) = self.target_slot(index, cx) else {
            return;
        };

        let picked = rfd::FileDialog::new()
            .set_title(format!("给 {code} 的「{slot}」选一张图"))
            .add_filter(
                "图片",
                &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"],
            )
            .pick_file();
        window.activate_window();
        let Some(path) = picked else {
            return;
        };
        self.open_import_dialog(code, slot, path, false, cx);
    }

    /// 把剪贴板里的图挂到当前栏（对应原版的「粘贴」）。
    ///
    /// 剪贴板里的东西有两种常见形态，原版是「位图 → 文件路径」依次尝试，这里一致：
    ///
    /// 1. **位图**（截图工具、右键复制图片）→ 落成临时 PNG，用完删掉；
    /// 2. **一串路径**（资源管理器里复制的图片文件、「复制文件地址」）→ 直接拿它当源文件，
    ///    这种文件是用户自己的，**不删**。
    pub fn paste_slot_image(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((code, slot)) = self.target_slot(index, cx) else {
            return;
        };
        let temp = std::env::temp_dir().join(format!(
            "carre-paste-{}-{}.png",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        if crate::platform::clipboard_image_to_png(&temp) {
            self.open_import_dialog(code, slot, temp, true, cx);
            return;
        }
        if let Some(path) = clipboard_file_path(cx) {
            self.open_import_dialog(code, slot, path, false, cx);
            return;
        }
        self.set_status("剪贴板里没有图片（先截图，或在资源管理器里复制图片文件再粘贴）");
        cx.notify();
    }

    /// 当前要挂图的「编号 + 槽位」；没有选中编号时给提示。
    /// 当前编号 + 这一栏对应的槽位（`remove_slot_image` 这类也在用）。
    pub(crate) fn target_slot(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Option<(String, String)> {
        let code = self.catalog_tool.active_code.clone();
        let Some(code) = code else {
            self.set_status("先在左边选一个编号，再给它挂图");
            cx.notify();
            return None;
        };
        let slot = if index == 0 {
            SLOT_PART.to_string()
        } else {
            self.catalog_tool.right_slot.clone()
        };
        Some((code, slot))
    }

    /// 打开「导入确认」窗：文件名 / 页次 / 说明，默认值取自现有声明。
    pub(crate) fn open_import_dialog(
        &mut self,
        code: String,
        slot: String,
        source: std::path::PathBuf,
        temp: bool,
        cx: &mut Context<Self>,
    ) {
        let name = carre_core::specs::default_image_name(&code, &slot, &source);
        let decl = self
            .specs
            .get(&code)
            .and_then(|part| carre_core::specs::part_image_decl(part, &slot));
        let page = decl
            .map(|d| carre_core::specs::text_of(d.get("页次")))
            .unwrap_or_default();
        let note = decl
            .map(|d| carre_core::specs::text_of(d.get("说明")))
            .unwrap_or_default();

        self.catalog_tool.pending = Some(PendingImage {
            code,
            slot,
            source,
            temp,
            name: Editor::new(false, &name),
            page: Editor::new(false, &page).with_placeholder("可选，例如 12"),
            note: Editor::new(false, &note).with_placeholder("可选，例如 表 3"),
        });
        self.focus = FocusTarget::ImportName;
        self.set_status("确认文件名 / 页次 / 说明后点「导入」");
        cx.notify();
    }

    /// 确认导入：把三个输入框的值交给 `attach_image`。
    pub fn confirm_import(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.catalog_tool.pending.take() else {
            return;
        };
        let name = pending.name.text.trim().to_string();
        let page_text = pending.page.text.trim().to_string();
        let page = page_text.parse::<i64>().ok();
        let note = pending.note.text.trim().to_string();
        // 改动前的现场（含旧图备份）：挂完图落一条历史，出问题能回滚
        let hist = carre_core::history::begin(&pending.code, &pending.slot);
        let result = carre_core::specs::attach_image(
            &pending.code,
            &pending.slot,
            &pending.source,
            if name.is_empty() {
                None
            } else {
                Some(name.as_str())
            },
            page,
            if note.is_empty() {
                None
            } else {
                Some(note.as_str())
            },
            None,
        );
        if pending.temp {
            let _ = std::fs::remove_file(&pending.source);
        }
        match result {
            Ok(done) => {
                carre_core::history::end(&pending.code, &pending.slot, "挂图", &done.name, hist);
                // 整组共用这一份：同一页的兄弟编号随即读到同一张图
                self.catalog.set_group_share(&pending.code, &pending.slot);
                let shared = self.catalog.save_groups().is_err();
                self.reload_specs();
                self.catalog_select(&pending.code, cx);
                let extra = if done.created_part {
                    "（顺带新建了它的规格分片）"
                } else {
                    ""
                };
                self.set_status(format!(
                    "已挂图：{} · {} → {}{extra}{}",
                    pending.code,
                    pending.slot,
                    done.name,
                    if shared {
                        "；同页组员已共用这一张（分组文件没写成）"
                    } else {
                        "；同页组员共用这一张"
                    }
                ));
            }
            Err(err) => {
                // 没挂上：这次备份作废（end 会发现声明没变，把备份删掉）
                carre_core::history::end(&pending.code, &pending.slot, "挂图", "", hist);
                self.set_status(format!("挂图失败：{err}"))
            }
        }
        self.focus = FocusTarget::None;
        cx.notify();
    }

    pub fn cancel_import(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.catalog_tool.pending.take() {
            if pending.temp {
                let _ = std::fs::remove_file(&pending.source);
            }
        }
        self.focus = FocusTarget::None;
        self.set_status("已取消挂图");
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 编辑目录条目（写回 standard_parts.json）
    // ------------------------------------------------------------------

    /// 打开「编辑目录条目」弹窗：把当前条目的字段填进去。
    pub fn open_edit_entry(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.catalog_tool.active_code.clone() else {
            self.set_status("先选一个编号，再改它的数据");
            cx.notify();
            return;
        };
        let Some(entry) = self.catalog.get(&code) else {
            self.set_status(format!("对照表里没有「{code}」"));
            cx.notify();
            return;
        };
        let page = if entry.page > 0 {
            entry.page.to_string()
        } else {
            String::new()
        };
        self.catalog_tool.edit = Some(EditEntry {
            code: code.clone(),
            name: Editor::new(false, &entry.name),
            standard: Editor::new(false, &entry.standard),
            page: Editor::new(false, &page),
            remark: Editor::new(false, &entry.remark),
        });
        self.focus = FocusTarget::EditName;
        self.set_status(format!("改 {code} 的目录数据（Enter 保存，Esc 取消）"));
        cx.notify();
    }

    pub fn cancel_edit_entry(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.edit = None;
        self.focus = FocusTarget::None;
        self.set_status("已取消编辑");
        cx.notify();
    }

    pub fn confirm_edit_entry(&mut self, cx: &mut Context<Self>) {
        // 先取值：下面要 &mut self 写文件，先借后还
        let (code, name, standard, remark, page_text) = match &self.catalog_tool.edit {
            Some(edit) => (
                edit.code.clone(),
                edit.name.text.trim().to_string(),
                edit.standard.text.trim().to_string(),
                edit.remark.text.trim().to_string(),
                edit.page.text.trim().to_string(),
            ),
            None => return,
        };
        let page = if page_text.is_empty() {
            0
        } else {
            match page_text.parse::<i64>() {
                Ok(value) if value >= 0 => value,
                _ => {
                    self.set_status(format!("页次要填数字（现在是「{page_text}」）"));
                    cx.notify();
                    return;
                }
            }
        };
        match self
            .catalog
            .update_entry(&code, &name, &standard, &remark, page)
        {
            Ok(()) => {
                self.catalog_tool.edit = None;
                self.focus = FocusTarget::None;
                // 编号表变了：列表、看板缓存、右侧信息都要重来；
                // 全库搜索的索引里存的是旧名称，也一并作废
                self.finder.dirty = true;
                self.catalog_tool.loaded = false;
                self.catalog_tool.coverage_cache = None;
                let _ = self.catalog_tool.ensure_loaded(&self.catalog, &self.specs);
                self.rebuild_row_items();
                let active = self.catalog_tool.active_code.clone();
                if let Some(code) = active {
                    self.catalog_select(&code, cx);
                }
                self.set_status(format!("已保存 {code}（carre/data/standard_parts.json）"));
            }
            Err(err) => self.set_status(format!("保存失败：{err}")),
        }
        cx.notify();
    }

    pub fn edit_entry_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(code) = self.catalog_tool.edit.as_ref().map(|e| e.code.clone()) else {
            return div();
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!(
                "编号 {code} 是对照表的主键，不能在这里改。改完保存即写回文件。"
            )))
            .child(self.field_row("产品名称", "edit-name", FocusTarget::EditName, cx))
            .child(self.field_row("采用标准", "edit-standard", FocusTarget::EditStandard, cx))
            .child(self.field_row("页次", "edit-page", FocusTarget::EditPage, cx))
            .child(self.field_row("备注", "edit-remark", FocusTarget::EditRemark, cx))
            .child(widgets::hint(
                "页次决定「同页自动分组」：同页的编号共用一套图与表；留空表示没有页次。",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::primary_button("edit-ok", "保存")
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_edit_entry(cx))),
                    )
                    .child(
                        widgets::button("edit-cancel", "取消")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_edit_entry(cx))),
                    ),
            );
        self.overlay_frame("编辑目录条目".to_string(), 480.0, body)
    }

    /// 弹窗里的一行「标签 + 输入框」。
    pub(crate) fn field_row(
        &mut self,
        label: &'static str,
        id: &'static str,
        target: FocusTarget,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let focused = self.focus == target;
        let element = match self.editor_for(target) {
            Some(editor) => editor.element_focused(id, focused),
            None => return div(),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(60.))
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .h(px(28.))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .overflow_hidden()
                    .cursor_text()
                    .child(element)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            this.focus_editor(target, ev.position, window, cx);
                        }),
                    ),
            )
    }

    pub fn import_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 先把要展示的信息取成自己的字符串，后面的行构造需要 &mut self
        let Some((title, file)) = self.catalog_tool.pending.as_ref().map(|pending| {
            let title = format!("导入图片 · {} · {}", pending.code, pending.slot);
            let file = pending
                .source
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            (title, file)
        }) else {
            return div();
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(widgets::hint(format!("源文件：{file}")))
            .child(self.import_row("保存为", FocusTarget::ImportName, cx))
            .child(self.import_row("页次", FocusTarget::ImportPage, cx))
            .child(self.import_row("说明", FocusTarget::ImportNote, cx))
            .child(widgets::hint(format!(
                "存放位置：carre/data/specs/images/{}/",
                self.catalog_tool
                    .pending
                    .as_ref()
                    .map(|p| p.code.clone())
                    .unwrap_or_default()
            )))
            .child(widgets::hint(
                "「保存为」留空则用默认名；页次与说明会写进规格 JSON 的「图」段。",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        widgets::primary_button("import-ok", "导入")
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_import(cx))),
                    )
                    .child(
                        widgets::button("import-cancel", "取消")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_import(cx))),
                    ),
            );
        self.overlay_frame(title, 460.0, body)
    }

    pub(crate) fn import_row(
        &mut self,
        label: &'static str,
        target: FocusTarget,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let id = match target {
            FocusTarget::ImportPage => "import-page",
            FocusTarget::ImportNote => "import-note",
            _ => "import-name",
        };
        let element = match self.editor_for(target) {
            Some(editor) => editor.element(id),
            None => return div(),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(56.))
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .h(px(28.))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .overflow_hidden()
                    .cursor_text()
                    .child(element)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            this.focus_editor(target, ev.position, window, cx);
                        }),
                    ),
            )
    }
}

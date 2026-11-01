//! `CarreApp` 里「keys」这一块（从 state.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        let shift = ks.modifiers.shift;
        let key = ks.key.as_str();
        let ch = ks.key_char.as_deref();

        // 按键分发分五层，顺序就是优先级：弹层 → 页面弹窗 → 目录弹窗 →
        // Ctrl 组合键 → 输入框编辑 / 无焦点快捷键。每层返回「吃掉了没有」，
        // 一层一层往下走，和原来那一长串 if 的语义完全一样。
        if self.key_shell(key, ctrl, shift, cx) {
            return;
        }
        if self.key_page_layers(key, ctrl, shift, cx) {
            return;
        }
        if self.key_catalog_layers(key, ctrl, cx) {
            return;
        }
        if ctrl {
            self.key_ctrl(key, shift, window, cx);
            return;
        }
        if self.focus != FocusTarget::None {
            self.key_editor(key, ch, shift, cx);
            return;
        }
        self.key_idle(key, window, cx);
    }

    /// 第一层：外壳级快捷键 + 各弹层最上面那一层（菜单 / 全库搜索 / 设置 / 帮助）。
    pub(crate) fn key_shell(
        &mut self,
        key: &str,
        ctrl: bool,
        shift: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        // Ctrl+T：窗口置顶（外壳级）
        if ctrl && key == "t" {
            self.toggle_topmost(cx);
            return true;
        }
        // 侧栏工具页右键菜单：Esc 关掉
        if self.page_menu.is_some() && key == "escape" {
            self.page_menu_close(cx);
            return true;
        }
        // 条目右键菜单：Esc 关掉
        if self.entry_menu.is_some() && key == "escape" {
            self.entry_menu_close(cx);
            return true;
        }
        // Ctrl+Shift+F：全库搜索。必须排在 Ctrl+F（跳到目录搜索框）前面，
        // 否则 shift+f 会先被那条吃掉。
        if ctrl && shift && key == "f" {
            if self.finder.open {
                self.finder_close(cx);
            } else {
                self.finder_open(cx);
            }
            return true;
        }
        // 搜索面板开着时，方向键挑结果、Esc 直接关（焦点在输入框里，
        // 得在下面的编辑键分发之前拦下来）
        if self.finder.open && !ctrl {
            match key {
                "escape" => {
                    self.finder_close(cx);
                    return true;
                }
                "up" => {
                    self.finder_move(-1, cx);
                    return true;
                }
                "down" => {
                    self.finder_move(1, cx);
                    return true;
                }
                _ => {}
            }
        }
        // Ctrl+,：统一设置面板（两栏比例 / 输入栏 / 置顶）
        if ctrl && (key == "comma" || key == ",") {
            if self.show_settings {
                self.show_settings = false;
                cx.notify();
            } else {
                self.open_settings(cx);
            }
            return true;
        }
        // 「清理未使用的图片」盖在设置上面：Esc 先关这一层
        if self.show_orphan_cleaner && key == "escape" {
            self.show_orphan_cleaner = false;
            cx.notify();
            return true;
        }
        if self.show_settings && key == "escape" {
            self.show_settings = false;
            cx.notify();
            return true;
        }
        // F1：快捷键帮助
        if key == "f1" {
            self.help_open = !self.help_open;
            cx.notify();
            return true;
        }
        if self.help_open && key == "escape" {
            self.help_open = false;
            cx.notify();
            return true;
        }
        false
    }

    /// 第二层：新建向导 + 数据页 / 数据模板页的弹层 Esc。
    pub(crate) fn key_page_layers(
        &mut self,
        key: &str,
        ctrl: bool,
        shift: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        // 「新建工具页」向导：Esc 关掉（不建了），Tab / Enter 在字段间走
        if self.page_tool.wizard.is_some() && !ctrl {
            match key {
                "escape" => {
                    self.wizard_cancel(cx);
                    return true;
                }
                "tab" | "enter" => {
                    self.wizard_next_field(shift, cx);
                    return true;
                }
                _ => {}
            }
        }
        // 数据页的弹窗：Esc 关（逐层，先关最上面那层）
        if key == "escape" && !ctrl && self.active.starts_with(PAGE_PREFIX) {
            if self.page_tool.rename.is_some() {
                self.page_rename_cancel(cx);
                return true;
            }
            if self.page_tool.date_pick.is_some() {
                self.page_date_cancel(cx);
                return true;
            }
            if self.page_tool.export_menu {
                self.page_tool.export_menu = false;
                cx.notify();
                return true;
            }
            if self.page_tool.confirm_delete_page {
                self.page_tool.confirm_delete_page = false;
                self.focus = FocusTarget::None;
                cx.notify();
                return true;
            }
            if self.page_tool.confirm_delete {
                self.page_tool.confirm_delete = false;
                self.focus = FocusTarget::None;
                cx.notify();
                return true;
            }
            if self.page_tool.template_picker {
                self.page_tool.template_picker = false;
                self.focus = FocusTarget::None;
                cx.notify();
                return true;
            }
        }
        // 数据模板页的弹窗：Esc 逐层关（先关最上面那层）
        if key == "escape" && !ctrl && self.active == TOOL_TEMPLATE {
            if self.template_tool.block.is_some() {
                self.template_cancel_block(cx);
                return true;
            }
            if self.template_tool.column.is_some() {
                self.template_cancel_column(cx);
                return true;
            }
            if self.template_tool.confirm_delete {
                self.template_tool.confirm_delete = false;
                self.focus = FocusTarget::None;
                cx.notify();
                return true;
            }
            if self.template_tool.starter_open {
                self.template_tool.starter_open = false;
                cx.notify();
                return true;
            }
        }
        false
    }

    /// 第三层：标准件目录页的各种弹层（确认框 / 大图 / 历史 / 回收站 / 体检 / 裁剪）。
    pub(crate) fn key_catalog_layers(
        &mut self,
        key: &str,
        ctrl: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        // 「移除」确认窗：Esc 取消 / Enter 确认
        if self.catalog_tool.confirm_remove.is_some() && !ctrl {
            match key {
                "escape" => {
                    self.cancel_remove(cx);
                    return true;
                }
                "enter" => {
                    self.confirm_remove(cx);
                    return true;
                }
                _ => {}
            }
        }
        // 「组内去重」确认窗：Esc 取消（去重不可逆到「原位」，默认不自动确认）
        if self.catalog_tool.dedupe.is_some() && !ctrl && key == "escape" {
            self.cancel_dedupe(cx);
            return true;
        }
        // 「看大图」：Esc 只关这一层（它盖在历史 / 回收站上面，先关它）
        if self.catalog_tool.preview.is_some() && key == "escape" && !ctrl {
            self.close_image_preview(cx);
            return true;
        }
        // 「看大图」里 ← → 换同一条的下一张（一个图片块常常挂好几张）
        if self.catalog_tool.preview.is_some() && !ctrl && (key == "left" || key == "right") {
            self.preview_step(if key == "left" { -1 } else { 1 }, cx);
            return true;
        }
        // 「历史编辑记录」：Esc 关闭（回滚要点按钮，Esc 绝不回滚）
        if self.catalog_tool.history.is_some() && key == "escape" && !ctrl {
            self.close_image_history(cx);
            return true;
        }
        // 「回收站」「数据体检」：Esc 只关闭，不动任何数据
        if self.catalog_tool.trash.is_some() && key == "escape" && !ctrl {
            self.close_trash(cx);
            return true;
        }
        if self.catalog_tool.audit.is_some() && key == "escape" && !ctrl {
            self.close_audit(cx);
            return true;
        }
        // 裁剪模式：Esc 退出（框先留着，下次进来还能接着裁）
        if self.catalog_tool.crop.is_some() && key == "escape" && self.focus == FocusTarget::None {
            self.toggle_crop_mode(cx);
            return true;
        }
        // 「编辑目录条目」弹窗：Esc 取消 / Enter 保存 / Tab 换行
        if self.catalog_tool.edit.is_some() && !ctrl {
            match key {
                "escape" => {
                    self.cancel_edit_entry(cx);
                    return true;
                }
                "enter" => {
                    self.confirm_edit_entry(cx);
                    return true;
                }
                "tab" => {
                    self.focus = match self.focus {
                        FocusTarget::EditName => FocusTarget::EditStandard,
                        FocusTarget::EditStandard => FocusTarget::EditPage,
                        FocusTarget::EditPage => FocusTarget::EditRemark,
                        _ => FocusTarget::EditName,
                    };
                    cx.notify();
                    return true;
                }
                _ => {}
            }
        }
        // 「导入图片」确认窗：Esc 取消 / Enter 导入 / Tab 换行（与原版弹窗一致）
        if self.catalog_tool.pending.is_some() && !ctrl {
            match key {
                "escape" => {
                    self.cancel_import(cx);
                    return true;
                }
                "enter" => {
                    self.confirm_import(cx);
                    return true;
                }
                "tab" => {
                    self.focus = match self.focus {
                        FocusTarget::ImportName => FocusTarget::ImportPage,
                        FocusTarget::ImportPage => FocusTarget::ImportNote,
                        _ => FocusTarget::ImportName,
                    };
                    cx.notify();
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// 第四层：Ctrl 组合键（全局）。
    pub(crate) fn key_ctrl(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match key {
            "enter" => {
                match self.active.as_str() {
                    TOOL_QUICKLOOK => self.quick_lookup(cx),
                    TOOL_PARSER => self.parse_all(window, cx),
                    _ => {}
                }
                cx.notify();
            }
            "s" => {
                if self.active == TOOL_PARSER {
                    if shift {
                        self.export_csv(window, cx);
                    } else {
                        self.export_txt(window, cx);
                    }
                } else if self.active == TOOL_TEMPLATE {
                    self.template_save(cx);
                } else if self.active.starts_with(PAGE_PREFIX) {
                    self.page_save_entry(cx);
                }
            }
            "a" => {
                if self.focus != FocusTarget::None {
                    if let Some(editor) = self.editor_for(self.focus) {
                        editor.select_all();
                    }
                } else if self.active == TOOL_PARSER {
                    self.mark_all(window, cx);
                }
                cx.notify();
            }
            "z" => {
                if self.focus != FocusTarget::None {
                    if let Some(editor) = self.editor_for(self.focus) {
                        editor.undo();
                    }
                } else if self.active == TOOL_PARSER {
                    self.undo_marks(window, cx);
                } else if self.active == TOOL_CATALOG {
                    // 没在输入框里：Ctrl+Z 撤掉最近一次图片操作（挂图 / 裁剪 / 移除）
                    self.undo_last_image_edit(cx);
                }
                cx.notify();
            }
            "c" | "x" | "v" => self.key_ctrl_clipboard(key, cx),
            "i" => {
                if self.active == TOOL_PARSER {
                    self.input_pane_visible = !self.input_pane_visible;
                    self.persist_ui();
                    self.set_status(if self.input_pane_visible {
                        "输入栏已展开（Ctrl+I 切换）"
                    } else {
                        "输入栏已收起（Ctrl+I 切换）"
                    });
                }
                cx.notify();
            }
            "f" => {
                self.switch_tool(TOOL_CATALOG, cx);
                self.focus = FocusTarget::CatalogSearch;
                self.catalog_tool.search.select_all();
                cx.notify();
            }
            _ => {}
        }
    }

    /// Ctrl+C / X / V：有输入焦点时走编辑器的复制 / 剪切 / 粘贴；
    /// 目录工具无焦点时，Ctrl+V 表示「把剪贴板里的图贴到当前栏」。
    pub(crate) fn key_ctrl_clipboard(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "c" => {
                if let Some(editor) = self.editor_for(self.focus) {
                    if let Some(text) = editor.selected_text() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    }
                }
            }
            "x" => {
                if let Some(editor) = self.editor_for(self.focus) {
                    if let Some(text) = editor.selected_text() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                        editor.backspace();
                        cx.notify();
                    }
                }
            }
            _ => {
                // 目录工具里没有输入焦点时，Ctrl+V 的语义是「把剪贴板里的图贴到当前栏」
                if self.active == TOOL_CATALOG && self.focus == FocusTarget::None {
                    let index = self.catalog_tool.active_pane;
                    self.paste_slot_image(index, cx);
                    return;
                }
                if let Some(item) = cx.read_from_clipboard() {
                    if let Some(text) = item.text() {
                        if let Some(editor) = self.editor_for(self.focus) {
                            editor.insert_text(&text);
                        }
                        cx.notify();
                    }
                }
            }
        }
    }

    /// 第五层（有焦点）：输入框自己的编辑键、回车提交、Esc 退出输入。
    pub(crate) fn key_editor(
        &mut self,
        key: &str,
        ch: Option<&str>,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        // 搜索框里的 ↑↓ 在结果里挪一格：输完 `Q12` 直接按 ↓ 挑，
        // 手不用从键盘挪回鼠标（单行输入框里上下键本来也没有别的用处）。
        if matches!(self.focus, FocusTarget::CatalogSearch)
            && self.active == TOOL_CATALOG
            && (key == "up" || key == "down")
        {
            self.catalog_move_selection(if key == "up" { -1 } else { 1 }, cx);
            cx.notify();
            return;
        }
        // 单行输入框里 Enter 提交
        if key == "enter" && !self.is_multiline_editor() {
            self.key_editor_submit(cx);
            cx.notify();
            return;
        }
        if key == "escape" {
            self.key_editor_escape(cx);
            cx.notify();
            return;
        }
        let handled = if let Some(editor) = self.editor_for(self.focus) {
            editor.handle_key(key, ch, false, shift)
        } else {
            false
        };
        if handled {
            self.on_editor_changed(cx);
            cx.notify();
        }
        // 输入框内未消费的按键就此结束（工具快捷键只在无焦点时生效）
    }

    /// 单行输入框里按回车：按焦点决定提交到哪。
    pub(crate) fn key_editor_submit(&mut self, cx: &mut Context<Self>) {
        match self.focus {
            FocusTarget::QuickInput => self.quick_lookup(cx),
            FocusTarget::GlobalSearch => {
                // 回车跳到当前高亮那条（一条都没有就什么都不做）
                let at = self.finder.active;
                self.finder_goto(at, cx);
            }
            FocusTarget::EntryParts(index) => {
                // 回车就把第一条候选加进去：搜「Q3」回车 → 直接收一个
                match self.page_tool.parts_hits.first().cloned() {
                    Some(code) => self.page_parts_add(index, &code, cx),
                    None => self.set_status("没有匹配的标准件，换个词试试"),
                }
            }
            FocusTarget::EntrySelectNew(index) => self.page_select_new_confirm(index, cx),
            FocusTarget::PageRename => self.page_rename_confirm(cx),
            FocusTarget::ParserSearch => self.apply_filter(cx),
            FocusTarget::CatalogSearch => {
                self.catalog_apply_search(cx);
                // 搜索结果只剩几条时，回车直接选中首条并交出焦点 ——
                // 否则还得再点一下列表，键盘操作就断在这儿了。
                if let Some(code) = self.catalog_tool.rows.first().cloned() {
                    self.catalog_select(&code, cx);
                    self.focus = FocusTarget::None;
                    self.set_status(format!("已选中（搜索首条）：{code}"));
                }
            }
            _ => {}
        }
    }

    /// 输入框里按 Esc：清空 / 退出这一处输入。
    pub(crate) fn key_editor_escape(&mut self, cx: &mut Context<Self>) {
        match self.focus {
            FocusTarget::CatalogSearch => {
                self.catalog_tool.search.clear();
                self.catalog_apply_search(cx);
            }
            FocusTarget::QuickInput => self.quick_clear(cx),
            FocusTarget::EntryParts(_) => {
                self.page_tool.parts_search.clear();
                self.page_tool.parts_hits.clear();
                self.page_tool.parts_index = None;
                self.focus = FocusTarget::None;
            }
            FocusTarget::EntrySelectNew(_) => self.page_select_new_cancel(cx),
            FocusTarget::ParserSearch => {
                self.parser.search.clear();
                self.apply_filter(cx);
            }
            _ => self.focus = FocusTarget::None,
        }
    }

    /// 第五层（无焦点）：卡片导航 / 单字母快捷键。
    pub(crate) fn key_idle(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.active.as_str() {
            TOOL_PARSER => match key {
                "up" => self.parser_move_focus(-1, cx),
                "down" => self.parser_move_focus(1, cx),
                "space" => {
                    self.parser_toggle_focused(window, cx);
                }
                "escape" => {
                    self.parser.cards_focus = None;
                    cx.notify();
                }
                _ => {}
            },
            TOOL_CATALOG => {
                // 认出来的快捷键要重绘一次（先取结果，别把 if 嵌成 arm 的整个身体）
                let handled = self.catalog_key(key, cx);
                if handled {
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn is_multiline_editor(&self) -> bool {
        match self.focus {
            FocusTarget::ParserInput => true,
            // 长文本 / 图片 / 链接块要能回车换行；其余是单行
            FocusTarget::EntryBlock(index) => self.page_tool.is_multiline(index),
            _ => false,
        }
    }

    // ------------------------------------------------------------------
    // 键盘路由
    // ------------------------------------------------------------------
    /// 焦点目标 → 对应编辑器（`None` 表示焦点不在输入框上）。
    ///
    /// 这是张平铺的「目标 → 字段」对照表：分支之间互不相干，拆开反而更难对照
    /// 下面只读版 `peek_editor` 的同一张表，所以这里放过长度检查。
    ///
    /// **故意不写 `_ => None` 兜底**：`FocusTarget` 加了新变体时，两张表都必须
    /// 补齐才能编译过。一旦为了消警告加个兜底分支，漏掉的输入框就会变成
    /// 「中文打不进去、英文键盘照常」，极难归因。
    #[allow(clippy::too_many_lines)]
    pub(crate) fn editor_for(&mut self, target: FocusTarget) -> Option<&mut crate::editor::Editor> {
        match target {
            FocusTarget::ParserInput => Some(&mut self.parser.input),
            FocusTarget::ParserSearch => Some(&mut self.parser.search),
            FocusTarget::QuickInput => Some(&mut self.quick.input),
            FocusTarget::QuickResult => Some(&mut self.quick.result),
            FocusTarget::CatalogSearch => Some(&mut self.catalog_tool.search),
            FocusTarget::GlobalSearch => Some(&mut self.finder.query),
            FocusTarget::ImportName => self
                .catalog_tool
                .pending
                .as_mut()
                .map(|pending| &mut pending.name),
            FocusTarget::ImportPage => self
                .catalog_tool
                .pending
                .as_mut()
                .map(|pending| &mut pending.page),
            FocusTarget::ImportNote => self
                .catalog_tool
                .pending
                .as_mut()
                .map(|pending| &mut pending.note),
            FocusTarget::EditName => self.catalog_tool.edit.as_mut().map(|edit| &mut edit.name),
            FocusTarget::EditStandard => self
                .catalog_tool
                .edit
                .as_mut()
                .map(|edit| &mut edit.standard),
            FocusTarget::EditPage => self.catalog_tool.edit.as_mut().map(|edit| &mut edit.page),
            FocusTarget::EditRemark => self.catalog_tool.edit.as_mut().map(|edit| &mut edit.remark),
            FocusTarget::PickSize(at)
            | FocusTarget::PickMaterial(at)
            | FocusTarget::PickSurface(at) => {
                let pick = self.catalog_tool.picks.get_mut(at)?;
                Some(match target {
                    FocusTarget::PickSize(_) => &mut pick.size,
                    FocusTarget::PickMaterial(_) => &mut pick.material,
                    _ => &mut pick.surface,
                })
            }
            FocusTarget::TemplateName => Some(&mut self.template_tool.name),
            FocusTarget::TemplateNote => Some(&mut self.template_tool.note),
            FocusTarget::TemplateKeyColumn => Some(&mut self.template_tool.key_column),
            FocusTarget::TemplateColWidth => Some(&mut self.template_tool.default_col_width),
            FocusTarget::TemplateRowHeight => Some(&mut self.template_tool.row_height),
            FocusTarget::BlockLabel => self
                .template_tool
                .block
                .as_mut()
                .map(|dialog| &mut dialog.label),
            FocusTarget::BlockKey => self
                .template_tool
                .block
                .as_mut()
                .map(|dialog| &mut dialog.key),
            FocusTarget::BlockUnit => self
                .template_tool
                .block
                .as_mut()
                .map(|dialog| &mut dialog.unit),
            FocusTarget::BlockHint => self
                .template_tool
                .block
                .as_mut()
                .map(|dialog| &mut dialog.hint),
            FocusTarget::ColumnKey => self
                .template_tool
                .column
                .as_mut()
                .map(|dialog| &mut dialog.key),
            FocusTarget::ColumnHeader => self
                .template_tool
                .column
                .as_mut()
                .map(|dialog| &mut dialog.header),
            FocusTarget::ColumnUnit => self
                .template_tool
                .column
                .as_mut()
                .map(|dialog| &mut dialog.unit),
            FocusTarget::ColumnWidth => self
                .template_tool
                .column
                .as_mut()
                .map(|dialog| &mut dialog.width),
            FocusTarget::PageSearch => Some(&mut self.page_tool.search),
            FocusTarget::EntryTitle => self.page_tool.draft.as_mut().map(|draft| &mut draft.title),
            FocusTarget::EntryParts(_) => Some(&mut self.page_tool.parts_search),
            FocusTarget::EntrySelectNew(_) => {
                self.page_tool.select_new.as_mut().map(|(_, editor)| editor)
            }
            FocusTarget::TableCell(row, col) => self
                .page_tool
                .draft
                .as_mut()
                .and_then(|draft| draft.table.get_mut(row))
                .and_then(|cells| cells.get_mut(col)),
            FocusTarget::TableColName(col) => self
                .page_tool
                .draft
                .as_mut()
                .and_then(|draft| draft.table_cols.get_mut(col)),
            FocusTarget::PageRename => self.page_tool.rename.as_mut().map(|(_, editor)| editor),
            FocusTarget::LicenseCode => Some(&mut self.license_code),
            FocusTarget::EntryThreadNoun(_) => Some(&mut self.page_tool.thread_noun),
            FocusTarget::EntryThreadDia(_) => Some(&mut self.page_tool.thread_dia),
            FocusTarget::EntryBlock(index) => self
                .page_tool
                .draft
                .as_mut()
                .and_then(|draft| draft.blocks.get_mut(index)),
            FocusTarget::WizardName => self.page_tool.wizard.as_mut().map(|w| &mut w.name),
            FocusTarget::WizardNote => self.page_tool.wizard.as_mut().map(|w| &mut w.note),
            FocusTarget::WizardField(index) => self
                .page_tool
                .wizard
                .as_mut()
                .and_then(|w| w.fields.get_mut(index))
                .map(|field| &mut field.label),
            FocusTarget::None => None,
        }
    }

    /// 只读版本的 [`Self::editor_for`]。
    ///
    /// 输入法接口里的 `marked_text_range` 拿到的是 `&self`，而 `editor_for`
    /// 要 `&mut self` —— 两边没法共用一个实现，所以这里照抄一遍匹配分支。
    /// **加新焦点目标时两处都要改**——漏一处会编译报 E0004
    /// （见 `editor_for` 关于「故意不写兜底」的说明）。
    // 与 `editor_for` 是同一张表，长度来源相同，理由见上面那段说明
    #[allow(clippy::too_many_lines)]
    pub(crate) fn peek_editor(&self, target: FocusTarget) -> Option<&crate::editor::Editor> {
        match target {
            FocusTarget::ParserInput => Some(&self.parser.input),
            FocusTarget::ParserSearch => Some(&self.parser.search),
            FocusTarget::QuickInput => Some(&self.quick.input),
            FocusTarget::QuickResult => Some(&self.quick.result),
            FocusTarget::CatalogSearch => Some(&self.catalog_tool.search),
            FocusTarget::ImportName | FocusTarget::ImportPage | FocusTarget::ImportNote => self
                .catalog_tool
                .pending
                .as_ref()
                .map(|pending| match target {
                    FocusTarget::ImportName => &pending.name,
                    FocusTarget::ImportPage => &pending.page,
                    _ => &pending.note,
                }),
            FocusTarget::EditName
            | FocusTarget::EditStandard
            | FocusTarget::EditPage
            | FocusTarget::EditRemark => self.catalog_tool.edit.as_ref().map(|edit| match target {
                FocusTarget::EditName => &edit.name,
                FocusTarget::EditStandard => &edit.standard,
                FocusTarget::EditPage => &edit.page,
                _ => &edit.remark,
            }),
            FocusTarget::TemplateName => Some(&self.template_tool.name),
            FocusTarget::TemplateNote => Some(&self.template_tool.note),
            FocusTarget::TemplateKeyColumn => Some(&self.template_tool.key_column),
            FocusTarget::TemplateColWidth => Some(&self.template_tool.default_col_width),
            FocusTarget::TemplateRowHeight => Some(&self.template_tool.row_height),
            FocusTarget::BlockLabel
            | FocusTarget::BlockKey
            | FocusTarget::BlockUnit
            | FocusTarget::BlockHint => {
                self.template_tool
                    .block
                    .as_ref()
                    .map(|dialog| match target {
                        FocusTarget::BlockLabel => &dialog.label,
                        FocusTarget::BlockKey => &dialog.key,
                        FocusTarget::BlockUnit => &dialog.unit,
                        _ => &dialog.hint,
                    })
            }
            FocusTarget::ColumnKey
            | FocusTarget::ColumnHeader
            | FocusTarget::ColumnUnit
            | FocusTarget::ColumnWidth => {
                self.template_tool
                    .column
                    .as_ref()
                    .map(|dialog| match target {
                        FocusTarget::ColumnKey => &dialog.key,
                        FocusTarget::ColumnHeader => &dialog.header,
                        FocusTarget::ColumnUnit => &dialog.unit,
                        _ => &dialog.width,
                    })
            }
            FocusTarget::PageSearch => Some(&self.page_tool.search),
            FocusTarget::EntryTitle => self.page_tool.draft.as_ref().map(|draft| &draft.title),
            FocusTarget::EntryParts(_) => Some(&self.page_tool.parts_search),
            FocusTarget::EntrySelectNew(_) => {
                self.page_tool.select_new.as_ref().map(|(_, editor)| editor)
            }
            FocusTarget::TableCell(row, col) => self
                .page_tool
                .draft
                .as_ref()
                .and_then(|draft| draft.table.get(row))
                .and_then(|cells| cells.get(col)),
            FocusTarget::TableColName(col) => self
                .page_tool
                .draft
                .as_ref()
                .and_then(|draft| draft.table_cols.get(col)),
            FocusTarget::PageRename => self.page_tool.rename.as_ref().map(|(_, editor)| editor),
            FocusTarget::LicenseCode => Some(&self.license_code),
            FocusTarget::EntryThreadNoun(_) => Some(&self.page_tool.thread_noun),
            FocusTarget::EntryThreadDia(_) => Some(&self.page_tool.thread_dia),
            FocusTarget::PickSize(at)
            | FocusTarget::PickMaterial(at)
            | FocusTarget::PickSurface(at) => {
                let pick = self.catalog_tool.picks.get(at)?;
                Some(match target {
                    FocusTarget::PickSize(_) => &pick.size,
                    FocusTarget::PickMaterial(_) => &pick.material,
                    _ => &pick.surface,
                })
            }
            FocusTarget::EntryBlock(index) => self
                .page_tool
                .draft
                .as_ref()
                .and_then(|draft| draft.blocks.get(index)),
            FocusTarget::WizardName => self.page_tool.wizard.as_ref().map(|w| &w.name),
            FocusTarget::WizardNote => self.page_tool.wizard.as_ref().map(|w| &w.note),
            FocusTarget::WizardField(index) => self
                .page_tool
                .wizard
                .as_ref()
                .and_then(|w| w.fields.get(index))
                .map(|field| &field.label),
            FocusTarget::GlobalSearch => Some(&self.finder.query),
            FocusTarget::None => None,
        }
    }
}

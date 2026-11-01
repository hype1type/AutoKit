//! `CarreApp` 里「entry」这一块（从 pages.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    pub fn page_select(&mut self, id: &str, cx: &mut Context<Self>) {
        let (entry, template) = match (
            self.page_tool
                .current
                .as_ref()
                .and_then(|p| p.entry(id))
                .cloned(),
            self.page_tool.template.as_ref(),
        ) {
            // 克隆一份模板：后面要改 page_tool（清临时状态），借着它就没法改了
            (Some(entry), Some(template)) => (entry, template.clone()),
            (Some(_), None) => {
                self.set_status(
                    "这一页还没选模板（也可能是模板被删了），先去「数据模板」建一个再选",
                );
                cx.notify();
                return;
            }
            (None, _) => return,
        };
        self.page_tool.reset_transient();
        self.page_tool.draft = Some(draft_of(&entry, &template));
        self.page_tool.active_id = Some(id.to_string());
        self.page_tool.image_path_edit = None;
        self.page_tool.editing = false;
        self.page_tool.confirm_delete = false;
        self.focus = FocusTarget::None;
        cx.notify();
    }

    pub fn page_new_entry(&mut self, cx: &mut Context<Self>) {
        // 先把「正在搜标准件 / 正在新增下拉值」清掉，再借模板（借出去就没法改了）
        self.page_tool.reset_transient();
        let Some(template) = self.page_tool.template.as_ref() else {
            self.set_status("先给这一页选个模板，才知道要录什么");
            cx.notify();
            return;
        };
        let blocks = template
            .blocks
            .iter()
            .map(|block| block_editor(block, ""))
            .collect();
        let selects = vec![String::new(); template.blocks.len()];
        // 有表就摆一行空的：新条目打开就能直接往里填，不用先找「加一行」。
        // 列不固定、模板又没给初始列时，这里就是 0 列 0 行 —— 先点「＋ 列」。
        let (table_cols, table) = match template.table.as_ref() {
            Some(def) => {
                let cols = def
                    .columns
                    .iter()
                    .map(|column| table_col_editor(&column.header_text()))
                    .collect::<Vec<_>>();
                let width = cols.len();
                let rows = if width == 0 {
                    Vec::new()
                } else {
                    vec![(0..width)
                        .map(|_| table_cell_editor(""))
                        .collect::<Vec<_>>()]
                };
                (cols, rows)
            }
            None => (Vec::new(), Vec::new()),
        };
        let mut title = Editor::new(false, "");
        title.family = SharedString::from(theme::FONT_UI);
        title.font_size = 17.0;
        title.line_height = 24.0;
        title.bold = true;
        self.page_tool.draft = Some(Draft {
            id: String::new(),
            title,
            blocks,
            selects,
            table_cols,
            table,
            // 行键：模板定死了以模板为准；留空的表等这一条自己挑（见表头上方的选择行）
            key_column: String::new(),
            // 新建条目时展示偏好留空（None / 0），渲染退回模板默认；用户改一次才落到这一条
            table_full_width: None,
            table_col_width: 0.0,
            table_row_height: 0.0,
            table_align: None,
            table_auto_width: false,
            is_new: true,
        });
        self.page_tool.active_id = None;
        self.page_tool.image_path_edit = None;
        self.page_tool.editing = true;
        self.focus = FocusTarget::EntryTitle;
        self.set_status("新条目：标题随便写（列表上就显示它），块按模板填，回车换行");
        cx.notify();
    }

    /// 点「编辑」：把这一条从只读翻回可改。
    ///
    /// 草稿是按当前存的条目重建的，所以「放弃修改」只要重建一次就回到原样，
    /// 不用自己记一份快照。
    pub fn page_start_edit(&mut self, cx: &mut Context<Self>) {
        let Some(template) = self.page_tool.template.clone() else {
            self.set_status("这一页没有模板，改不了");
            cx.notify();
            return;
        };
        let Some(id) = self.page_tool.active_id.clone() else {
            self.set_status("先在左边选一条");
            cx.notify();
            return;
        };
        let Some(entry) = self
            .page_tool
            .current
            .as_ref()
            .and_then(|page| page.entry(&id))
            .cloned()
        else {
            self.set_status("这条已经不在页里了");
            cx.notify();
            return;
        };
        self.page_tool.reset_transient();
        self.page_tool.draft = Some(draft_of(&entry, &template));
        self.page_tool.editing = true;
        self.page_tool.image_path_edit = None;
        self.focus = FocusTarget::None;
        // 螺纹区的件名先按「这一条里最后一个标准件」填好：多数时候就是要给
        // 那一个生成 `螺母-M05*0.8`，省得每次重新打字
        self.page_thread_seed(&template, &entry);
        self.set_status(format!("改「{}」 · 改完点「保存」才写文件", entry.title));
        cx.notify();
    }

    /// 点「放弃修改」：按文件里那条重建草稿，回到只读。
    pub fn page_cancel_edit(&mut self, cx: &mut Context<Self>) {
        let Some(template) = self.page_tool.template.clone() else {
            self.page_tool.editing = false;
            cx.notify();
            return;
        };
        let Some(id) = self.page_tool.active_id.clone() else {
            self.page_tool.draft = None;
            self.page_tool.editing = false;
            cx.notify();
            return;
        };
        self.page_tool.draft = self
            .page_tool
            .current
            .as_ref()
            .and_then(|page| page.entry(&id))
            .map(|entry| draft_of(entry, &template));
        self.page_tool.editing = false;
        self.page_tool.image_path_edit = None;
        self.page_tool.reset_transient();
        self.focus = FocusTarget::None;
        self.set_status("放弃修改，回到只读");
        cx.notify();
    }

    pub fn page_save_entry(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.page_tool.draft.take() else {
            return;
        };
        let Some(template) = self.page_tool.template.clone() else {
            self.page_tool.draft = Some(draft);
            self.set_status("这一页还没有模板，存不了");
            cx.notify();
            return;
        };
        let Some(mut page) = self.page_tool.current.take() else {
            self.page_tool.draft = Some(draft);
            return;
        };

        let mut entry = draft_to_entry(&draft, &template);
        let missing: Vec<String> = template
            .blocks
            .iter()
            .filter(|b| b.required && block::is_empty_value(entry.value(&b.key)))
            .map(|b| b.title().to_string())
            .collect();

        let is_new = draft.is_new || page.index_of(&entry.id).is_none();
        if is_new {
            entry.id = page.next_id();
            page.add(entry);
        } else {
            page.upsert(entry);
        }
        let saved_id = if is_new {
            page.entries
                .last()
                .map(|e| e.id.clone())
                .unwrap_or_default()
        } else {
            draft.id.clone()
        };

        match page::save_page(&page) {
            Ok(_) => {
                // 页内容变了，全库搜索的索引里那份文本就过期了
                self.finder.dirty = true;
                self.page_tool.problems = page.validate();
                self.page_tool.active_id = Some(saved_id.clone());
                self.page_tool.draft = page
                    .entry(&saved_id)
                    .map(|entry| draft_of(entry, &template));
                self.page_tool.current = Some(page);
                // 存完立刻变回只读：这条数据「定住了」，再改要显式点「编辑」
                self.page_tool.editing = false;
                self.page_tool.image_path_edit = None;
                self.page_tool.reset_transient();
                self.focus = FocusTarget::None;
                let name = self
                    .page_tool
                    .current
                    .as_ref()
                    .map(|p| p.title())
                    .unwrap_or_default();
                if missing.is_empty() {
                    self.set_status(format!("已保存到「{name}」· 现在只读，要改点「编辑」"));
                } else {
                    // 必填只提醒，不拦保存：手册里常有「暂时不知道」的项
                    self.set_status(format!(
                        "已保存到「{name}」，但还缺必填：{} · 现在只读，要改点「编辑」",
                        missing.join("、")
                    ));
                }
            }
            Err(err) => {
                self.page_tool.draft = Some(draft_of(
                    page.entry(&saved_id).unwrap_or(&Entry::default()),
                    &template,
                ));
                self.page_tool.current = Some(page);
                self.set_status(format!("保存失败：{err}"));
            }
        }
        cx.notify();
    }

    pub fn page_delete_entry(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.page_tool.active_id.clone() else {
            return;
        };
        let Some(mut page) = self.page_tool.current.take() else {
            return;
        };
        let page_name = page.name.clone();
        let removed = page.remove(&id);
        // 删之前先进回收站：挪不进去就整个放弃，别出现「回收站没进、数据也没了」
        if let Some(entry) = removed.as_ref() {
            if let Err(err) = page::trash_entry(&page_name, entry) {
                self.page_tool.current = Some(page);
                self.set_status(format!("删除失败（进回收站出错）：{err}"));
                cx.notify();
                return;
            }
        }
        match page::save_page(&page) {
            Ok(_) => {
                // 页内容变了，全库搜索的索引里那份文本就过期了
                self.finder.dirty = true;
                self.page_tool.problems = page.validate();
                self.page_tool.active_id = page.entries.first().map(|e| e.id.clone());
                self.page_tool.draft = page
                    .entries
                    .first()
                    .zip(self.page_tool.template.as_ref())
                    .map(|(entry, template)| draft_of(entry, template));
                self.page_tool.current = Some(page);
                self.page_tool.confirm_delete = false;
                // 删完自动选中下一条 —— 一律从只读开始，别接着上一条的编辑态
                self.page_tool.editing = false;
                self.page_tool.image_path_edit = None;
                self.focus = FocusTarget::None;
                self.set_status(format!(
                    "「{}」已放进回收站（回收站「条目」里能还原）",
                    removed
                        .map(|entry| entry.title)
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| id.clone())
                ));
            }
            Err(err) => {
                self.page_tool.current = Some(page);
                self.set_status(format!("删除失败：{err}"));
            }
        }
        cx.notify();
    }

    /// 下拉块点一个候选值。
    pub fn page_pick_option(&mut self, index: usize, value: &str, cx: &mut Context<Self>) {
        if let Some(draft) = self.page_tool.draft.as_mut() {
            if let Some(slot) = draft.selects.get_mut(index) {
                // 再点一次同一个就是取消（下拉不该逼人选）
                if slot == value {
                    slot.clear();
                } else {
                    *slot = value.to_string();
                }
            }
        }
        cx.notify();
    }

    pub fn page_select_new_start(&mut self, index: usize, cx: &mut Context<Self>) {
        let mut editor = Editor::new(false, "");
        editor.gutter = false;
        editor.family = SharedString::from(theme::FONT_UI);
        editor.font_size = 12.0;
        editor.line_height = 20.0;
        self.page_tool.select_new = Some((index, editor));
        self.focus = FocusTarget::EntrySelectNew(index);
        self.set_status("输入一个新的候选值，回车确认（Esc 取消）");
        cx.notify();
    }

    /// 确认新候选：写进本页模板的候选（**只在内存里**）+ 选中它。
    pub fn page_select_new_confirm(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((active, editor)) = self.page_tool.select_new.take() else {
            return;
        };
        if active != index {
            self.page_tool.select_new = Some((active, editor));
            return;
        }
        let value = editor.text.trim().to_string();
        if value.is_empty() {
            self.focus = FocusTarget::None;
            self.set_status("没输入内容，取消新增");
            cx.notify();
            return;
        }
        if let Some(template) = self.page_tool.template.as_mut() {
            if let Some(block) = template.blocks.get_mut(index) {
                if !block.options.iter().any(|option| option == &value) {
                    block.options.push(value.clone());
                }
            }
        }
        if let Some(draft) = self.page_tool.draft.as_mut() {
            if let Some(slot) = draft.selects.get_mut(index) {
                *slot = value.clone();
            }
        }
        self.focus = FocusTarget::None;
        self.set_status(format!(
            "已新增并选中「{value}」· 候选只在本次运行内有效，要长期保留去模板页加"
        ));
        cx.notify();
    }

    pub fn page_select_new_cancel(&mut self, cx: &mut Context<Self>) {
        self.page_tool.select_new = None;
        self.focus = FocusTarget::None;
        self.set_status("取消新增候选");
        cx.notify();
    }

    /// 图片块：选文件，**拷进这一页的图片目录**再把路径追加进那一块（一行一个）。
    ///
    /// 只记绝对路径的话，图一挪、换台机器、把 data 目录拷给别人，这条就废了；
    /// 所以走 `media::import`：文件落地到 `pages/media/<页名>/`，块里存相对路径。
    /// 拷失败（磁盘满 / 没权限）不拦着用户干活：退回记原路径，状态栏说明白。
    pub fn page_pick_image(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("图片", &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
            .pick_file()
        else {
            return;
        };
        self.page_push_image(index, &path, cx);
    }

    /// 把一张（已选好 / 拖进来的）图放进块里：先拷进数据目录，再写路径。
    pub(crate) fn page_push_image(
        &mut self,
        index: usize,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        let page_name = self
            .page_tool
            .current
            .as_ref()
            .map(|page| page.name.clone())
            .unwrap_or_default();
        let (stored, note) = match carre_core::media::import(&page_name, path) {
            Ok(stored) => (stored, "已拷进数据目录".to_string()),
            Err(err) => (
                path.to_string_lossy().to_string(),
                format!("没拷进数据目录（{err}），先按原路径记着"),
            ),
        };
        if let Some(draft) = self.page_tool.draft.as_mut() {
            if let Some(editor) = draft.blocks.get_mut(index) {
                let current = editor.text.trim_end().to_string();
                let joined = if current.is_empty() {
                    stored.clone()
                } else {
                    format!("{current}\n{stored}")
                };
                editor.set_text(&joined);
            }
        }
        self.set_status(format!("加了一张图（{note}；按 Ctrl+S 写进文件）"));
        cx.notify();
    }

    /// 图片块「＋ 粘贴」：把剪贴板里的图（截图 / 复制的图片文件）放进这一块。
    ///
    /// 录检测记录时图通常是**截的**，不是存成文件再选的。这里跟「目录挂图」的
    /// Ctrl+V 走同一条路：位图先落成临时 PNG，再由 `media::import` 收进这一页的
    /// 图片目录 —— 块里仍然只存相对路径，临时文件用完就删。
    pub fn page_paste_image(&mut self, index: usize, cx: &mut Context<Self>) {
        // 临时文件名带中文与时间戳：`media::import` 会按「原名-指纹」落库，
        // 存成 `粘贴的图-1730...-ab12cd34.png` 比 `carre-page-paste-1234` 好认
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let temp = std::env::temp_dir().join(format!("粘贴的图-{stamp}.png"));
        if crate::platform::clipboard_image_to_png(&temp) {
            self.page_push_image(index, &temp, cx);
            let _ = std::fs::remove_file(&temp);
            return;
        }
        // 资源管理器里「复制」一张图片文件时，剪贴板里是路径不是位图
        if let Some(path) = crate::tools::catalog::clipboard_file_path(cx) {
            self.page_push_image(index, &path, cx);
            return;
        }
        self.set_status("剪贴板里没有图片（先截图，或在资源管理器里复制一个图片文件）");
        cx.notify();
    }

    /// 图片块里「从这一条去掉」一张图。
    pub fn page_drop_image(&mut self, index: usize, path: &str, cx: &mut Context<Self>) {
        let mut changed = false;
        if let Some(editor) = self
            .page_tool
            .draft
            .as_mut()
            .and_then(|draft| draft.blocks.get_mut(index))
        {
            let kept: Vec<String> = editor
                .text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && *line != path)
                .map(str::to_string)
                .collect();
            editor.set_text(&kept.join("\n"));
            changed = true;
        }
        if changed {
            self.set_status("从这一条里去掉了一张图（按 Ctrl+S 才写进文件）");
        }
        cx.notify();
    }

    /// 图片块在「只看缩略图」和「手填路径」之间切换。
    pub fn page_toggle_image_path(&mut self, index: usize, cx: &mut Context<Self>) {
        self.page_tool.image_path_edit = if self.page_tool.image_path_edit == Some(index) {
            None
        } else {
            Some(index)
        };
        if self.page_tool.image_path_edit.is_some() {
            self.focus = FocusTarget::EntryBlock(index);
        }
        cx.notify();
    }
}

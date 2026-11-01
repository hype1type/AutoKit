//! `CarreApp` 里「page_ops」这一块（从 pages.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 只读的标准件块里点一个编号：切到「标准件目录」并选中它。
    ///
    /// 录数据时最常问的一句是「这个 Q3xx 到底是什么件」；以前只能自己记住编号、
    /// 切过去再贴一遍。现在点一下就到。
    pub fn page_open_in_catalog(&mut self, code: &str, cx: &mut Context<Self>) {
        let raw = code.trim().to_string();
        if raw.is_empty() {
            return;
        }
        // 块里存的常常是**完整型号**（`Q3241016TF61` / `YQ3241016TF61`），
        // 目录里只有编号（`Q324`）：按「查得到的最长前缀」跳，跳不过去才报错。
        let code = parts::catalog_code_of(&self.catalog, &raw);
        if self.catalog.get(&code).is_none() {
            // 认不出来的编号也给个说法，别让点击像没反应
            self.set_status(format!("对照表里没有「{raw}」这一条"));
            cx.notify();
            return;
        }
        self.switch_tool(crate::tools::catalog::TOOL_CATALOG, cx);
        // 搜索条件先清掉：要跳的这条可能正被过滤掉，否则右边换了图、左边没高亮
        self.catalog_tool.search.clear();
        self.catalog_apply_search(cx);
        self.catalog_show(&code, cx);
        self.set_status(format!("已跳到「{code}」的原图与规格"));
        cx.notify();
    }

    /// 打开一个链接（只读的链接块点一下就走这里）。
    ///
    /// 用户粘进来的可能是 `https://…`、`www.…`，也可能是网络盘路径
    /// `\\server\share\x.pdf`。前两种补成 URL 交给浏览器，后一种直接交给系统。
    pub fn page_open_link(&mut self, url: &str, cx: &mut Context<Self>) {
        let raw = url.trim();
        if raw.is_empty() {
            return;
        }
        // 已经是绝对路径 / 带协议的，原样交给系统；其余补成 https
        let absolute = raw.starts_with("\\\\")
            || raw.starts_with("//")
            || raw.starts_with('/')
            || raw.get(1..3) == Some(":/")
            || raw.get(1..3) == Some(":\\");
        let target = if absolute || raw.contains("://") || raw.starts_with("mailto:") {
            raw.to_string()
        } else {
            format!("https://{raw}")
        };
        if crate::platform::open_url(&target) {
            self.set_status(format!("已用系统默认程序打开：{target}"));
        } else {
            self.set_status(format!(
                "打不开「{target}」：系统没有关联的程序，先手动复制"
            ));
        }
        cx.notify();
    }

    /// 点「选日期」：按块里现有的值决定日历翻到哪个月（空着就用今天）。
    pub fn page_date_start(&mut self, index: usize, cx: &mut Context<Self>) {
        let text = self
            .page_tool
            .draft
            .as_ref()
            .and_then(|draft| draft.blocks.get(index))
            .map(|editor| editor.text.clone())
            .unwrap_or_default();
        let (year, month, _) = parse_date_parts(&text).unwrap_or_else(|| {
            let today = chrono::Local::now().date_naive();
            (
                chrono::Datelike::year(&today),
                chrono::Datelike::month(&today),
                None,
            )
        });
        self.page_tool.date_pick = Some(DatePick {
            block: index,
            year,
            month: month.clamp(1, 12),
        });
        self.focus = FocusTarget::None;
        cx.notify();
    }

    /// 日历上「‹ ›」翻月（`delta` 单位是月，可正可负）。
    pub fn page_date_shift(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(pick) = self.page_tool.date_pick.as_mut() else {
            return;
        };
        let mut year = pick.year;
        let mut month = pick.month as i32 + delta;
        while month < 1 {
            month += 12;
            year -= 1;
        }
        while month > 12 {
            month -= 12;
            year += 1;
        }
        pick.year = year;
        pick.month = month as u32;
        cx.notify();
    }

    /// 点日历上的某一天：写进那个块的输入框并关掉日历。
    pub fn page_date_set(&mut self, day: u32, cx: &mut Context<Self>) {
        let Some(pick) = self.page_tool.date_pick.take() else {
            return;
        };
        let text = format!("{:04}-{:02}-{:02}", pick.year, pick.month, day);
        if let Some(editor) = self
            .page_tool
            .draft
            .as_mut()
            .and_then(|draft| draft.blocks.get_mut(pick.block))
        {
            editor.set_text(&text);
        }
        self.set_status(format!("日期选了 {text}（按保存才写进文件）"));
        cx.notify();
    }

    /// 「今天」：直接填今天并关掉日历。
    pub fn page_date_today(&mut self, cx: &mut Context<Self>) {
        let today = chrono::Local::now().date_naive();
        let day = chrono::Datelike::day(&today);
        if let Some(pick) = self.page_tool.date_pick.as_mut() {
            pick.year = chrono::Datelike::year(&today);
            pick.month = chrono::Datelike::month(&today);
        }
        self.page_date_set(day, cx);
    }

    pub fn page_date_cancel(&mut self, cx: &mut Context<Self>) {
        self.page_tool.date_pick = None;
        cx.notify();
    }

    /// 侧栏点进来：`page:<页名>`。已经打开同一页就不动，免得丢掉草稿。
    pub fn page_ensure_loaded(&mut self, name: &str) {
        if self
            .page_tool
            .current
            .as_ref()
            .map(|p| p.name == name)
            .unwrap_or(false)
        {
            return;
        }
        match page::load_page(name) {
            Ok(page) => {
                let template = if page.template.trim().is_empty() {
                    None
                } else {
                    carre_core::template::load_template(&page.template).ok()
                };
                self.page_tool.problems = page.validate();
                self.page_tool.active_id = page.entries.first().map(|e| e.id.clone());
                self.page_tool.draft = page
                    .entries
                    .first()
                    .zip(template.as_ref())
                    .map(|(entry, template)| draft_of(entry, template));
                self.page_tool.current = Some(page);
                self.page_tool.template = template;
                self.page_tool.search = Editor::new(false, "");
                self.page_tool.loaded = true;
                // 换页就回到只读：上一页正在改的那条不该把这一页也带成可改
                self.page_tool.editing = false;
                self.page_tool.image_path_edit = None;
                self.page_tool.reset_transient();
                self.focus = FocusTarget::None;
                let title = self
                    .page_tool
                    .current
                    .as_ref()
                    .map(|p| p.title())
                    .unwrap_or_default();
                self.set_status(format!(
                    "{title} · {} 条 · 左边点一条是只读，要改点右边「编辑」",
                    self.page_tool
                        .current
                        .as_ref()
                        .map(|p| p.entries.len())
                        .unwrap_or(0)
                ));
            }
            Err(err) => self.set_status(format!("打不开「{name}」：{err}")),
        }
    }

    /// 刷新侧栏的页面列表（新建 / 改名 / 删除之后）。
    pub fn page_reload_list(&mut self) {
        self.page_tool.pages = page::list_pages();
    }

    /// 打开「改名」弹层：把现在的名字填进去并全选，改一个字不用重新打。
    pub fn page_rename_start(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page_tool.current.as_ref() else {
            self.set_status("还没有打开任何页");
            cx.notify();
            return;
        };
        let name = page.name.clone();
        let mut editor = Editor::new(false, &name);
        editor.gutter = false;
        editor.family = SharedString::from(theme::FONT_UI);
        editor.font_size = 13.0;
        editor.line_height = 22.0;
        editor.select_all();
        self.page_tool.rename = Some((name, editor));
        self.focus = FocusTarget::PageRename;
        cx.notify();
    }

    pub fn page_rename_cancel(&mut self, cx: &mut Context<Self>) {
        self.page_tool.rename = None;
        self.focus = FocusTarget::None;
        cx.notify();
    }

    /// 确认改名：页面文件、图片目录、块里的图片路径一起改（见 `page::rename_page`）。
    pub fn page_rename_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(old) = self.page_tool.rename.as_ref().map(|(name, _)| name.clone()) else {
            return;
        };
        let want = self
            .page_tool
            .rename
            .as_ref()
            .map(|(_, editor)| editor.text.trim().to_string())
            .unwrap_or_default();
        if want.is_empty() {
            self.set_status("新名字不能是空的");
            cx.notify();
            return;
        }
        // 正在改的那条还没存：改名会把草稿冲掉，先说清楚
        if self.page_tool.editing {
            self.set_status("这条正在编辑：先保存（Ctrl+S）或放弃，再改名");
            cx.notify();
            return;
        }
        match page::rename_page(&old, &want) {
            Ok((new_name, _)) => {
                self.page_tool.rename = None;
                self.focus = FocusTarget::None;
                // 侧栏列表 + 当前打开的那一页都得换成新名字
                self.page_reload_list();
                self.page_tool.current = None;
                self.page_tool.draft = None;
                self.page_tool.active_id = None;
                self.page_tool.loaded = false;
                let target = format!("{PAGE_PREFIX}{new_name}");
                let was_active =
                    self.active == format!("{PAGE_PREFIX}{old}") || self.active == target;
                if was_active {
                    // 直接改 active（switch_tool 见到同名会提前 return），
                    // 顺手写进 config —— 不然下次启动还去开那个已经不存在的页
                    self.active = target;
                    self.persist_ui();
                }
                self.page_ensure_loaded(&new_name);
                self.set_status(if old == new_name {
                    format!("名字没变，还是「{new_name}」")
                } else {
                    format!("已改名为「{new_name}」（图片目录也一起改了）")
                });
            }
            Err(err) => self.set_status(format!("改名失败：{err}")),
        }
        cx.notify();
    }

    /// 换模板：只影响「以后怎么显示和录入」，已有数据不动。
    pub fn page_use_template(&mut self, name: &str, cx: &mut Context<Self>) {
        let template = match carre_core::template::load_template(name) {
            Ok(template) => template,
            Err(err) => {
                self.set_status(format!("模板读不出来：{err}"));
                cx.notify();
                return;
            }
        };
        let Some(mut page) = self.page_tool.current.take() else {
            return;
        };
        page.template = name.to_string();
        match page::save_page(&page) {
            Ok(_) => {
                self.set_status(format!("这一页以后按「{name}」录（已有条目的数据没动）"));
            }
            Err(err) => self.set_status(format!("换模板没存上：{err}")),
        }
        self.page_tool.current = Some(page);
        self.page_tool.template = Some(template);
        self.page_tool.template_picker = false;
        // 模板换了，草稿得按新块重建（原来的输入框对不上了）
        self.page_tool.draft = self
            .page_tool
            .active_id
            .clone()
            .and_then(|id| {
                self.page_tool
                    .current
                    .as_ref()
                    .and_then(|p| p.entry(&id))
                    .cloned()
            })
            .zip(self.page_tool.template.as_ref())
            .map(|(entry, template)| draft_of(&entry, template));
        // 模板变了、草稿是新组的：别接着上一份草稿的编辑态
        self.page_tool.editing = false;
        self.page_tool.image_path_edit = None;
        self.focus = FocusTarget::None;
        cx.notify();
    }

    /// 新页（从侧栏「＋ 页面」或模板页进来）。
    pub fn page_create(&mut self, name: &str, template: &str, cx: &mut Context<Self>) {
        let mut page = Page::new(name, template);
        page.icon = name
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default();
        match page::save_page(&page) {
            Ok(_) => {
                self.page_reload_list();
                self.page_ensure_loaded(&page.name);
                self.set_status(format!("建好页面「{}」", page.name));
            }
            Err(err) => self.set_status(format!("建页面失败：{err}")),
        }
        cx.notify();
    }

    // ------------------------------------------------------------------
    pub fn page_delete_page(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page_tool.current.as_ref() else {
            return;
        };
        let name = page.name.clone();
        let next = self
            .page_tool
            .pages
            .iter()
            .map(|meta| meta.name.clone())
            .find(|candidate| candidate != &name);
        match page::delete_tool_page(&name) {
            Ok(text) => {
                self.page_tool.confirm_delete_page = false;
                self.page_tool.current = None;
                self.page_tool.template = None;
                self.page_tool.draft = None;
                self.page_tool.active_id = None;
                self.page_reload_list();
                match next {
                    Some(other) => self.switch_tool(&format!("{PAGE_PREFIX}{other}"), cx),
                    None => self.switch_tool(TOOL_PARSER, cx),
                }
                self.set_status(text);
            }
            Err(err) => self.set_status(format!("删页失败：{err}")),
        }
        cx.notify();
    }
}

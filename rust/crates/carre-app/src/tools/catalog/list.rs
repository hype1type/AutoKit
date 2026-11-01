//! `CarreApp` 上属于「list」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 选择与加载
    // ------------------------------------------------------------------
    pub fn catalog_apply_search(&mut self, cx: &mut Context<Self>) {
        let keyword = self.catalog_tool.search.text.trim().to_string();
        self.catalog_tool
            .refresh_rows(&self.catalog, &self.specs, &keyword);
        self.rebuild_row_items();
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 选型夹（临时小组，只在内存里）
    // ------------------------------------------------------------------
    /// 勾 / 取消勾一个编号。行首的小方框、详情页的「加入选型」、选型夹里的
    /// 「×」都走这里，状态永远只有一份。
    pub fn catalog_toggle_pick(&mut self, code: &str, cx: &mut Context<Self>) {
        self.catalog_tool.pick_menu = None;
        let added = self.catalog_tool.toggle_pick(code);
        let count = self.catalog_tool.picks.len();
        self.set_status(if added {
            format!("已加入选型：{code}（共 {count} 个）")
        } else {
            format!("已移出选型：{code}（共 {count} 个）")
        });
        cx.notify();
    }

    pub fn catalog_clear_picks(&mut self, cx: &mut Context<Self>) {
        let count = self.catalog_tool.picks.len();
        if count == 0 {
            self.set_status("选型夹本来就是空的");
            cx.notify();
            return;
        }
        self.catalog_tool.picks.clear();
        self.set_status(format!("已清空选型（{count} 个）"));
        cx.notify();
    }

    /// 复制选型清单：一行一个，`编号<Tab>产品名称` —— 粘进 Excel 正好两列，
    /// 贴进聊天窗口也还看得懂。
    pub fn catalog_copy_picks(&mut self, cx: &mut Context<Self>) {
        let picks = self.catalog_tool.picks.clone();
        if picks.is_empty() {
            self.set_status("选型夹是空的：先点行首的小方框挑几个件");
            cx.notify();
            return;
        }
        let text = picks
            .iter()
            .map(|pick| {
                let model = pick.model();
                let name = self
                    .catalog
                    .get(&pick.code)
                    .map(|entry| entry.name.as_str())
                    .unwrap_or("");
                if name.is_empty() {
                    model
                } else {
                    // Tab 分隔：粘进 Excel 正好两列，粘进数据页的「粘贴选型」也认
                    format!("{model}\t{name}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.set_status(format!(
            "已复制选型清单（{} 个：完整型号 + 名称，可直接粘回数据页）",
            picks.len()
        ));
        cx.notify();
    }

    /// 重建列表行的显示数据（名称 + 图片标记）。
    ///
    /// 只在「搜索结果变了 / 规格重读」时调用一次；渲染时直接拿缓存，
    /// 否则每帧 321 行都要查一遍图片来源（同页/同标准借用），滚图时纯属白烧 CPU。
    pub fn rebuild_row_items(&mut self) {
        let items: Vec<CatalogRow> = self
            .catalog_tool
            .rows
            .iter()
            .map(|code| {
                let name = self
                    .catalog
                    .get(code)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                CatalogRow {
                    code: code.clone(),
                    name,
                    mark: self.image_mark(code),
                }
            })
            .collect();
        self.catalog_tool.row_items = std::rc::Rc::new(items);
    }

    pub fn catalog_show(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(code) = self.catalog_tool.resolve_code(&self.catalog, text) else {
            self.catalog_tool.note = format!("对照表里没有「{}」这一条", text);
            // 光改备注用户根本看不见（它在图片栏脚下的小字里），状态栏也说一句
            self.set_status(format!("对照表里没有「{}」这一条", text));
            cx.notify();
            return;
        };
        // 同页跳转过来的编号可能被搜索条件挡在列表外：先放回整张表，
        // 否则右边换了图、左边却还停在旧的高亮上（看起来像没跳成功）。
        if !self.catalog_tool.rows.iter().any(|row| row == &code) {
            self.catalog_tool.search.clear();
            self.catalog_tool
                .refresh_rows(&self.catalog, &self.specs, "");
            self.rebuild_row_items();
        }
        self.catalog_select(&code, cx);
    }

    pub fn catalog_select(&mut self, code: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.catalog.get(code).cloned() else {
            return;
        };
        self.catalog_tool.selected = Some(entry.code.clone());
        self.catalog_tool.active_code = Some(entry.code.clone());
        self.focus = FocusTarget::None;
        // 裁剪框是「从这张图上框出来的」：换了编号就作废，
        // 否则会把 A 的框合并后挂到 B 身上（而且用的还是 B 的图）。
        if self
            .catalog_tool
            .crop
            .as_ref()
            .map(|crop| crop.code != entry.code)
            .unwrap_or(false)
        {
            self.catalog_tool.crop = None;
        }

        let sources = standards::sources_for(&self.catalog, &self.specs, &entry.code);
        let info = self.catalog_info(&entry, &sources);
        self.catalog_load_panes(&entry, &sources);

        self.catalog_tool.note = format!(
            "{} · {} · 页次 {}",
            entry.code,
            if entry.name.is_empty() {
                "（无名称）"
            } else {
                entry.name.as_str()
            },
            if entry.page > 0 {
                entry.page.to_string()
            } else {
                "-".to_string()
            }
        );
        self.catalog_tool.info = info;
        self.set_status(format!("已选中：{} {}", entry.code, entry.name));
        // 列表有 300 多条，选中的那条很可能在视野外：滚过去。
        // 不滚的话「右键跳目录」看起来就像没跳 —— 右边信息变了，左边没动。
        if let Some(index) = self
            .catalog_tool
            .row_items
            .iter()
            .position(|row| row.code == entry.code)
        {
            self.catalog_tool.list_scroll.scroll_to_item(index);
        }
        self.sync_pdf_window(&entry, cx);
        cx.notify();
    }

    /// 类别 / 缺图筛选：一行小 chip，点一下切换，再点取消。
    pub(crate) fn catalog_filters(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let cats = self.catalog_tool.categories(&self.catalog);
        let current = self.catalog_tool.category.clone();
        let mut row = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .mr_1()
                    .child("类别"),
            )
            .child(
                widgets::tool_toggle("cat-all", "全部", current.is_none()).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.catalog_tool.category = None;
                        this.catalog_apply_search(cx);
                    },
                )),
            );
        for cat in cats {
            let label = format!("Q{}", cat);
            let on = current.as_deref() == Some(cat.as_str());
            row = row.child(
                widgets::tool_toggle(SharedString::from(format!("cat-{}", cat)), &label, on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.catalog_tool.category = if on { None } else { Some(cat.clone()) };
                        this.catalog_apply_search(cx);
                    })),
            );
        }
        row = row.child(div().flex_1()).child(
            widgets::tool_toggle(
                "only-missing",
                "只看没挂图的",
                self.catalog_tool.only_missing,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.catalog_tool.only_missing = !this.catalog_tool.only_missing;
                this.catalog_apply_search(cx);
            })),
        );
        row
    }

    pub(crate) fn catalog_list(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let items = self.catalog_tool.row_items.clone();
        let selected = self.catalog_tool.selected.clone();
        // 行**直接**挂在滚动容器下（不再套一层）：`ScrollHandle::scroll_to_item`
        // 用的是直接子元素的布局框，套一层的话索引就对不上了。
        let mut rows: Vec<gpui::AnyElement> = Vec::with_capacity(items.len().max(1));
        if items.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("没有匹配的条目")
                    .into_any_element(),
            );
        }
        for item in items.iter() {
            let is_selected = selected.as_deref() == Some(item.code.as_str());
            let picked = self.catalog_tool.is_picked(&item.code);
            rows.push(
                self.catalog_row(
                    item.code.clone(),
                    item.name.clone(),
                    item.mark,
                    is_selected,
                    picked,
                    cx,
                )
                .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .w(px(320.))
            .flex_none()
            .min_h_0()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded_md()
            .bg(theme::c(theme::PANEL))
            .child(Self::catalog_list_head())
            .child(
                div()
                    .id("catalog-scroll")
                    .flex()
                    .flex_col()
                    .p_1()
                    .gap_0p5()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.catalog_tool.list_scroll)
                    .children(rows),
            )
            .child(self.pick_panel(cx))
    }

    /// 列表列头：与行的列宽对齐（勾选 22 / 编号 62 / 名称弹性 / 图 16）。
    pub(crate) fn catalog_list_head() -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme::c(theme::BORDER))
            .text_size(px(11.))
            .text_color(theme::c(theme::MUTED))
            .child(div().w(px(22.)).flex_none())
            .child(div().w(px(62.)).flex_none().child("编号"))
            .child(div().flex_1().child("产品名称"))
            .child(div().w(px(16.)).flex_none().child("图"))
    }

    /// 列表里的一行：勾选框 + 编号 + 名称 + 挂图标记。
    pub(crate) fn catalog_row(
        &mut self,
        code: String,
        name: String,
        mark: &'static str,
        is_selected: bool,
        picked: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let code_for_pick = code.clone();
        div()
            .id(SharedString::from(format!("cat-{}", code)))
            .flex()
            .items_center()
            .gap_2()
            .h(px(26.))
            .px_2()
            .rounded_sm()
            .cursor_pointer()
            .text_size(px(12.))
            .when(is_selected, |d| {
                d.bg(theme::c(theme::ACCENT_SOFT))
                    .text_color(theme::c(theme::ACCENT))
            })
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .child(
                // 选型勾选框：整格（22×行高）都能点，别让人对着 13px 的小框瞄。
                // 点它只勾选、不跳转（stop_propagation）。
                div()
                    .id(SharedString::from(format!("pick-{}", code)))
                    .w(px(22.))
                    .h_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.catalog_toggle_pick(&code_for_pick, cx);
                    }))
                    .child(
                        div()
                            .w(px(13.))
                            .h(px(13.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .border_1()
                            .border_color(theme::c(if picked {
                                theme::ACCENT
                            } else {
                                theme::BORDER
                            }))
                            .when(picked, |d| d.bg(theme::c(theme::ACCENT)))
                            .text_size(px(9.))
                            .text_color(theme::fixed(theme::TEXT_ON_ACCENT))
                            .child(if picked { "✓" } else { "" }),
                    ),
            )
            .child(
                div()
                    .w(px(62.))
                    .flex_none()
                    .font_family(theme::FONT_MONO)
                    .font_weight(FontWeight::BOLD)
                    .whitespace_nowrap()
                    .child(code.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(theme::c(if is_selected {
                        theme::ACCENT
                    } else {
                        theme::TEXT
                    }))
                    .child(name),
            )
            .child(
                div()
                    .w(px(16.))
                    .flex_none()
                    .text_color(theme::c(theme::SPEC_OK))
                    .child(mark),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.catalog_select(&code, cx);
            }))
    }

    // ------------------------------------------------------------------
    // 快捷键
    // ------------------------------------------------------------------
    /// ↑↓ 在结果列表里挪一格（搜索框里也能用：输完 `Q12` 直接按 ↓ 挑）。
    pub fn catalog_move_selection(&mut self, delta: i32, cx: &mut Context<Self>) {
        let rows = self.catalog_tool.rows.clone();
        if rows.is_empty() {
            return;
        }
        let current = self
            .catalog_tool
            .selected
            .as_ref()
            .and_then(|code| rows.iter().position(|row| row == code));
        let next = match (current, delta) {
            (Some(pos), d) if d < 0 => pos.saturating_sub(1),
            (Some(pos), _) => (pos + 1).min(rows.len() - 1),
            (None, _) => 0,
        };
        let code = rows[next].clone();
        self.catalog_select(&code, cx);
        // 键盘挪动时把那一行滚进视野，否则按十几下就「看不见选中在哪」了
        self.catalog_tool.list_scroll.scroll_to_item(next);
        self.set_status(format!("{}/{} · {code}", next + 1, rows.len()));
    }
}

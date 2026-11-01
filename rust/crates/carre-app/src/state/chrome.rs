//! `CarreApp` 里「chrome」这一块（从 state.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    // ------------------------------------------------------------------
    // 界面
    // ------------------------------------------------------------------
    // ------------------------------------------------------------------
    // 自绘标题栏
    // ------------------------------------------------------------------
    /// 系统标题栏关掉之后自己画的那一条（32px 高）。
    ///
    /// 两件事要靠系统，别自己模拟：
    /// 1. **拖动**：把「把手」单独做成一个子 div 并申报 `WindowControlArea::Drag`。
    ///    不能挂在整个标题栏上 —— 命中框是父在前子在后排的，父级一旦申报
    ///    Drag，右侧三个按钮的控制区就被盖住，按钮会变成「拖动窗口」。
    /// 2. **最小化 / 最大化 / 关闭**：同样申报控制区，由系统按 `HTMINBUTTON /
    ///    HTMAXBUTTON / HTCLOSE` 处理，双击最大化、贴边分屏都还在。
    ///    这三个按钮**不挂 on_click**：系统各做一次、我们再各做一次，
    ///    最大化会被切两下（等于没变）。
    pub(crate) fn title_bar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("title-bar")
            .h(px(TITLE_BAR_H))
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .bg(theme::c(theme::PANEL))
            .border_b_1()
            .border_color(theme::c(theme::BORDER))
            .text_size(px(12.))
            .text_color(theme::c(theme::MUTED))
            // 侧栏折叠开关：一个图标按钮，永远在最左边
            .child(
                self.title_button("sidebar-toggle", "≡", "展开 / 折叠侧边栏")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
            )
            // ---- 拖动区（把手）----
            //
            // 这一段的鼠标事件**不会进 gpui**：`platform.rs` 的命中测试把它
            // 报成 `HTCAPTION`，拖动 / 双击最大化 / 贴边分屏全由系统按原生
            // 标题栏处理。所以这里只放文字，不挂任何 `on_mouse_down`。
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::c(theme::TEXT))
                            .child(APP_TITLE),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.))
                            .text_color(theme::c(theme::HINT_TEXT))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.tool_title()),
                    ),
            )
            .child(self.window_button("win-min", "–", crate::platform::minimize_window, false))
            .child(self.window_button("win-max", "□", crate::platform::toggle_maximize, false))
            .child(self.window_button("win-close", "×", crate::platform::close_window, true))
    }

    /// 标题栏左侧的图标按钮（侧栏开关这类）。
    pub(crate) fn title_button(
        &self,
        id: &'static str,
        glyph: &'static str,
        tip: &'static str,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(26.))
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .text_size(px(12.))
            .text_color(theme::c(theme::MUTED))
            .cursor_pointer()
            .hover(|s| {
                s.bg(theme::c(theme::ROW_HOVER))
                    .text_color(theme::c(theme::TEXT))
            })
            .tooltip(widgets::tip(tip))
            .child(glyph)
    }

    /// 标题栏右侧的系统按钮：最小化 / 最大化 / 关闭。
    ///
    /// 动作走 `platform.rs` 的 Win32（`WindowControlArea` 在 gpui 0.2.2 的
    /// Windows 后端不生效，命中测试拿不到申报区域，只能自己调）。
    pub(crate) fn window_button(
        &self,
        id: &'static str,
        glyph: &'static str,
        action: fn(),
        danger: bool,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(38.))
            .h(px(TITLE_BAR_H - 4.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .text_size(px(11.))
            .text_color(theme::c(theme::MUTED))
            .cursor_pointer()
            .on_click(move |_, _, _| action())
            .hover(move |s| {
                s.bg(if danger {
                    theme::c(theme::DANGER)
                } else {
                    theme::c(theme::ROW_HOVER)
                })
                .text_color(if danger {
                    theme::fixed(theme::TEXT_ON_ACCENT)
                } else {
                    theme::c(theme::TEXT)
                })
            })
            .child(glyph)
    }

    /// 侧栏此刻占多宽（折叠后只剩图标那一列）。
    ///
    /// 输入栏宽度、结果区宽度都按它扣减 —— 写死 `SIDEBAR_W` 的话，折叠后
    /// 内容区明明变宽了，输入栏却还按 176 算，白白浪费一块。
    pub fn sidebar_w(&self) -> f32 {
        if self.sidebar_collapsed {
            SIDEBAR_W_MINI
        } else {
            SIDEBAR_W
        }
    }

    /// 侧栏整体折叠 / 展开（状态写盘，下次启动按它来）。
    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        save_sidebar_collapsed(self.sidebar_collapsed);
        self.status = if self.sidebar_collapsed {
            "侧边栏已折叠（点标题栏 ≡ 展开）".to_string()
        } else {
            "侧边栏已展开".to_string()
        };
        cx.notify();
    }

    /// 侧栏一个一级目录的标题行：折叠三角 + 名字 + 条数。
    pub(crate) fn group_header(
        &self,
        index: usize,
        title: &'static str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let collapsed = self.collapsed[index];
        // 折叠态：目录名是一句大段文字，收成一条细分隔线就够了
        if self.sidebar_collapsed {
            return div()
                .id(SharedString::from(format!("group-{index}")))
                .h(px(10.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(18.)).h(px(1.)).bg(theme::c(theme::SIDEBAR_SEP)));
        }
        div()
            .id(SharedString::from(format!("group-{index}")))
            .flex()
            .items_center()
            .gap_1()
            .h(px(24.))
            .px_1()
            .mt_1()
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(theme::c(theme::SIDEBAR_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.collapsed[index] = !this.collapsed[index];
                cx.notify();
            }))
            .child(
                div()
                    .w(px(10.))
                    .flex_none()
                    .text_size(px(9.))
                    .text_color(theme::c(theme::SIDEBAR_MUTED))
                    .child(if collapsed { "▸" } else { "▾" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::c(theme::SIDEBAR_MUTED))
                    .child(title),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::SIDEBAR_MUTED))
                    .child(count.to_string()),
            )
    }

    /// 侧栏一个工具项：**折叠态是一个图标按钮，展开态是图标块 + 名字**。
    pub(crate) fn nav_item(
        &self,
        id: &str,
        title: &str,
        icon: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if self.sidebar_collapsed {
            self.nav_item_mini(id, title, icon, cx)
        } else {
            self.nav_item_full(id, title, icon, cx)
        }
    }

    /// 折叠态的工具项：一个字的图标，名字走悬停提示。
    pub(crate) fn nav_item_mini(
        &self,
        id: &str,
        title: &str,
        icon: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let active = self.active == id;
        let id_for_click = id.to_string();
        div()
            .id(SharedString::from(format!("tool-{id}")))
            .w(px(34.))
            .h(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .cursor_pointer()
            .text_size(px(13.))
            .bg(if active {
                theme::sidebar_active()
            } else {
                gpui::transparent_black()
            })
            .text_color(theme::c(if active {
                theme::SIDEBAR_ACTIVE_FG
            } else {
                theme::SIDEBAR_FG
            }))
            .when(active, |d| d.font_weight(FontWeight::BOLD))
            .hover(move |s| {
                s.bg(if active {
                    theme::sidebar_active()
                } else {
                    theme::c(theme::SIDEBAR_HOVER)
                })
            })
            .tooltip(widgets::tip(title.to_string()))
            .on_click(cx.listener(move |this, _, _, cx| this.switch_tool(&id_for_click, cx)))
            .child(icon.to_string())
    }

    /// 展开态的工具项：左侧指示条 + 图标块 + 名字。
    pub(crate) fn nav_item_full(
        &self,
        id: &str,
        title: &str,
        icon: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let active = self.active == id;
        let id_for_click = id.to_string();
        div()
            .id(SharedString::from(format!("tool-{id}")))
            .flex()
            .items_center()
            .gap_2()
            .h(px(30.))
            .pl(px(4.))
            .pr_2()
            .rounded_md()
            .cursor_pointer()
            .text_size(px(13.))
            .bg(if active {
                theme::sidebar_active()
            } else {
                theme::c(theme::SIDEBAR_BG)
            })
            .text_color(theme::c(if active {
                theme::SIDEBAR_ACTIVE_FG
            } else {
                theme::SIDEBAR_FG
            }))
            .when(active, |d| d.font_weight(FontWeight::BOLD))
            .hover(move |s| {
                s.bg(if active {
                    theme::sidebar_active()
                } else {
                    theme::c(theme::SIDEBAR_HOVER)
                })
            })
            // 选中态左侧一根指示条：底色之外再给一个「当前位置」的锚点
            .child(
                div()
                    .w(px(3.))
                    .h(px(16.))
                    .flex_none()
                    .rounded_xs()
                    .bg(theme::c(if active {
                        theme::SIDEBAR_ACTIVE_FG
                    } else {
                        theme::SIDEBAR_BG
                    })),
            )
            .child(
                div()
                    .w(px(16.))
                    .h(px(16.))
                    .flex_none()
                    .rounded_sm()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .bg(theme::c(if active {
                        theme::SIDEBAR_ACTIVE_FG
                    } else {
                        theme::SIDEBAR_SEP
                    }))
                    .text_color(theme::c(if active {
                        theme::SIDEBAR_BG
                    } else {
                        theme::SIDEBAR_FG
                    }))
                    .child(icon.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(title.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.switch_tool(&id_for_click, cx)))
    }

    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mini = self.sidebar_collapsed;
        div()
            .flex()
            .flex_col()
            .w(px(self.sidebar_w()))
            .flex_none()
            .h_full()
            // 侧栏跟外壳同色了，靠右边一根边框跟内容区分开（不再靠「深色面板」）
            .border_r_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::SIDEBAR_BG))
            .text_color(theme::c(theme::SIDEBAR_FG))
            // 顶部不再放品牌块（「CarRe / 汽车标准件工具箱」）：
            // 窗口标题栏已经写着名字，侧栏再从顶上占三行只是白吃高度。
            // 折叠态给一条同宽的留白，展开态也只是一点点呼吸空间。
            .child(div().h(px(if mini { 6.0 } else { 8.0 })).flex_none())
            // 工具多了往下滚，而不是挤成换行 / 把下面顶出窗口
            .child(
                div()
                    .id("sidebar-nav")
                    .flex_1()
                    .min_h_0()
                    .pt_2()
                    .overflow_y_scroll()
                    .child(self.sidebar_nav(mini, cx)),
            )
            .children(self.sidebar_subtitle(mini))
            .child(self.sidebar_footer(mini, cx))
    }

    /// 侧栏里的工具列表（两个一级目录 + 新建工具页）。
    pub(crate) fn sidebar_nav(&self, mini: bool, cx: &mut Context<Self>) -> gpui::Div {
        // 一级目录 1：汽车标准件（四个内置工具，写死在这里是对的 —— 它们是程序本体）
        let builtin: [(&str, &str, &str); 4] = [
            (TOOL_PARSER, "标准件解析", "析"),
            (TOOL_QUICKLOOK, "编号查询", "查"),
            (TOOL_CATALOG, "标准件目录", "目"),
            (TOOL_COVERAGE, "挂图进度", "图"),
        ];
        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(if mini { 4.0 } else { 2.0 }))
            .px(px(if mini { 7.0 } else { 8.0 }));
        // 折叠态的「目录」只是一根分隔线，没有可收的东西 —— 条目一律显示，
        // 否则折叠一次侧栏就只剩两条线，工具全看不见了。
        let group_open = |index: usize| mini || !self.collapsed[index];
        nav = nav.child(self.group_header(0, "汽车标准件", builtin.len(), cx));
        if group_open(0) {
            for (id, title, icon) in builtin {
                nav = nav.child(self.nav_item(id, title, icon, cx));
            }
        }

        // 一级目录 2：数据工具（数据模板 + 用户自建的工具页）
        // 工具页由扫 `carre/data/pages/*.json` 得到，加一页不用改代码。
        let pages: Vec<(String, String, String)> = self
            .page_tool
            .pages
            .iter()
            .map(|meta| {
                (
                    format!("{PAGE_PREFIX}{}", meta.name),
                    meta.title.clone(),
                    if meta.icon.trim().is_empty() {
                        meta.title.chars().next().unwrap_or('页').to_string()
                    } else {
                        meta.icon.clone()
                    },
                )
            })
            .collect();
        let tool_count = pages.len() + 1;
        nav = nav.child(self.group_header(1, "数据工具", tool_count, cx));
        if group_open(1) {
            nav = nav.child(self.nav_item(TOOL_TEMPLATE, "数据模板", "模", cx));
            for (id, title, icon) in &pages {
                // 工具页右键弹菜单：改名 / 导出 / 删除（内置工具没有这些操作）
                let page_name = id.trim_start_matches(PAGE_PREFIX).to_string();
                let item = self.nav_item(id, title, icon, cx).on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        let pos = gpui::point(f32::from(ev.position.x), f32::from(ev.position.y));
                        this.page_menu = Some((page_name.clone(), pos));
                        cx.notify();
                    }),
                );
                nav = nav.child(item);
            }
            nav = nav.child(self.sidebar_new_page(mini, cx));
        }
        nav
    }

    /// 「＋ 新建工具页」：跟工具项同一行高，但它是动作不是页面（虚线框提示）。
    /// 折叠态照样是一个按钮 —— 只留一个「＋」，说明交给悬停提示。
    pub(crate) fn sidebar_new_page(
        &self,
        mini: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let button = if mini {
            self.side_icon("new-tool-page", "＋", "新建工具页", false)
        } else {
            div()
                .id("new-tool-page")
                .flex()
                .items_center()
                .gap_2()
                .h(px(28.))
                .pl(px(20.))
                .pr_2()
                .mx(px(2.))
                .rounded_md()
                .border_1()
                .border_color(theme::c(theme::SIDEBAR_SEP))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(theme::c(theme::SIDEBAR_MUTED))
                .hover(|s| {
                    s.bg(theme::c(theme::SIDEBAR_HOVER))
                        .text_color(theme::c(theme::SIDEBAR_FG))
                })
                .child("＋ 新建工具页")
        };
        button.on_click(cx.listener(|this, _, _, cx| this.wizard_open(cx)))
    }

    /// 当前工具的一句话说明（原来在大横幅的副标题里；折叠态没地方放长句）。
    pub(crate) fn sidebar_subtitle(&self, mini: bool) -> Option<gpui::Div> {
        if mini {
            return None;
        }
        Some(
            div()
                .px_3()
                .pt_3()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(4.))
                        .h(px(4.))
                        .flex_none()
                        .rounded_xs()
                        .bg(theme::c(theme::SIDEBAR_MUTED)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.))
                        .text_color(theme::c(theme::SIDEBAR_MUTED))
                        .child(self.tool_subtitle()),
                ),
        )
    }

    /// 侧栏底部的动作区：折叠态是一列图标按钮，展开态才是带名字的整行。
    pub(crate) fn sidebar_footer(&self, mini: bool, cx: &mut Context<Self>) -> gpui::Div {
        if mini {
            return div()
                .border_t_1()
                .border_color(theme::c(theme::SIDEBAR_SEP))
                .py_2()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .child(
                    // 图 / 工具页 / 模板三种「删掉的东西」都归这一个抽屉，
                    // 弹窗里按功能分 tab；不占工具页，所以放侧栏底部。
                    self.side_icon("open-trash", "回", "回收站（图 / 工具页 / 模板）", false)
                        .on_click(cx.listener(|this, _, _, cx| this.open_trash(cx))),
                )
                .child(
                    // 图标而不是汉字：折叠态剩下的一列本来就窄，符号一眼认得出
                    self.side_icon("open-settings", "⚙", "界面设置 (Ctrl+,)", false)
                        .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
                )
                .child(
                    self.side_icon("topmost", "⇪", "窗口置顶 (Ctrl+T)", self.topmost)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_topmost(cx))),
                )
                .child(
                    self.side_icon("clip-query", "⧉", "查剪贴板里的编号", false)
                        .on_click(cx.listener(|this, _, _, cx| this.query_clipboard(cx))),
                );
        }
        div()
            .border_t_1()
            .border_color(theme::c(theme::SIDEBAR_SEP))
            .p_2()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                widgets::side_action("open-trash", "回收站", "图·页·模板")
                    .on_click(cx.listener(|this, _, _, cx| this.open_trash(cx))),
            )
            .child(
                widgets::side_action("open-settings", "界面设置", "Ctrl+,")
                    .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
            )
            .child(
                widgets::side_check("topmost", "窗口置顶", "Ctrl+T", self.topmost)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_topmost(cx))),
            )
            .child(
                widgets::side_action("clip-query", "查剪贴板里的编号", "")
                    .on_click(cx.listener(|this, _, _, cx| this.query_clipboard(cx))),
            )
            .child(
                div()
                    .px_2()
                    .pt_2()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::SIDEBAR_MUTED))
                    .child(format!("对照表 {} 条", this_count(&self.catalog))),
            )
    }

    /// 侧栏底部的图标按钮（折叠态用）：一个符号，不放大段文字。
    pub(crate) fn side_icon(
        &self,
        id: &'static str,
        glyph: &'static str,
        tip: &'static str,
        active: bool,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(34.))
            .h(px(30.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .cursor_pointer()
            .text_size(px(13.))
            .bg(if active {
                theme::sidebar_active()
            } else {
                gpui::transparent_black()
            })
            .text_color(theme::c(if active {
                theme::SIDEBAR_ACTIVE_FG
            } else {
                theme::SIDEBAR_MUTED
            }))
            .when(active, |d| d.font_weight(FontWeight::BOLD))
            .hover(move |s| {
                s.bg(if active {
                    theme::sidebar_active()
                } else {
                    theme::c(theme::SIDEBAR_HOVER)
                })
            })
            .tooltip(widgets::tip(tip))
            .child(glyph)
    }

    pub(crate) fn status_bar(&self) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::PANEL))
            .text_size(px(12.))
            .text_color(theme::c(theme::MUTED))
            .child(self.status.clone())
            .child(div().flex_1())
            // 版本号放在状态栏最右：跟 exe 属性里的 FileVersion 同源
            // （`CARGO_PKG_VERSION`，由 build.rs 编进 PE 资源）。
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .whitespace_nowrap()
                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
            )
            // 右侧只放「当前页用得上」的一句提示。原来那行是
            // 「✓ 有规格图 · · 只有标准件图」—— 中间的 `·` 本身是图例符号，
            // 和分隔符长得一样，读起来像漏了个字。改成带标签的短语，并按页切换。
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .whitespace_nowrap()
                    .child(self.status_hint()),
            )
    }

    /// 状态栏右侧那句提示：内容跟着当前页走，不再是一条写死的全局文案。
    pub(crate) fn status_hint(&self) -> &'static str {
        if self.active.starts_with(PAGE_PREFIX) {
            return "Ctrl+S 保存本页 · F1 快捷键";
        }
        match self.active.as_str() {
            TOOL_PARSER => "✓ 有规格图　·　仅标准件图　·　F1 快捷键",
            TOOL_CATALOG => "点编号看规格 · 拖图可裁剪 · F1 快捷键",
            TOOL_QUICKLOOK => "Ctrl+V 粘贴编号查询 · F1 快捷键",
            TOOL_COVERAGE => "点一行去挂图 · F1 快捷键",
            TOOL_TEMPLATE => "字段与列决定页面长什么样 · F1 快捷键",
            _ => "F1 快捷键",
        }
    }

    pub(crate) fn body(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        // 动态页（`page:<页名>`）在这里顺手把页面读进来：切页时不必另外触发，
        // 而且外部改了文件、再切回来也会重读。
        let content = if let Some(name) = self.active.strip_prefix(PAGE_PREFIX) {
            let name = name.to_string();
            self.page_ensure_loaded(&name);
            self.page_view(cx)
        } else {
            match self.active.as_str() {
                TOOL_PARSER => self.parser_view(cx).into_any_element(),
                TOOL_QUICKLOOK => self.quick_view(cx).into_any_element(),
                TOOL_COVERAGE => self.coverage_view(cx).into_any_element(),
                TOOL_TEMPLATE => {
                    self.template_ensure_loaded();
                    self.template_view(cx)
                }
                _ => self.catalog_view(cx).into_any_element(),
            }
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .p_3()
                    .gap_2()
                    .bg(theme::c(theme::BG))
                    .child(content),
            )
    }

    pub(crate) fn help_overlay(&self) -> impl IntoElement {
        let mut rows = div().flex().flex_col().gap_1();
        for (key, text) in HELP_SHORTCUTS {
            rows = rows.child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .w(px(140.))
                            .flex_none()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(12.))
                            .child(*key),
                    )
                    .child(div().text_size(px(12.)).child(*text)),
            );
        }
        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim(0.25))
            // 与其它弹层一致：遮罩挡住下面的鼠标，别让点击穿过去
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(560.))
                    .p_5()
                    .rounded_md()
                    .bg(theme::c(theme::PANEL))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(widgets::section_title("快捷键（F1 关闭）"))
                    .child(rows)
                    .child(widgets::hint(
                        "焦点在输入框时，方向键、空格与 Ctrl+Z 交由输入框处理。",
                    )),
            )
    }
}

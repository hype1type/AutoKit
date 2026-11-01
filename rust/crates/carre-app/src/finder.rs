//! 全库搜索面板（`Ctrl+Shift+F`）。
//!
//! 解决的是「这个词到底在哪个页面 / 哪条规格里」的问题：原来只能一个工具
//! 一个工具翻，规格更是只能开命令行 grep。现在一个框搜全库，点一条直接跳过去。
//!
//! 索引怎么建、匹配怎么做在 `carre_core::find` 里（那边能单测）；这里只管
//! 面板长什么样、键盘怎么走、点一条往哪跳。

use carre_core::find::{Hit, Index, Target};
use gpui::prelude::*;
use gpui::{
    div, point, px, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ScrollHandle, SharedString,
};

use crate::editor::Editor;
use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::tools::pages::PAGE_PREFIX;
use crate::widgets;

/// 结果最多留这么多条。再多也看不过来，渲染也白花时间。
pub const LIMIT: usize = 200;

/// 结果的分类顺序（固定，不随命中多少变）。
///
/// 「编号」永远在最前：用户多半是在找某个编号；后面按「这条是哪个字段命中的」
/// 排队 —— 名称、标准、备注、规格明细，最后是工具页里的内容。
/// 顺序写死而不是按「谁先命中谁在前」，是因为固定顺序能养出肌肉记忆：
/// 搜同一样东西，产品名称那一组永远在第二块。
const CATEGORIES: [&str; 7] = [
    "编号",
    "产品名称",
    "采用标准",
    "备注",
    "规格明细",
    "页面内容",
    "其它",
];

/// 把 `Hit::field`（`编号` / `规格·基本尺寸` / `页·表·尺寸` …）归到上面那一类。
///
/// 不直接拿 field 当标签名：规格有几十种字段名，一个字段一个标签会排出一长串。
fn category_of(field: &str) -> &'static str {
    let field = field.trim();
    if field == "编号" {
        "编号"
    } else if field == "产品名称" {
        "产品名称"
    } else if field == "采用标准" || field == "标准" {
        "采用标准"
    } else if field == "备注" {
        "备注"
    } else if field.starts_with("规格") {
        "规格明细"
    } else if field.starts_with("页") || field == "标题" {
        "页面内容"
    } else {
        "其它"
    }
}

/// 类别在 `CATEGORIES` 里的排位（「全部」标签下按它重排，编号永远在最前）。
fn category_rank(field: &str) -> usize {
    let name = category_of(field);
    CATEGORIES
        .iter()
        .position(|it| *it == name)
        .unwrap_or(CATEGORIES.len())
}

pub struct FinderState {
    pub open: bool,
    pub query: Editor,
    pub hits: Vec<Hit>,
    /// 当前选中的类别标签：`0` = 全部，`n` = `counts[n-1]` 那一类。
    pub tab: usize,
    /// 每类的条数（只留非空的，顺序固定见 `CATEGORIES`）。标签上的数字就是它。
    pub counts: Vec<(&'static str, usize)>,
    /// 当前标签下要显示哪些命中（`hits` 的下标）。
    ///
    /// 有了标签，「第几条」和「第几条命中」就不是一回事了：高亮、上下键、
    /// 回车跳转全部走这张表，别再拿 `hits` 的下标当显示位置用。
    pub visible: Vec<usize>,
    /// 当前高亮第几条（显示序；↑↓ 移动，鼠标划过也跟着变，回车跳过去）。
    pub active: usize,
    /// 索引脏了：规格重读 / 还原备份之后要重建。
    pub dirty: bool,
    /// 结果列表的滚动句柄。
    ///
    /// 200 条命中塞进 560 高的面板，早先那版只写了 `overflow_hidden` ——
    /// 多出来的**直接被裁掉**，鼠标滚轮、方向键都翻不到后面那些，
    /// 看着就像「搜出来只有十几条」。现在交给这个句柄：滚轮滚它、
    /// 方向键把它带着走（`scroll_to_item`）、右边那条自绘滚动条拖它。
    pub scroll: ScrollHandle,
    index: Option<Index>,
}

impl FinderState {
    pub fn new() -> Self {
        Self {
            open: false,
            query: Editor::new(false, "")
                .with_placeholder("搜编号 / 名称 / 标准 / 备注 / 规格 / 页面里的词"),
            hits: Vec::new(),
            tab: 0,
            counts: Vec::new(),
            visible: Vec::new(),
            active: 0,
            dirty: true,
            scroll: ScrollHandle::new(),
            index: None,
        }
    }

    /// 建索引（`force` 为真是「数据变过了，重建」）。
    ///
    /// 321 份规格分片要读盘 + 解析，几十毫秒 —— 只在打开面板时做一次，
    /// 别放进渲染循环。
    pub fn ensure_index(
        &mut self,
        catalog: &carre_core::catalog::Catalog,
        specs: &carre_core::specs::SpecBook,
        force: bool,
    ) {
        if force || self.index.is_none() {
            self.index = Some(Index::build(catalog, specs));
            self.dirty = false;
        }
    }

    /// 按当前输入重算结果。
    pub fn refresh(&mut self) {
        self.hits = match &self.index {
            Some(index) => index.query(&self.query.text, LIMIT),
            None => Vec::new(),
        };
        // 每类多少条 —— 标签上要显示，也用来判断当前标签还在不在
        self.counts = CATEGORIES
            .iter()
            .map(|name| {
                let n = self
                    .hits
                    .iter()
                    .filter(|hit| category_of(&hit.field) == *name)
                    .count();
                (*name, n)
            })
            .filter(|(_, n)| *n > 0)
            .collect();
        // 换了关键词，原来那个标签可能已经空了：退到「全部」
        if self.tab > self.counts.len() {
            self.tab = 0;
        }
        self.rebuild_visible();
        self.active = 0;
        // 换了关键词就是另一份列表：位置回到顶部，别让人盯着上一份的第 80 条
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    /// 按当前标签重算「显示哪几条」。
    fn rebuild_visible(&mut self) {
        if self.tab == 0 {
            // 「全部」也按类别排：编号 → 名称 → 标准 → 备注 → 规格 → 页面。
            // 稳定排序，所以类内还是 query 给的相关性顺序。
            self.visible = (0..self.hits.len()).collect();
            self.visible
                .sort_by_key(|&at| category_rank(&self.hits[at].field));
        } else {
            let name = self.counts[self.tab - 1].0;
            self.visible = self
                .hits
                .iter()
                .enumerate()
                .filter(|(_, hit)| category_of(&hit.field) == name)
                .map(|(at, _)| at)
                .collect();
        }
        if self.active >= self.visible.len() {
            self.active = 0;
        }
    }

    /// 切到第 `tab` 个标签（0 = 全部）。
    pub fn switch_tab(&mut self, tab: usize) {
        if tab == self.tab || tab > self.counts.len() {
            return;
        }
        self.tab = tab;
        self.rebuild_visible();
        self.active = 0;
        // 换了一份列表就回顶部：不回的话容易对着「空的第 30 行」发呆
        self.scroll.set_offset(point(px(0.), px(0.)));
    }
}

impl CarreApp {
    pub fn finder_open(&mut self, cx: &mut Context<Self>) {
        self.finder.ensure_index(&self.catalog, &self.specs, false);
        self.finder.open = true;
        self.finder.active = 0;
        if !self.finder.query.text.trim().is_empty() {
            self.finder.query.select_all();
        }
        self.finder.refresh();
        self.focus = FocusTarget::GlobalSearch;
        cx.notify();
    }

    pub fn finder_close(&mut self, cx: &mut Context<Self>) {
        self.finder.open = false;
        self.finder.hits.clear();
        self.finder.counts.clear();
        self.finder.visible.clear();
        self.finder.query.clear();
        self.focus = FocusTarget::None;
        cx.notify();
    }

    /// 点了某个类别标签。
    pub fn finder_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.finder.switch_tab(tab);
        cx.notify();
    }

    pub fn finder_move(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.finder.visible.is_empty() {
            return;
        }
        let count = self.finder.visible.len() as i32;
        let next = (self.finder.active as i32 + delta).clamp(0, count - 1);
        self.finder.active = next as usize;
        // 键盘选到列表外面去了就把列表带着走 —— 不然只能盲选，
        // 屏幕上看不出自己挑的是哪一条（这就是原来「感觉不能滚」的另一半）。
        self.finder.scroll.scroll_to_item(self.finder.active);
        cx.notify();
    }

    /// 鼠标划过某条结果：高亮跟着跳到它身上（`index` 是显示序）。
    ///
    /// 以前只有 ↑↓ 能改高亮，鼠标指哪打哪的感觉没有 —— 得先移过去再点，
    /// 移动过程中完全看不出自己会点到哪一条。这里顺手把高亮挪过去；
    /// 只有真变了才 `notify`，不然每移动一个像素都在重绘。
    pub fn finder_hover(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.finder.active == index || index >= self.finder.visible.len() {
            return;
        }
        self.finder.active = index;
        cx.notify();
    }

    /// 跳到第 `index` 条（显示序）。
    pub fn finder_goto(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(&at) = self.finder.visible.get(index) else {
            return;
        };
        let Some(hit) = self.finder.hits.get(at).cloned() else {
            return;
        };
        self.finder.open = false;
        self.finder.hits.clear();
        self.finder.counts.clear();
        self.finder.visible.clear();
        self.finder.query.clear();
        self.focus = FocusTarget::None;

        match hit.target {
            Target::Catalog(code) => {
                self.switch_tool(crate::tools::catalog::TOOL_CATALOG, cx);
                self.catalog_show(&code, cx);
                self.set_status(format!("全库搜索：{}（命中「{}」）", code, hit.field));
            }
            Target::Page { page, entry } => {
                self.switch_tool(&format!("{PAGE_PREFIX}{page}"), cx);
                self.page_ensure_loaded(&page);
                self.page_select(&entry, cx);
                self.set_status(format!("全库搜索：跳到「{page}」（命中「{}」）", hit.field));
            }
        }
        cx.notify();
    }

    /// 一个类别标签（像浏览器标签那样：名字 + 条数，选中的那个高亮）。
    ///
    /// `tab`：0 = 全部，n = `counts[n-1]` 那一类。
    fn finder_tab_chip(
        &self,
        tab: usize,
        label: String,
        count: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let picked = self.finder.tab == tab;
        div()
            .id(SharedString::from(format!("finder-tab-{tab}")))
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_0p5()
            .rounded_full()
            .cursor_pointer()
            .border_1()
            .border_color(theme::c(if picked { theme::ACCENT } else { theme::BORDER }))
            .bg(theme::c(if picked {
                theme::SELECTION_BG
            } else {
                theme::PANEL
            }))
            .hover(|s| s.bg(theme::c(theme::ROW_HOVER)))
            .child(
                div()
                    .text_size(px(11.5))
                    .when(picked, |d| d.font_weight(gpui::FontWeight::BOLD))
                    .text_color(theme::c(if picked { theme::TEXT } else { theme::MUTED }))
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::c(theme::MUTED))
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.finder_tab(tab, cx)))
    }

    pub fn finder_overlay(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let total = self.finder.hits.len();
        // 结果区能长多高跟窗口走：窗口高就多露几条，矮了早点出滚动条。
        // 上限压在面板 560 之内（标题 + 输入框 + 页脚还要占地方）。
        let area = (self.view_h * 0.5).clamp(200.0, 380.0);
        // 滚动条的长度/位置全靠布局结果算，而句柄里的尺寸是第一帧绘制时才填进去的：
        // 不补这一帧，条要等用户碰一下鼠标才肯出现。
        if self.finder.scroll.bounds().size.height <= px(0.5) {
            self.repaint_soon = true;
        }

        let input = self.finder_input(cx);
        let rows = self.finder_rows(area, cx);
        let scroller = self.finder_scroller(rows, cx);
        let tabs = self.finder_tabs(total, cx);
        let shown = self.finder.visible.len();
        let footer = self.finder_footer_text(total, shown);

        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .min_h_0()
            .child(input)
            .child(tabs)
            .child(scroller)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(footer),
            );
        // 弹层带 `occlude()`：命中路径走到它这儿就断了，根节点上那条
        // 「拖动中跟随鼠标」的监听器在弹层上收不到事件（见 `drag_moved` 的注释），
        // 所以拖这条滚动条时的移动与松手由弹层自己接。
        let mut body = body;
        if self.scroll_drag.is_some() {
            body = body
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                    this.drag_moved(
                        f32::from(ev.position.x),
                        f32::from(ev.position.y),
                        window,
                        cx,
                    );
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseUpEvent, _, cx| this.drag_finished(cx)),
                );
        }

        self.overlay_frame_max("全库搜索".to_string(), 640.0, 560.0, body)
    }

    /// 搜索框（圆角胶囊，点一下把焦点给它）。
    fn finder_input(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .h(px(30.))
            .w_full()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded(px(15.))
            .bg(theme::c(theme::PANEL))
            .overflow_hidden()
            .cursor_text()
            .child(
                self.finder
                    .query
                    .element_focused("finder-query", self.focus == FocusTarget::GlobalSearch),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.focus_editor(FocusTarget::GlobalSearch, ev.position, window, cx);
                }),
            )
    }

    /// 结果列表：空提示 / 没匹配 / 一条条结果。
    fn finder_rows(&mut self, area: f32, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        // 结果列表本身就是一个滚动容器：滚轮滚它、方向键把它带着走、右边那条拉着它走。
        // `overflow_hidden` 在前、`overflow_y_scroll` 在后 —— 前者把横向也裁掉，
        // 否则「一行摘要」不换行、长的那条会横着捅出面板。
        let mut rows = div()
            .id("finder-rows")
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            // 定高而不是「最多这么高」：切标签时结果从 45 条变 2 条，
            // 面板跟着缩一圈，弹窗会一跳一跳的。
            .h(px(area))
            .overflow_hidden()
            .overflow_y_scroll()
            .track_scroll(&self.finder.scroll);
        if self.finder.query.text.trim().is_empty() {
            rows = rows.child(widgets::hint(
                "空着就先随便打两个字：编号、产品名称、采用标准、备注、规格明细、页面内容都能搜到；\
                 空格分隔多个词表示「都要有」",
            ));
        } else if self.finder.visible.is_empty() {
            rows = rows.child(widgets::empty_block(
                "没有匹配",
                "少打几个字试试 —— 搜的是包含关系，不是整词匹配",
            ));
        }

        // 条目本身不分组：类别在上面的标签条里切。这样列表是一条直上直下的
        // 队列，↑↓ 一条一条走，不会在组标题上顿一下。
        let visible = self.finder.visible.clone();
        for (slot, &at) in visible.iter().enumerate() {
            let Some(hit) = self.finder.hits.get(at) else {
                continue;
            };
            let title = hit.title.clone();
            let field = hit.field.clone();
            let line = hit.line.clone();
            let source = match &hit.target {
                Target::Catalog(_) => "目录".to_string(),
                Target::Page { page, .. } => format!("页 · {page}"),
            };
            let active = slot == self.finder.active;
            rows = rows.child(self.finder_hit_row(slot, title, field, line, source, active, cx));
        }
        rows
    }

    /// 一条搜索结果：标题 + 来源·字段 + 摘要，划过高亮、点一下跳过去。
    fn finder_hit_row(
        &mut self,
        slot: usize,
        title: String,
        field: String,
        line: String,
        source: String,
        active: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(format!("finder-hit-{slot}")))
            .flex()
            .flex_col()
            .gap_0p5()
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .border_1()
            .when(active, |d| {
                d.bg(theme::c(theme::SELECTION_BG))
                    .border_color(theme::c(theme::ACCENT))
            })
            .when(!active, |d| d.border_color(theme::c(theme::BORDER)))
            // 鼠标划过就高亮：不用先移过去再猜自己会点到哪一条
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                this.finder_hover(slot, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_size(px(12.)).child(title))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme::c(theme::MUTED))
                            .child(format!("{source} · {field}")),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .whitespace_nowrap()
                    .child(line),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.finder_goto(slot, cx);
            }))
    }

    /// 结果区 + 右侧滚动条。
    fn finder_scroller(&mut self, rows: impl IntoElement, cx: &mut Context<Self>) -> gpui::Div {
        // 滚动条是**占地方**的兄弟节点（不进内容区、也不盖在上面）：
        // 盖在行上的话，按条的那一下会同时落到底下那一条结果上，直接跳走了。
        div().flex().w_full().min_w_0().min_h_0().child(rows).child(
            widgets::scroll_bar("finder-bar", &self.finder.scroll, true).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    let handle = this.finder.scroll.clone();
                    this.scroll_bar_press(handle, true, ev, cx);
                }),
            ),
        )
    }

    /// 类别标签条：切一下就只看这一类。第一个永远是「全部」。
    fn finder_tabs(&mut self, total: usize, cx: &mut Context<Self>) -> gpui::Div {
        let mut tabs = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0()
            .child(self.finder_tab_chip(0, "全部".to_string(), total, cx));
        let counts = self.finder.counts.clone();
        for (at, (name, count)) in counts.iter().enumerate() {
            tabs = tabs.child(self.finder_tab_chip(at + 1, (*name).to_string(), *count, cx));
        }
        tabs
    }

    /// 页脚那句话（按当前 tab 说清楚「看到几条、总共几条」）。
    fn finder_footer_text(&self, total: usize, shown: usize) -> String {
        if total == 0 {
            "Esc 关闭".to_string()
        } else if self.finder.tab == 0 {
            format!("{total} 条 · 滚轮翻页 · ↑↓ 或鼠标划选 · 回车跳过去 · Esc 关闭")
        } else {
            format!(
                "这一类 {shown} 条（共 {total} 条）· 点「全部」看所有 · ↑↓ 选 · 回车跳过去 · Esc 关闭"
            )
        }
    }
}

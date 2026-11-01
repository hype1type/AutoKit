//! 「PDF 取图」窗口：打开标准手册 PDF，翻到这个编号的页次，在页面上框图。
//!
//! ## 为什么值得单独开一个窗口
//!
//! 手册页是 A4 竖版扫描件，一行小字在目录工具那两栏里（各 500 px 宽）要缩到
//! 40% 以下才放得下 —— 根本看不清，更别说对着一根细线拖裁剪框。单独窗口能
//! 整屏铺开，缩放、翻页都不跟目录页抢地方；挂完图把窗口一关，目录那边已经
//! 是新图了。
//!
//! ## 和目录里的「裁剪」是什么关系
//!
//! 同一套语义：框出一块 → 归到某个槽位（标准件 / 技术条件 / 规格）→ 同一槽位
//! 的多块上下拼成一张图 → 写进 `specs/images/<编号>/` 并更新规格 JSON。
//! 区别只在源：那边是磁盘上的图片，这边是 PDF 现渲染出来的页面。
//!
//! ## 页码怎么对
//!
//! 手册印的页次和 PDF 页序号一般差几页（封面、目录、前言在前面），所以
//! 按 `pdf 下标 = 页次 - 1 + 偏移` 换算，偏移按文件记在 `pdf_prefs.json`。
//! 「对齐到当前页」按一下就校准这一次，以后打开同一份 PDF 自动对上。

use std::collections::BTreeMap;
use std::path::PathBuf;

use carre_core::constants::APP_TITLE;
use carre_core::pdf::{self, PdfDoc, PdfPrefs, Rendered};
use carre_core::specs::{SLOT_PART, SLOT_SPEC, SLOT_TECH};
use gpui::prelude::*;
use gpui::{
    div, px, AnyWindowHandle, Context, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, SharedString, Window,
};

use crate::image_view::{CropMark, ImagePane};
use crate::state::CarreApp;
use crate::{crop, theme, widgets};

/// 槽位顺序（下标就是颜色分组号 - 1）。
const SLOTS: [&str; 3] = [SLOT_PART, SLOT_TECH, SLOT_SPEC];

/// 渲染倍率：1 倍 = 72 DPI，2.6 倍 ≈ 187 DPI。
///
/// 这个倍率同时是**裁剪图的来源分辨率**：技术条件那类小字裁下来还要能看清，
/// 低于 2 倍就不够用了；再高则一次渲染几十兆，翻页会明显卡。
const RENDER_SCALE: f32 = 2.6;

/// 右侧面板宽度。
const PANEL_W: f32 = 226.0;

/// 一个裁剪框。坐标是**它所在那一页**的像素。
///
/// `page` 单独记着：一个标准的零件图和技术条件常常分在两页上，
/// 允许跨页框，拼图时按页取对应的位图（不用翻回去重框）。
#[derive(Clone, Copy)]
struct PdfRect {
    page: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    slot: usize,
}

/// 后台拼好的一块图：等主线程把它挂到槽位上。
pub(crate) struct ReadyPiece {
    slot: &'static str,
    path: PathBuf,
    note: String,
    size: (u32, u32),
    count: usize,
}

pub struct PdfWindow {
    code: String,
    name: String,
    /// 手册上的页次（`standard_parts.json` 里的「页次」，0 = 没录）
    page_no: i64,
    path: PathBuf,
    prefs: PdfPrefs,
    offset: i64,
    index: usize,
    doc: Option<PdfDoc>,
    pages: usize,
    loading: bool,
    /// 已经处理过的页（渲染成功或失败都算，避免每帧重试）
    rendered: Option<usize>,
    rendering: Option<usize>,
    request: u64,
    attaching: bool,
    pane: ImagePane,
    rects: Vec<PdfRect>,
    /// 当前槽位（下标进 `SLOTS`）
    slot: usize,
    status: String,
    error: Option<String>,
    title: String,
    focus: FocusHandle,
    main: Option<gpui::WeakEntity<CarreApp>>,
    handle: Option<AnyWindowHandle>,
    dpi: f32,
    /// 是否保持「整页放进窗口」（换了页 / 窗口尺寸变了都重新算）
    fit_page: bool,
    /// 上次算适应时的画布尺寸：只在尺寸真的变了才重算，不然每帧都在改 zoom
    fitted_view: (f32, f32),
}

mod attach;
mod drag;
mod loading;
mod ui;

impl PdfWindow {
    pub fn new(
        code: String,
        name: String,
        page_no: i64,
        path: PathBuf,
        prefs: PdfPrefs,
        main: Option<gpui::WeakEntity<CarreApp>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let offset = prefs.offset_for(&path);
        let mut pane = ImagePane::new();
        // 滚轮 = 上下翻页（PDF 一页常常比窗口高，翻不动最难受）；
        // 缩放交给工具栏的 ＋/－ 和 Ctrl + 滚轮。
        pane.wheel_zoom = true;
        pane.wheel_pan = true;
        Self {
            code,
            name,
            page_no,
            path,
            prefs,
            offset,
            index: 0,
            doc: None,
            pages: 0,
            loading: false,
            rendered: None,
            rendering: None,
            request: 0,
            attaching: false,
            pane,
            rects: Vec::new(),
            slot: 0,
            status: "正在打开 PDF…".to_string(),
            error: None,
            title: String::new(),
            focus: cx.focus_handle(),
            main,
            handle: None,
            dpi: 1.0,
            fit_page: true,
            fitted_view: (0.0, 0.0),
        }
    }

    // ------------------------------------------------------------------
    // 打开 / 渲染
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 裁剪框
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 生成并挂图
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 换文件 / 关闭
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 键盘
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 布局
    // ------------------------------------------------------------------
}

// ----------------------------------------------------------------------
// 后台拼图
// ----------------------------------------------------------------------

/// 把框出来的区域从各自那一页上裁下来，按槽位拼成一张张图，写到临时文件。
///
/// 放在后台线程：一次可能要渲染两三页（每页几十毫秒到几百毫秒），
/// 在主线程做的话整个窗口会「点一下卡一下」。
fn build_pieces(doc: &PdfDoc, code: &str, rects: &[PdfRect]) -> Result<Vec<ReadyPiece>, String> {
    let mut rasters: BTreeMap<usize, image::RgbaImage> = BTreeMap::new();
    let mut out: Vec<ReadyPiece> = Vec::new();
    for (slot_index, slot) in SLOTS.iter().enumerate() {
        let mine: Vec<&PdfRect> = rects
            .iter()
            .filter(|rect| rect.slot == slot_index)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let mut pieces = Vec::new();
        for rect in &mine {
            if let std::collections::btree_map::Entry::Vacant(slot) = rasters.entry(rect.page) {
                let rendered = doc.render(rect.page, RENDER_SCALE)?;
                slot.insert(rendered.image);
            }
            let raster = &rasters[&rect.page];
            pieces.push(crop::piece(raster, rect.x, rect.y, rect.w, rect.h));
        }
        let merged = crop::stitch(pieces);
        let (w, h) = merged.dimensions();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "carre-pdfcrop-{}-{}-{stamp}.png",
            code,
            std::process::id()
        ));
        merged
            .save_with_format(&path, image::ImageFormat::Png)
            .map_err(|err| format!("写临时文件失败：{err}"))?;
        let pages: Vec<usize> = {
            let mut seen: Vec<usize> = mine.iter().map(|rect| rect.page + 1).collect();
            seen.sort_unstable();
            seen.dedup();
            seen
        };
        out.push(ReadyPiece {
            slot,
            path,
            size: (w, h),
            count: mine.len(),
            note: format!(
                "PDF 裁剪（{} 块 · P{}）",
                mine.len(),
                pages
                    .iter()
                    .map(|page| page.to_string())
                    .collect::<Vec<_>>()
                    .join("/")
            ),
        });
    }
    Ok(out)
}

/// 后台算完 → 交给主线程；`App` 正被模态框占着就等一会儿再试，绝不 panic。
///
/// 这是 [`crate::tick::run`] 的「带重试」版本：只在一拍拿不到 `App` 时才会循环，
/// 真出错（窗口关了 / 实体没了）直接收摊。
async fn deliver<T: 'static>(
    window: AnyWindowHandle,
    weak: &gpui::WeakEntity<T>,
    cx: &mut gpui::AsyncApp,
    mut apply: impl FnMut(&mut T, &mut gpui::Context<T>),
) {
    loop {
        match crate::tick::run(window, weak, cx, |this, cx| apply(this, cx)) {
            crate::tick::Tick::Done(()) => return,
            crate::tick::Tick::Busy => {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(40))
                    .await;
            }
            crate::tick::Tick::Gone => return,
        }
    }
}

fn tool_gap() -> gpui::Div {
    div().w(px(1.)).h(px(14.)).bg(theme::c(theme::BORDER))
}

/// PDF 窗口渲染拆出来的三块：状态推进、画布、状态栏。
impl PdfWindow {}

impl Render for PdfWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_state(window, cx);

        let canvas = self.canvas_area(cx);
        let status = self.status_bar();
        let root = div()
            .id("pdf-window")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::c(theme::BG))
            .text_color(theme::c(theme::TEXT))
            .font_family(theme::FONT_UI)
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event, window, cx| this.on_key(event, window, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_drag(cx)),
            )
            .child(self.header(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(canvas)
                    .child(self.panel(cx)),
            )
            .child(status);

        // 拖动到画布外时也要跟手：只在拖动期间挂窗口级的移动监听
        // （常驻会挡住右侧面板里的按钮点击）
        if self.pane.pan_drag.is_some() || self.pane.crop_drag.is_some() {
            root.on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.drag_move(f32::from(ev.position.x), f32::from(ev.position.y)) {
                    cx.notify();
                }
            }))
        } else {
            root
        }
    }
}

impl PdfWindow {}

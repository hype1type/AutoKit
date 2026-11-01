//! 「标准件目录」工具：左边对照表，右边手册原图（两栏：标准件 | 技术条件/规格）。

use carre_core::audit::{Fix, Issue};
use carre_core::catalog::Catalog;
use carre_core::parser::{normalize_code, parse_code};
use carre_core::specs::{part_image_path, SpecBook, TrashItem, SLOT_PART, SLOT_SPEC, SLOT_TECH};
use carre_core::standards;
use gpui::prelude::*;
use gpui::{
    canvas, div, px, Bounds, Context, Corners, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, ScrollHandle, ScrollWheelEvent, SharedString, Window,
};

use crate::editor::Editor;
use crate::image_view::ImagePane;
use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::widgets;

/// 工具栏分组之间的竖线（本文件内多处使用，起个短名字）。
fn tool_sep() -> gpui::Div {
    widgets::tool_sep()
}

/// 字节数说人话：`820 KB` / `12.4 MB`。
pub(crate) fn bytes_text(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{kb:.0} KB")
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// 预览画布的一帧快照：`canvas` 的两个闭包都拿不到 `self`。
///
/// 缩放 / 平移**不拷值**，而是共享 `Rc<Cell<PreviewView>>`：拷值版本实测会
/// 画上一帧的状态（点放大后读数变了、图没动）。
fn thumb_cell(
    id: SharedString,
    thumb: Option<crate::image_view::Thumb>,
    size: f32,
    clickable: bool,
) -> gpui::Stateful<gpui::Div> {
    let painted = thumb.map(|thumb| {
        let (tw, th) = (thumb.w.max(1) as f32, thumb.h.max(1) as f32);
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                // 等比缩放，居中留白：扫描件是竖长条，直接拉伸会把表格压扁
                let scale = (bw / tw).min(bh / th);
                let (dw, dh) = (tw * scale, th * scale);
                let dest = Bounds::new(
                    gpui::point(
                        px(f32::from(bounds.origin.x) + (bw - dw) / 2.0),
                        px(f32::from(bounds.origin.y) + (bh - dh) / 2.0),
                    ),
                    gpui::size(px(dw), px(dh)),
                );
                let _ = window.paint_image(dest, Corners::default(), thumb.image.clone(), 0, false);
            },
        )
        // 画布本身不会撑开：不给 size_full，它在 flex 里就是 0×0（图什么都画不出来）
        .size_full()
    });
    let cell = div()
        .id(id)
        .w(px(size))
        .h(px(size))
        .flex_none()
        .rounded_sm()
        .overflow_hidden()
        .border_1()
        .border_color(theme::c(theme::BORDER))
        .bg(theme::c(theme::SHEET_BG))
        .children(painted);
    if clickable {
        cell.cursor_pointer()
            .hover(|style| style.border_color(theme::c(theme::ACCENT)))
    } else {
        cell
    }
}

pub const TOOL_CATALOG: &str = "catalog";
/// 「挂图进度」看板：目录里哪些编号还没挂图、挂了哪几个槽位。
pub const TOOL_COVERAGE: &str = "coverage";
pub const PART_ROTATION: u32 = 90;

/// 选型夹里的一条。
///
/// 光有编号不够用：车间报料要的是**完整型号** ——
/// 编号（`Q324`）+ 尺寸规格（`1016`）+ 机械性能（`T13`）+ 表面处理（`F61`），
/// 拼起来才是 `Q3241016T13F61`。这三段是可选的，没填就只报编号。
///
/// 为什么用 `Editor` 而不是 `String`：这三格要能直接打字（带光标、能粘），
/// 用普通文本框做不到，而 gpui 没有现成的输入控件。
#[derive(Clone)]
pub struct Pick {
    /// 目录编号（`Q324` / `YQ324`）
    pub code: String,
    /// 尺寸规格代号：`1016` = M10×16、`0510` = M5×10
    pub size: Editor,
    /// 机械性能 / 材料代号，以 T 打头：`T13`
    pub material: Editor,
    /// 表面处理代号，以 F 打头：`F61`
    pub surface: Editor,
}

/// 选型夹一条里的三个代号格（渲染时按字段取）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickField {
    Size,
    Material,
    Surface,
}

pub struct CatalogState {
    pub search: Editor,
    pub rows: Vec<String>,
    /// 列表行的显示数据（编号 / 名称 / 图片标记）：搜索或重读规格时重建一次。
    /// 以前是每帧现查 `standards::sources_for` + 克隆名称 —— 321 行 × 每帧，
    /// 滚图时白烧一大半 CPU。
    pub row_items: std::rc::Rc<Vec<CatalogRow>>,
    pub selected: Option<String>,
    pub active_code: Option<String>,
    pub info: Vec<(String, String)>,
    pub note: String,
    pub loaded: bool,
    pub left: ImagePane,
    pub right: ImagePane,
    pub right_slot: String,
    pub active_pane: usize,
    /// 「导入图片」确认窗
    pub pending: Option<PendingImage>,
    /// 平移缓动是否正在跑（同一时刻只跑一个循环）
    pub pan_animating: bool,
    /// 「标准件图片 / 技术条件·规格」两栏的宽度比例（左栏占比）。
    /// 拖分隔条、或在「设置」里点，都改这里；松手即写回 config.json（ui.catalog_split）。
    pub split: f32,
    /// 拖分隔条时的起点：(按下时的鼠标 x, 起始比例, 当时两栏总宽)
    pub split_drag: Option<(f32, f32, f32)>,
    /// 左侧列表的滚动句柄：跳转（右键 / 同页兄弟 / 剪贴板）时把选中行滚进视野
    pub list_scroll: ScrollHandle,
    /// 类别筛选（编号第 2 个字符，如 `Q320` → `3`）；`None` = 全部
    pub category: Option<String>,
    /// 只看三个槽位一张图都还没挂的条目（配合挂图进度用）
    pub only_missing: bool,
    /// 选型夹：勾中的件（按加入顺序）。**只在内存里**，退出即清空 ——
    /// 选型是「这一会儿要比对 / 报出去的几个件」，不是配置，不该落盘。
    pub picks: Vec<Pick>,
    /// 选型夹占左栏的高度比例（设置里调，0.10~0.60，记在 config.json）。
    pub pick_ratio: f32,
    /// 选型夹里「哪一格的候选列表正打开着」：(第几条, 哪一格)。
    ///
    /// 用显式状态而不是「有焦点就摊开」：单元格是在**按下**时拿到焦点的，
    /// 候选列表如果在那一刻就画出来，同一次点击的**抬起**会正好落在第一行
    /// 候选上 —— 点一下就把 `05` 填进去了，用户根本没选。
    pub pick_menu: Option<(usize, PickField)>,
    /// 裁剪模式（`Some` = 正在裁）
    pub crop: Option<CropState>,
    /// 「移除」确认窗：(编号, 槽位)
    pub confirm_remove: Option<(String, String)>,
    /// 「挂图进度」看板的筛选方式：0 全部 / 1 一张都没挂 / 2 缺规格 / 3 缺技术条件
    pub coverage_mode: usize,
    /// 看板缓存：按组分好的编号 + 有效覆盖统计（换筛选或重读规格时重算）
    pub coverage_cache: Option<std::rc::Rc<CoverageSnapshot>>,
    /// 缓存对应的筛选方式（换了就要重算）
    pub coverage_mode_cache: usize,
    /// 分组模式：看板上点编号是「勾选」而不是「跳转」
    pub group_mode: bool,
    /// 分组模式下勾中的编号
    pub group_pick: std::collections::BTreeSet<String>,
    /// 「编辑目录条目」弹窗
    pub edit: Option<EditEntry>,
    /// 「组内去重」待确认清单（把内容完全相同的副本挪进回收站）
    pub dedupe: Option<DedupePlan>,
    /// 「历史编辑记录」弹窗（挂图 / 裁剪 / 移除的流水，可回滚）
    pub history: Option<ImageHistoryView>,
    /// 「看大图」弹层（从历史 / 回收站的缩略图点开）
    pub preview: Option<ImagePreview>,
    /// 「回收站」弹窗：`None` 时不显示。
    ///
    /// 侧栏那一个入口管全部「删掉的东西」—— 图、工具页、模板分三个 tab，
    /// 免得用户在三个页面里各找各的回收站。
    pub trash: Option<TrashView>,
    /// 「数据体检」弹窗：检查「借不到 / 文件丢了」这类静默问题。
    pub audit: Option<Vec<Issue>>,
}

/// 回收站里的分类（= 功能）：四样东西的「删」各有各的去处，但入口是一个。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrashTab {
    /// 目录里「移除」/ 去重挪走的图
    Images,
    /// 删掉的工具页（含它的图片目录）
    Pages,
    /// 删掉的数据模板
    Templates,
    /// 删掉的单条数据（工具页里的条目）
    Entries,
}

/// 回收站的当前内容：四个 tab 的清单一次读齐（都很小，省得切一次读一次）。
pub struct TrashView {
    pub tab: TrashTab,
    pub images: Vec<TrashItem>,
    pub pages: Vec<carre_core::trash::FileItem>,
    pub templates: Vec<carre_core::trash::FileItem>,
    pub entries: Vec<carre_core::trash::FileItem>,
}

/// 历史弹窗的内容：只看某个编号，还是看全部。
pub struct ImageHistoryView {
    /// 只看这个编号（空 = 全部）
    pub code: String,
    /// (在 `history::load()` 里的下标, 记录) —— 回滚要按下标定位
    pub rows: Vec<(usize, carre_core::history::ImageEdit)>,
}

mod attach;
mod coverage;
mod crop;
mod detail;
mod group;
mod history;
mod list;
mod overlays;
mod pane;
mod pick;
mod preview;
mod state;

use preview::ImagePreview;

#[derive(Clone)]
pub struct DedupePlan {
    /// 组键（`P38` / 手动键）
    pub group: String,
    pub items: Vec<DedupeItem>,
}

#[derive(Clone)]
pub struct DedupeItem {
    pub code: String,
    pub slot: String,
    /// 要挪走的文件名
    pub name: String,
    /// 挪走之后借用谁的那一份
    pub source: String,
}

/// 编辑目录条目的弹窗状态（代号是主键，只读）。
pub struct EditEntry {
    pub code: String,
    pub name: Editor,
    pub standard: Editor,
    pub page: Editor,
    pub remark: Editor,
}

/// 裁剪框（图像坐标）＋它归到哪一组、来自哪张图。
#[derive(Debug, Clone, Copy)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 组号（从 1 起）：同组的多块区域会**上下拼成一张图**。
    pub group: usize,
    /// 来自 `CropState::sources` 里的哪一张图（下标）。
    ///
    /// 技术条件与规格常常是两张**不同的**扫描件（各自方向、各自分辨率），
    /// 坐标只在「自己那张图」上有意义。所以每块都记着出处：
    /// 画框时只画在当前显示的那张图上，生成时也从各自那张图里裁 ——
    /// 以前只有一份坐标、跟着右栏走，切到规格之后技术条件框的位置就直接
    /// 盖到规格图上了，裁出来的东西自然全错。
    pub src: usize,
}

/// 裁剪里用到的源图（一张扫描件一条）。
#[derive(Debug, Clone)]
pub struct CropSource {
    pub path: std::path::PathBuf,
    /// 界面上叫什么（`Q126 · 规格`）
    pub label: String,
    /// 它对应的槽位（切栏时用）
    pub slot: String,
    /// 哪一栏（0 = 标准件，1 = 右栏）
    pub pane: usize,
    /// 登记时视图上的旋转角度：裁剪要按同一个角度取图，否则框和内容错位
    pub rotate: u32,
}

/// 裁剪模式状态。
///
/// 手册一页常常「上半页是技术条件、下半页是规格表」，一次裁好几块再分别
/// 指到两个槽位，比来回挂图快得多。组号就是为了这件事：画 3 块都归组 1
/// （拼成技术条件），再画 2 块归组 2（拼成规格）。
///
/// 一个裁剪会话里可以同时裁**好几张图**（技术条件图 + 规格图）：
/// 每块区域记着自己出处（`CropRect::src`），切栏不会串。
#[derive(Clone)]
pub struct CropState {
    /// 从哪个编号的图上裁的；换编号就作废（免得把 A 的图挂到 B 身上）
    pub code: String,
    pub rects: Vec<CropRect>,
    /// 新画的区域归到这一组
    pub group: usize,
    /// 组号 → 目标槽位（下标 = 组号 - 1）
    pub slots: Vec<String>,
    /// 这个会话里用到的源图
    pub sources: Vec<CropSource>,
}

/// 挂图进度看板的一屏数据：按页分好的组 + 统计。
pub struct CoverageSnapshot {
    pub groups: Vec<PageGroup>,
    pub coverage: carre_core::specs::Coverage,
}

/// 一个组：组里编号共用一套图与表（默认按页次分组，可手动合并/拆开）。
#[derive(Clone)]
pub struct PageGroup {
    /// 组键：自动分组是 `P29`，手动并组是 `P29-2`，单拆出去的是编号本身
    pub key: String,
    pub page: i64,
    /// 组里有没有手动指定的成员（界面上标「手动」）
    pub manual: bool,
    pub codes: Vec<String>,
    /// 组内第一个挂了图的编号（界面写「图来自 X」）
    pub source: Option<String>,
    /// 组内三张图各来自谁
    pub slots: [bool; 3],
}

/// 列表里一行要用的全部数据。
pub struct CatalogRow {
    pub code: String,
    pub name: String,
    /// "" / "·"（只有标准件图）/ "✓"（有规格图）
    pub mark: &'static str,
}

/// 待确认的挂图动作：源文件已选好，等用户改文件名 / 页次 / 说明。
pub struct PendingImage {
    pub code: String,
    pub slot: String,
    pub source: std::path::PathBuf,
    /// 源文件是粘贴时临时落盘的，确认或取消后要删掉
    pub temp: bool,
    pub name: Editor,
    pub page: Editor,
    pub note: Editor,
}

impl CarreApp {
    // ------------------------------------------------------------------
    // 界面
    // ------------------------------------------------------------------
    pub fn catalog_view(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        // 第一次进来：装整张表，并**顺手重建行数据**（只装 rows 不建 row_items，
        // 列表就是空的 —— 必须点一下搜索框的 ✕ 才看得见，这一按正是补了 row_items）。
        if self.catalog_tool.ensure_loaded(&self.catalog, &self.specs) {
            self.rebuild_row_items();
        }

        let search_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::c(theme::MUTED))
                    .child("搜索"),
            )
            .child(
                div()
                    .w(px(280.))
                    .h(px(28.))
                    .border_1()
                    .border_color(theme::c(theme::BORDER))
                    .rounded_sm()
                    .bg(theme::c(theme::PANEL))
                    .overflow_hidden()
                    .cursor_text()
                    .child(self.catalog_tool.search.element_focused(
                        "catalog-search",
                        self.focus == FocusTarget::CatalogSearch,
                    ))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                            this.focus_editor(FocusTarget::CatalogSearch, ev.position, window, cx);
                        }),
                    ),
            )
            .child(
                widgets::tool("catalog-clear", "✕").on_click(cx.listener(|this, _, _, cx| {
                    this.catalog_tool.search.clear();
                    this.catalog_apply_search(cx);
                })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .whitespace_nowrap()
                    .child(format!(
                        "{} 条 · 空格分隔多个关键词 · Ctrl+F 聚焦",
                        self.catalog_tool.rows.len()
                    )),
            );

        let filter_row = self.catalog_filters(cx);
        let list = self.catalog_list(cx);
        let right = self.catalog_detail(cx);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(search_row)
            .child(filter_row)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(list)
                    .child(right),
            )
    }

    // ------------------------------------------------------------------
    // PDF 取图（独立窗口）
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 手动分组（写回 carre/data/page_groups.json）
    // ------------------------------------------------------------------
}
/// 一张图上多块区域直接合成一张（测试与老调用点用；内部就是裁 + 拼）。
#[cfg(test)]
fn merge_crops(src: &image::RgbaImage, rects: &[CropRect]) -> image::RgbaImage {
    crate::crop::stitch(
        rects
            .iter()
            .map(|rect| crate::crop::piece(src, rect.x, rect.y, rect.w, rect.h))
            .collect(),
    )
}

/// 编号的类别 = 第 2 个字符（`Q320` → `3`）。认不出来时返回空串。
pub fn category_of(code: &str) -> String {
    let mut chars = code.chars();
    chars.next();
    chars
        .next()
        .map(|c| c.to_string())
        .unwrap_or_default()
        .to_uppercase()
}

/// 剪贴板里如果是一串文件路径（资源管理器「复制」或「复制文件地址」），
/// 挑出第一个真的存在的图片文件当源文件。
///
/// 数据页的图片块「＋ 粘贴」也用它：那边同样要认「复制的是文件」这种情况。
pub(crate) fn clipboard_file_path(cx: &mut Context<CarreApp>) -> Option<std::path::PathBuf> {
    const EXT: &[&str] = &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"];
    let text = cx.read_from_clipboard()?.text()?;
    for line in text.lines() {
        let raw = line.trim().trim_matches('"');
        if raw.is_empty() {
            continue;
        }
        let path = std::path::PathBuf::from(raw);
        let is_image = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| EXT.contains(&ext.to_ascii_lowercase().as_str()))
            .unwrap_or(false);
        if is_image && path.is_file() {
            return Some(path);
        }
    }
    None
}

/// 选型夹里的小标签（`规格` / `T` / `F`）。
/// 从一件的规格数据里取「规格代号」候选（顺带取螺纹规格当说明）。
///
/// 规格表里 `行键` 为真的那一列就是代号列；没有这个标记时退回 `行键列` 字段。
/// 取不到就返回空 —— 没有规格表的件（大多数手工录的）本来就没有可选值。
fn size_options_of(spec: &serde_json::Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let Some(tables) = spec.get("表").and_then(|v| v.as_array()) else {
        return out;
    };
    for table in tables {
        let Some(rows) = table.get("行").and_then(|v| v.as_array()) else {
            continue;
        };
        let key = table
            .get("行键列")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| {
                table.get("列").and_then(|v| v.as_array()).and_then(|cols| {
                    cols.iter()
                        .find(|c| c.get("行键").and_then(|v| v.as_bool()) == Some(true))
                        .and_then(|c| c.get("键").and_then(|v| v.as_str()))
                        .map(str::to_string)
                })
            });
        let Some(key) = key else {
            continue;
        };
        for row in rows {
            let Some(value) = row.get(&key).and_then(|v| v.as_str()) else {
                continue;
            };
            let value = value.trim();
            if value.is_empty() || out.iter().any(|(seen, _)| seen == value) {
                continue;
            }
            // 说明取「螺纹规格」（M5 / M8 …），没这一列就空着
            let note = row
                .get("D")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            out.push((value.to_string(), note));
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

fn pick_label(text: &str) -> gpui::Div {
    div()
        .flex_none()
        .text_size(px(9.))
        .text_color(theme::c(theme::MUTED))
        .child(text.to_string())
}

/// 一栏画布要画的东西（`pane_canvas` 的参数打包：7 个散参数读起来太费劲）。
pub(crate) struct PaneCanvas {
    index: usize,
    element: gpui::Stateful<gpui::Div>,
    badges: Vec<gpui::AnyElement>,
    has_image: bool,
    active: bool,
    cropping: bool,
    panning: bool,
}

/// 一栏的标题行：左侧竖色条 + 栏名 + 右端动作。
///
/// 当前栏用一条竖色条标出来（比「▶」这种字符更稳，也不占字宽）。
fn pane_header(label: &str, active: bool, trailing: Option<gpui::Div>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .h(px(20.))
        .child(
            div()
                .w(px(3.))
                .h(px(13.))
                .rounded_full()
                .bg(theme::c(if active { theme::ACCENT } else { theme::BORDER })),
        )
        .child(
            div()
                .px_0p5()
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(theme::c(if active { theme::ACCENT } else { theme::TEXT }))
                .child(label.to_string()),
        )
        .child(div().flex_1())
        .children(trailing)
}

/// 一栏底部的状态行：坐标读数 + 一句提示。
fn pane_status_line(readout: String, note: String, has_image: bool) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(11.))
        .text_color(theme::c(theme::MUTED))
        .child(
            div()
                .flex_none()
                .font_family(theme::FONT_MONO)
                .text_color(theme::c(if has_image {
                    theme::MUTED
                } else {
                    theme::HINT_TEXT
                }))
                .child(readout),
        )
        .child(div().flex_1())
        // 提示文字可能是「把图片放到 … 下」这种长句：必须限宽 + 裁掉溢出，
        // 否则它会横着压到旁边那一栏的状态行上。
        .child(
            div()
                .min_w_0()
                .flex_shrink()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                // 有图、又没别的话要说时，这里顺便提一句滚轮怎么用 ——
                // 放在每栏自己的脚注上，不跟工具栏抢宽度（窄窗口先把它裁掉）。
                // 只写缩放：单独滚轮＝平移是「一滚就知道」的，写全了反而被裁。
                .child(if note.is_empty() && has_image {
                    "Ctrl+滚轮＝缩放".to_string()
                } else {
                    note
                }),
        )
}

/// 「挂图进度」页顶上那四张统计卡。
fn coverage_stats(cov: &carre_core::specs::Coverage) -> gpui::Div {
    let card = |label: &str, have: usize, total: usize| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_0p5()
            .px_3()
            .py_2()
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .rounded_md()
            .bg(theme::c(theme::PANEL))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::c(theme::MUTED))
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::c(theme::ACCENT))
                    .child(format!("{have} / {total}")),
            )
            .child(
                // 完成度条：纯色块拼出来的进度条（gpui 0.2 没有现成的 meter）
                div()
                    .h(px(4.))
                    .w_full()
                    .rounded_sm()
                    .bg(theme::c(theme::BORDER))
                    .child(
                        div()
                            .h_full()
                            .rounded_sm()
                            .bg(theme::c(theme::ACCENT))
                            .w(px(if total == 0 {
                                0.
                            } else {
                                260. * have as f32 / total as f32
                            })),
                    ),
            )
    };
    div()
        .flex()
        .gap_2()
        .child(card("标准件图", cov.part, cov.total))
        .child(card("规格图", cov.spec, cov.total))
        .child(card("技术条件图", cov.tech, cov.total))
        .child(card("至少挂了一张", cov.any, cov.total))
}

/// 挂图进度页那段说明（分组规则 + 怎么去重）。
const COVERAGE_NOTE: &str = "同一页的几个编号默认算一组（组内共用一套图与表）：\
     给组里任意一个编号挂上图、裁好图，整组立刻读同一份\
     （「组共用来源」记在 carre/data/page_groups.json，可改）。\
     分组也可以手动改：点「分组」跨页并组、拆开或恢复自动。\
     组里多出来的、内容完全相同的副本，用卡片右边的「去重…」清进回收站。\
     点编号跳到目录看原图。";

#[cfg(test)]
mod tests {
    use super::*;
    // 拼接实现搬去 crate::crop 了（PDF 窗口也用同一份），测试里要显式引进来
    use crate::crop::{stitch, STITCH_GAP};
    use carre_core::storage::{SPLIT_DEFAULT, SPLIT_MAX, SPLIT_MIN};

    fn loaded() -> (CatalogState, Catalog) {
        (CatalogState::new(), Catalog::load_default())
    }

    /// 选型夹的「规格」候选：读规格表的行键列（`Q324` 那种 `05/M5` 的形状）。
    #[test]
    fn size_options_come_from_spec_table() {
        let spec: serde_json::Value = serde_json::from_str(
            r#"{"表":[{"键":"尺寸","行键列":"规格代号",
                 "列":[{"键":"规格代号","行键":true},{"键":"D"}],
                 "行":[{"规格代号":"05","D":"M5"},
                        {"规格代号":"06","D":"M6"},
                        {"规格代号":"06","D":"M6"}]}]}"#,
        )
        .unwrap();
        let rows = size_options_of(&spec);
        assert_eq!(rows.len(), 2, "重复的代号只要一条：{rows:?}");
        assert_eq!(rows[0], ("05".to_string(), "M5".to_string()));
        assert_eq!(rows[1], ("06".to_string(), "M6".to_string()));

        // 没有表的件（大多数手工录的）没有候选，界面就不摊下拉
        let bare: serde_json::Value = serde_json::from_str(r#"{"表":[]}"#).unwrap();
        assert!(size_options_of(&bare).is_empty());
    }

    /// 选型夹的「完整型号」：编号 + 规格 + T + F 按顺序拼，空的不留痕。
    #[test]
    fn pick_model_is_code_plus_three_codes() {
        let mut pick = Pick::new(" q324 ");
        assert_eq!(pick.code, "Q324");
        assert!(pick.bare(), "刚加进来只有编号");
        assert_eq!(pick.model(), "Q324");

        pick.size.set_text("1016");
        pick.material.set_text("T13");
        pick.surface.set_text("F61");
        assert!(!pick.bare());
        assert_eq!(pick.model(), "Q3241016T13F61");

        // 只填规格（最常见的「先报个长度」）
        pick.material.set_text("");
        pick.surface.set_text("");
        assert_eq!(pick.model(), "Q3241016");
    }

    /// 同页那一排按钮传进来的是**目录编号本身**（`Q120`），
    /// 以前一律走「完整编号 → 品种代号」，`Q120` 没有尺寸规格代号被判错误，
    /// 于是点哪颗都没反应。
    #[test]
    fn jump_accepts_bare_catalog_codes() {
        let (tool, catalog) = loaded();
        let Some(code) = catalog.codes().next().cloned() else {
            return; // 没数据目录就跳过（CI 上没有 carre/data）
        };
        assert_eq!(tool.resolve_code(&catalog, &code), Some(code.clone()));
        assert_eq!(
            tool.resolve_code(&catalog, &code.to_lowercase()),
            Some(code),
            "小写也要认（复制粘贴来的编号大小写随机）"
        );
    }

    #[test]
    fn jump_resolves_full_codes_to_a_catalog_entry() {
        let (tool, catalog) = loaded();
        if catalog.get("Q320").is_none() {
            return;
        }
        assert_eq!(
            tool.resolve_code(&catalog, "Q32012T13F61"),
            Some("Q320".to_string())
        );
        assert_eq!(
            tool.resolve_code(&catalog, "Q32012"),
            Some("Q320".to_string())
        );
    }

    #[test]
    fn list_rows_load_without_touching_the_search_box() {
        let (mut tool, catalog) = loaded();
        let book = carre_core::specs::SpecBook::load_default();
        // 首次进入目录要自己把行数据装好（以前只有 rows，列表是空的，
        // 必须点一下搜索框的 ✕ 才看得见）
        assert!(tool.ensure_loaded(&catalog, &book));
        assert!(!tool.ensure_loaded(&catalog, &book), "第二次不该重装");
        assert_eq!(tool.rows.len(), catalog.len());
    }

    #[test]
    fn crop_groups_merge_to_one_picture() {
        // 4×4 的白底，左上 2×2 涂红：按两块 2×2 裁下来拼，中间能有白缝
        let mut src = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
        for y in 0..2 {
            for x in 0..2 {
                src.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
            }
        }
        let rects = [
            CropRect {
                x: 0.0,
                y: 0.0,
                w: 2.0,
                h: 2.0,
                group: 1,
                src: 0,
            },
            CropRect {
                x: 2.0,
                y: 2.0,
                w: 2.0,
                h: 2.0,
                group: 1,
                src: 0,
            },
        ];
        let merged = merge_crops(&src, &rects);
        assert_eq!(merged.width(), 2, "宽度取最宽的那块");
        assert_eq!(
            merged.height(),
            2 + crate::crop::STITCH_GAP + 2,
            "两块 + 一条白缝"
        );
        assert_eq!(merged.get_pixel(0, 0)[0], 255, "第一块的红还在");
        assert_eq!(merged.get_pixel(0, 1)[0], 255);
        assert_eq!(
            merged.get_pixel(0, 2),
            &image::Rgba([255, 255, 255, 255]),
            "中间那条缝是白的"
        );
        assert_eq!(merged.get_pixel(0, 4), &image::Rgba([255, 255, 255, 255]));
    }

    #[test]
    fn crop_groups_scale_down_when_too_tall() {
        // 1000 高的三块拼起来 3012，超过上限时要缩到 MAX_STITCH_H
        let src = image::RgbaImage::from_pixel(50, 1000, image::Rgba([0, 0, 0, 255]));
        let rects: Vec<CropRect> = (0..3)
            .map(|i| CropRect {
                x: 0.0,
                y: (i * 300) as f32,
                w: 50.0,
                h: 1000.0,
                group: 1,
                src: 0,
            })
            .collect();
        let merged = merge_crops(&src, &rects);
        assert!(merged.height() <= crate::crop::MAX_STITCH_H);
        assert!(merged.width() >= 1);
    }

    fn source(path: &str, slot: &str, pane: usize) -> CropSource {
        CropSource {
            path: std::path::PathBuf::from(path),
            label: format!("Q126 · {slot}"),
            slot: slot.to_string(),
            pane,
            rotate: 0,
        }
    }

    /// 「技术条件的框跑到规格图上」的正面用例：两块框来自两张不同的图，
    /// 各自只在**自己那张图**上显示，生成时也从各自那张图里裁。
    #[test]
    fn crop_rects_remember_which_image_they_came_from() {
        let tech = source("tech.png", SLOT_TECH, 1);
        let mut crop = CropState::new("Q126".to_string(), SLOT_TECH.to_string(), tech.clone());
        let tech_index = crop.source_index(tech);
        let spec_index = crop.source_index(source("spec.png", SLOT_SPEC, 1));
        crop.rects.push(CropRect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            group: 1,
            src: tech_index,
        });
        crop.rects.push(CropRect {
            x: 0.0,
            y: 0.0,
            w: 20.0,
            h: 20.0,
            group: 2,
            src: spec_index,
        });
        assert_eq!(crop.count_on(tech_index), 1, "技术条件图上只有它自己那一块");
        assert_eq!(crop.count_on(spec_index), 1);
        assert_eq!(crop.marks_on(tech_index).len(), 1);
        assert_eq!(crop.marks_on(spec_index)[0].0, 1, "下标要指向真实那块");
        assert_eq!(crop.sources[spec_index].slot, SLOT_SPEC);
        // 两张图各一组：组 2 只在规格图上，组 1 只在技术条件图上
        assert!(crop.rects_of(1).iter().all(|r| r.src == tech_index));
        assert!(crop.rects_of(2).iter().all(|r| r.src == spec_index));
    }

    /// 同一张图再登记一次不该多出条目（切栏来回切不会把源图列表撑大）。
    #[test]
    fn same_file_is_one_source() {
        let mut crop = CropState::new(
            "Q126".to_string(),
            SLOT_TECH.to_string(),
            source("tech.png", SLOT_TECH, 1),
        );
        let first = crop.source_index(source("tech.png", SLOT_SPEC, 1));
        assert_eq!(first, 0);
        assert_eq!(crop.sources.len(), 1);
        assert_eq!(crop.sources[0].slot, SLOT_SPEC, "以最新一次的槽位为准");
    }

    /// 在技术条件图上框了一块，接着切到规格图再框：**自动开一组**，
    /// 两张图各挂各的槽位（以前全塞进组 1，拼成一张只挂到技术条件上）。
    #[test]
    fn framing_the_other_image_opens_a_new_group() {
        let tech = source("tech.png", SLOT_TECH, 1);
        let mut crop = CropState::new("Q126".to_string(), SLOT_TECH.to_string(), tech.clone());
        assert_eq!(
            crop.group_for_new_rect(SLOT_TECH),
            (1, false),
            "第一块就走当前组"
        );
        crop.rects.push(CropRect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            group: 1,
            src: 0,
        });
        // 同一张图再框一块：还是组 1（同一个槽位，拼成一张）
        assert_eq!(
            crop.group_for_new_rect(SLOT_TECH),
            (1, false),
            "同槽位继续框，不开组"
        );
        // 换成规格图：开组 2，槽位跟着这块的图走
        let (group, forked) = crop.group_for_new_rect(SLOT_SPEC);
        assert_eq!((group, forked), (2, true));
        assert_eq!(crop.slot_of(2), SLOT_SPEC);
        assert_eq!(crop.group, 2, "之后画的区域都归新组");
    }

    /// 按槽位归并：两组都指派给技术条件 → 只生成一张（拼在一起）；
    /// 技术条件 + 规格 → 两个槽位各一张。
    #[test]
    fn crops_are_grouped_by_slot() {
        let tech = source("tech.png", SLOT_TECH, 1);
        let spec = source("spec.png", SLOT_SPEC, 1);
        let mut crop = CropState::new("Q126".to_string(), SLOT_TECH.to_string(), tech);
        let spec_index = crop.source_index(spec);
        let rect = |group: usize, src: usize| CropRect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            group,
            src,
        };
        crop.rects.push(rect(1, 0));
        crop.rects.push(rect(2, 0)); // 组 2 一开始还是默认槽位
        crop.set_slot(2, SLOT_TECH); // 手工改成同一个槽位 → 合成一张
        assert_eq!(crop.slots_in_use(), vec![SLOT_TECH.to_string()]);
        assert_eq!(crop.rects_for_slot(SLOT_TECH).len(), 2);

        crop.rects.push(rect(3, spec_index));
        crop.set_slot(3, SLOT_SPEC);
        assert_eq!(
            crop.slots_in_use(),
            vec![SLOT_TECH.to_string(), SLOT_SPEC.to_string()],
            "两个槽位都要挂"
        );
        assert_eq!(crop.rects_for_slot(SLOT_SPEC).len(), 1);
    }

    /// 拼接按「画框顺序」：第一块在上。
    #[test]
    fn stitch_keeps_the_order_of_the_pieces() {
        let top = image::RgbaImage::from_pixel(4, 2, image::Rgba([255, 0, 0, 255]));
        let bottom = image::RgbaImage::from_pixel(4, 3, image::Rgba([0, 0, 255, 255]));
        let out = stitch(vec![top, bottom]);
        assert_eq!(out.width(), 4);
        assert_eq!(out.height(), 2 + STITCH_GAP + 3);
        assert_eq!(out.get_pixel(0, 0)[0], 255, "上面那块是红的");
        assert_eq!(out.get_pixel(0, out.height() - 1)[2], 255, "下面那块是蓝的");
    }

    #[test]
    fn split_clamps_into_range() {
        let mut tool = CatalogState::new();
        assert!((tool.split - SPLIT_DEFAULT).abs() < 1e-6);
        tool.split = (0.02f32).clamp(SPLIT_MIN, SPLIT_MAX);
        assert!((tool.split - SPLIT_MIN).abs() < 1e-6);
        tool.split = (0.99f32).clamp(SPLIT_MIN, SPLIT_MAX);
        assert!((tool.split - SPLIT_MAX).abs() < 1e-6);
    }
}

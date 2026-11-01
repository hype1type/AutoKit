//! 工具箱外壳与全局状态。
//!
//! 一个 `CarreApp` 承载「侧边栏 + 内容区 + 状态栏」以及三个工具的全部状态。
//! 事件统一在根节点的 `on_key_down` 里按「当前焦点目标」路由：
//! 焦点在输入框时把编辑键交给输入框，否则交给当前工具（卡片导航 / 单字母快捷键）。

use carre_core::catalog::Catalog;
use carre_core::constants::{APP_TITLE, WINDOW_SIZE};
use carre_core::license;

use crate::editor::Editor;
use carre_core::specs::SpecBook;
use carre_core::storage::{AppConfig, ConfigManager, HistoryManager, MarkManager, UiState};
use gpui::prelude::*;
use gpui::{
    div, px, Context, Div, FocusHandle, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, SharedString, Stateful, Window,
};

use crate::theme;
use crate::tools::catalog::{CatalogState, TOOL_CATALOG, TOOL_COVERAGE};
use crate::tools::pages::{PageState, PAGE_PREFIX};
use crate::tools::parser::{ParserState, TOOL_PARSER};
use crate::tools::quicklook::{QuickState, TOOL_QUICKLOOK};
use crate::tools::template::{TemplateState, TOOL_TEMPLATE};
use crate::widgets;

pub const HELP_SHORTCUTS: &[(&str, &str)] = &[
    ("F1", "显示 / 关闭快捷键帮助"),
    ("Ctrl + ,", "打开设置（两栏比例 / 输入栏 / 置顶）"),
    ("Ctrl + T", "窗口置顶开关"),
    ("Ctrl + I", "收起 / 展开输入栏"),
    ("Ctrl + F", "跳到「标准件目录」的搜索框"),
    ("Ctrl + Shift + F", "全库搜索（目录 / 规格 / 工具页一起搜）"),
    ("Ctrl + Enter", "解析（在速查工具里是「速查」）"),
    ("Ctrl + S", "导出 TXT"),
    ("Ctrl + Shift + S", "导出 CSV"),
    ("Ctrl + A", "本批全部标记为已录入 / 输入框内全选"),
    ("Ctrl + Z", "撤销上一次录入标记操作 / 输入框内文本撤销"),
    ("↑ / ↓", "在结果卡片间切换焦点；目录里换条（无输入焦点时）"),
    ("空格", "标记 / 取消标记当前卡片"),
    ("Esc", "取消卡片焦点 / 清空搜索（目录）/ 清空（速查）"),
    ("H / V / C", "目录：钉住水平线 / 垂直线 / 清掉钉住的线"),
    ("R", "目录：把当前那一栏的图顺时针转 90°"),
    ("+ / -", "目录：放大 / 缩小当前那一栏（同 Ctrl + 滚轮）"),
    ("0", "目录：按窗口宽度适应显示"),
    (
        "目录 滚轮",
        "上下移动图片（Shift 横向）；按住 Ctrl 滚轮＝缩放",
    ),
    (
        "目录 按住拖动",
        "移动图片；按住不动松手＝钉住十字（单击固定）",
    ),
    (
        "目录 裁剪",
        "在图上拖出区域；同组多块合并成一张图，分别挂技术条件 / 规格",
    ),
    (
        "目录 技术条件⇄规格",
        "两张图标反了时一键对调（页次与说明一起走）",
    ),
    (
        "目录 移除",
        "先确认，图片移入 carre/data/specs/.trash/（不永久删除）",
    ),
    (
        "目录拖动分隔条",
        "调整「标准件图片 / 规格」两栏比例（会自动记住）",
    ),
    (
        "目录 Ctrl + V",
        "把剪贴板里的图粘到当前那一栏（无输入焦点时）",
    ),
    (
        "数据页 图片块",
        "「＋ 粘贴」把剪贴板里的图（截图也行）放进这一块",
    ),
    (
        "数据页 标准件块",
        "只读时点一行 → 跳到标准件目录看原图与规格",
    ),
    ("数据页 链接块", "只读时点一下用系统默认浏览器打开"),
    ("数据页 日期块", "「选日期…」开月历；「今天」一键填今天"),
];

/// 侧边栏展开时的宽度（内容区的可用宽度按它扣除）
pub const SIDEBAR_W: f32 = 176.0;
/// 侧边栏**折叠后**的宽度：只放得下一列图标按钮（默认就是这个状态）
pub const SIDEBAR_W_MINI: f32 = 48.0;
/// 自绘标题栏高度（系统标题栏关掉后，这一条就是窗口的「把手」）
pub const TITLE_BAR_H: f32 = 32.0;
/// 内容区四周留白（`.p_3()`）
pub const CONTENT_PAD: f32 = 24.0;

/// 设置面板左侧的分类。
///
/// 以前六段全堆在一列里往下滚，「窗口」「维护」「注册」混在一起、找一项要滚到底；
/// 现在按「你会想改什么」切开，左侧点一下直达那一页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    /// 主题、置顶这类「看起来怎么样」
    Appearance,
    /// 目录两栏比例、选型夹高度这类「哪儿占多宽」
    Layout,
    /// 解析输入栏的显隐与宽度
    Parser,
    /// 剪贴板监听这类「要不要自动干什么」
    Behavior,
    /// 清理没人用的图片
    Maintenance,
    /// 机器码 / 注册码
    License,
}

impl SettingsTab {
    /// 左侧导航的顺序（也是逐一渲染的顺序）。
    pub const ALL: [SettingsTab; 6] = [
        SettingsTab::Appearance,
        SettingsTab::Layout,
        SettingsTab::Parser,
        SettingsTab::Behavior,
        SettingsTab::Maintenance,
        SettingsTab::License,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Appearance => "外观",
            SettingsTab::Layout => "布局",
            SettingsTab::Parser => "解析",
            SettingsTab::Behavior => "行为",
            SettingsTab::Maintenance => "维护",
            SettingsTab::License => "注册",
        }
    }

    /// 分类下面那句一行说明（右侧标题旁边用，省得用户猜这一页管什么）。
    pub fn note(self) -> &'static str {
        match self {
            SettingsTab::Appearance => "主题与窗口：看着顺眼、必要时钉在最前面",
            SettingsTab::Layout => "目录两栏各占多宽、选型夹多高",
            SettingsTab::Parser => "解析页右侧输入栏要不要显示、多宽",
            SettingsTab::Behavior => "复制编号就自动查这类「自动做什么」",
            SettingsTab::Maintenance => "删页删条目之后留在磁盘上的图片",
            SettingsTab::License => "本机机器码与注册码（离线校验）",
        }
    }
}

/// 键盘焦点当前落在哪个可编辑区域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget {
    None,
    ParserInput,
    ParserSearch,
    QuickInput,
    /// 编号速查的解析结果（只读，但要能拖选 / Ctrl+C 复制）
    QuickResult,
    CatalogSearch,
    /// 「导入图片」确认窗的三个输入框
    ImportName,
    ImportPage,
    ImportNote,
    /// 「编辑目录条目」弹窗的四个输入框
    EditName,
    EditStandard,
    EditPage,
    EditRemark,
    /// 数据模板页：模板名（也是文件名）/ 说明 / 表的行键列
    TemplateName,
    TemplateNote,
    TemplateKeyColumn,
    /// 模板表格的统一列宽 / 行高
    TemplateColWidth,
    TemplateRowHeight,
    /// 「编辑块」弹窗的四个输入框
    BlockLabel,
    BlockKey,
    BlockUnit,
    BlockHint,
    /// 「编辑列」弹窗的四个输入框
    ColumnKey,
    ColumnHeader,
    ColumnUnit,
    ColumnWidth,
    /// 数据页：列表上方的搜索框 / 条目标题 / 第几个块
    ///
    /// 块数由模板决定（运行期才知道），所以用索引而不是一个块一个变体 ——
    /// 扁平枚举也能扛住动态表单。
    PageSearch,
    EntryTitle,
    EntryBlock(usize),
    /// 数据页「标准件」块的搜索框（下标记的是第几个块）
    EntryParts(usize),
    /// 数据页下拉块「＋ 新值」的输入框
    EntrySelectNew(usize),
    /// 数据页表的单元格（行, 列）
    TableCell(usize, usize),
    /// 数据页表的列名（表头），下标记的是第几列 —— 只有「列不固定」的表能改
    TableColName(usize),
    /// 「给工具页改名」的输入框
    PageRename,
    /// 设置面板里的「注册码」输入框
    LicenseCode,
    /// 标准件块螺纹区的件名 / 公称直径（下标记的是第几个块）
    EntryThreadNoun(usize),
    EntryThreadDia(usize),
    /// 选型夹里第几条的规格 / T / F
    PickSize(usize),
    PickMaterial(usize),
    PickSurface(usize),
    /// 「新建工具页」向导：页名 / 说明 / 第几个字段的名字
    WizardName,
    WizardNote,
    WizardField(usize),
    /// 全库搜索的输入框（Ctrl+Shift+F）
    GlobalSearch,
}

/// 正在拖的一条自绘滚动条。
///
/// gpui 0.2 既不给画条、也不给拖条，所以「画」和「拖」都得自己做：
/// 这里只记住「按的是哪个句柄、哪个方向、按下时的位置」，剩下的位移
/// 在 `drag_scroll` 里按滑块行程换算成内容偏移。
#[derive(Clone)]
pub struct ScrollDrag {
    pub handle: gpui::ScrollHandle,
    pub vertical: bool,
    /// 按下时指针在轨道轴上的位置（窗口坐标）
    start_pos: f32,
    /// 按下那一刻该轴的偏移（负数 = 已经往右/下滚了）
    start_offset: f32,
}

pub struct CarreApp {
    pub cfg_mgr: ConfigManager,
    pub cfg: AppConfig,
    pub history: HistoryManager,
    pub marks: MarkManager,
    pub catalog: Catalog,
    /// 规格数据：用完即弃的只读快照，导入图片后整体重读（见 `reload_specs`）。
    pub specs: std::sync::Arc<SpecBook>,

    /// 当前工具 id：内置工具是常量，动态页是 `page:<页名>`。
    pub active: String,

    /// 注册状态：机器码（本机算出，换硬件就变）与「注册码对不对」。
    ///
    /// 缓存在这里而不是每帧读文件：设置面板一开着就是每帧一次磁盘读。
    pub license_machine: String,
    pub license_ok: bool,
    /// 设置面板里那个「注册码」输入框。
    pub license_code: Editor,
    pub status: String,
    pub focus_handle: FocusHandle,
    pub focus: FocusTarget,
    pub input_pane_visible: bool,
    pub help_open: bool,
    /// 统一设置面板（Ctrl+,）：两栏比例、输入栏、置顶都在这里改
    pub show_settings: bool,
    /// 设置面板左侧选中的分类（面板关掉也记着，下次打开还是那一页）
    pub settings_tab: SettingsTab,
    /// 全库搜索（Ctrl+Shift+F）：查询框、结果与索引缓存都在这里
    pub finder: crate::finder::FinderState,
    /// 侧栏工具页右键菜单：被右键的页名 + 菜单锚点（窗口逻辑坐标）
    pub page_menu: Option<(String, gpui::Point<f32>)>,
    /// 条目右键菜单：被右键的条目 id + 菜单锚点（窗口逻辑坐标）
    pub entry_menu: Option<(String, gpui::Point<f32>)>,
    /// 「清理未使用的图片」面板（从设置里进）：开着没有
    pub show_orphan_cleaner: bool,
    /// 扫出来的孤儿图片（`pages/media` 下没人引用的）
    pub orphan_files: Vec<carre_core::media::OrphanFile>,
    /// 与 `orphan_files` 同序的勾选状态
    pub orphan_picked: Vec<bool>,
    /// 窗口置顶（侧边栏勾选框 / Ctrl+T；启动时按配置恢复）
    pub topmost: bool,
    /// 剪贴板监听：复制到一个编号就自动查（替代早期的桌面悬浮球）
    pub clipboard_watch: bool,
    /// 深色主题（设置里切换，写进 config.json）
    pub dark: bool,
    /// 深色 / 浅色跟着 Windows 的「应用模式」走（设置里可关）
    pub follow_system_theme: bool,
    /// 监听循环是否已经跑起来了（避免开关连点出好几个循环）
    clip_watch_running: bool,
    /// 上次看到的剪贴板文字（只对新内容反应，不然会把同一条反复查）
    clip_last: String,
    /// 首帧之前拿不到窗口句柄，置顶与图标推迟到第一次绘制之后再做
    chrome_applied: bool,
    /// 图标 / 置顶是否真的设到了窗口上（拿不到句柄时为 false）
    pub chrome_ready: bool,

    pub parser: ParserState,
    pub quick: QuickState,
    pub catalog_tool: CatalogState,
    /// 「PDF 取图」独立窗口的句柄：目录切换编号时通知它跟着翻页。
    /// 窗口关了就清空（PdfWindow 会回调 `clear_pdf_handle`）。
    pub pdf_handle: Option<gpui::WindowHandle<crate::pdf_window::PdfWindow>>,
    /// 数据模板（定义「这一页该录什么」，不装数据）
    pub template_tool: TemplateState,
    /// 数据页（按模板录数据）。
    pub page_tool: PageState,

    /// 每帧记录的窗口 DPI 缩放（纹理按物理像素生成才够清晰）
    pub ui_scale: f32,

    /// 每帧记录的窗口逻辑宽度：输入栏这类「按像素存宽度」的布局要据此收窄，
    /// 否则窗口一变窄，结果列表会被挤成一条竖缝。
    pub view_w: f32,

    /// 每帧记录的窗口逻辑高度：表格能长多高要按窗口剩多少地方算。
    /// 写死一个 420 px，窗口再高也只显示十一行；窗口一小又顶着屏幕外。
    pub view_h: f32,

    /// 下一帧再画一次。
    ///
    /// 自绘滚动条要用「布局算完才知道」的尺寸（`ScrollHandle::bounds`），
    /// 而尺寸是第一帧绘制时才填进句柄的 —— 不补一帧，第一条滚动条要等到
    /// 用户碰一下鼠标才出现。
    pub repaint_soon: bool,

    /// 正在拖的自绘滚动条（同一时刻只可能拖一条）。
    pub scroll_drag: Option<ScrollDrag>,

    /// 搜索防抖代次
    pub search_epoch: u64,

    /// 侧栏两个一级目录的折叠状态：[汽车标准件, 数据工具]
    pub collapsed: [bool; 2],

    /// 侧边栏整体折叠（**默认折叠**）：折叠后只剩一列图标按钮，宽度收到
    /// `SIDEBAR_W_MINI`。记在 `carre/config/ui.json`（core 的 `ConfigManager`
    /// 每次保存都会重写 config.json 并丢掉不认识的字段，所以不塞进去）。
    pub sidebar_collapsed: bool,

    /// 光标闪烁循环是否在跑（同一时刻只该有一个）
    caret_running: bool,

    /// 上次同步到窗口标题栏的工具（标题栏跟着当前工具走，去掉横幅后仍有「我在哪」）
    title_tool: String,
}

/// 上次停在哪一页就回哪一页：动态页存的是 `page:<页名>`，
/// 页被删了才退回解析页（不然启动就停在一个不存在的页上）。
fn initial_tool(saved: &str) -> String {
    match saved {
        TOOL_QUICKLOOK => TOOL_QUICKLOOK.to_string(),
        TOOL_CATALOG => TOOL_CATALOG.to_string(),
        TOOL_COVERAGE => TOOL_COVERAGE.to_string(),
        TOOL_TEMPLATE => TOOL_TEMPLATE.to_string(),
        TOOL_PARSER => TOOL_PARSER.to_string(),
        // 动态页：整串带走
        other if other.starts_with(PAGE_PREFIX) => other.to_string(),
        _ => TOOL_PARSER.to_string(),
    }
}

/// 「跟随系统」时以系统设置为准，否则用手动模式记住的值。
fn initial_dark(follow_system: bool, remembered: bool) -> bool {
    if follow_system {
        crate::platform::system_prefers_dark().unwrap_or(remembered)
    } else {
        remembered
    }
}

mod appearance;
mod chrome;
mod clipboard;
mod config;
mod drag;
mod keys;

impl CarreApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cfg_mgr = ConfigManager::default();
        let cfg = cfg_mgr.load();

        let mut history = HistoryManager::default();
        history.load();
        let mut marks = MarkManager::default();
        marks.load();

        let specs = std::sync::Arc::new(carre_core::specs::SpecBook::load_default());
        let catalog = Catalog::load_default();

        // 注册状态读一次：机器码是本机算的，注册码是文件里存的。这里一并读出来，
        // 设置面板里就能直接看到「现在注册的是什么」，不用每帧读盘。
        let license = license::status();

        let active_tool = initial_tool(&cfg.ui.active_tool);

        let mut parser = ParserState::new(&cfg);
        parser.input_width = cfg.ui.parser_input_width.clamp(
            carre_core::storage::INPUT_WIDTH_MIN,
            carre_core::storage::INPUT_WIDTH_MAX,
        );
        let quick = QuickState::new();
        let mut catalog_tool = CatalogState::new();
        // 两栏比例是上次拖好的，启动就按它排（见「设置」）
        catalog_tool.split = cfg.ui.catalog_split.clamp(
            carre_core::storage::SPLIT_MIN,
            carre_core::storage::SPLIT_MAX,
        );
        // 选型夹占左栏多高，也是上次在「设置」里调好的
        catalog_tool.pick_ratio = cfg.ui.pick_ratio.clamp(
            carre_core::storage::PICK_RATIO_MIN,
            carre_core::storage::PICK_RATIO_MAX,
        );

        // 第一次启动不再预置「制图标准」「零件数据」这类示例页：
        // 工具页由用户自己建（侧栏「＋ 新建工具页」），建出来才知道要录什么。
        let page_tool = PageState {
            pages: carre_core::page::list_pages(),
            ..Default::default()
        };

        let topmost = cfg.ui.window_topmost;
        // 这两个要在 `cfg` 被移进结构体之前取出来（结构体字面量是按顺序求值的）
        let clipboard_watch = cfg.ui.clipboard_watch;
        // 「跟随系统」时以系统设置为准，config 里的 theme_dark 只作为
        // 手动模式下的记忆值
        let follow_system_theme = cfg
            .ui
            .extra
            .get("theme_follow_system")
            .and_then(|v| v.as_str())
            .map(|v| v == "1")
            .unwrap_or(false);
        let dark = initial_dark(follow_system_theme, cfg.ui.theme_dark);
        theme::set_dark(dark);
        let app = Self {
            input_pane_visible: cfg.ui.input_pane_visible,
            topmost,
            chrome_applied: false,
            chrome_ready: false,
            cfg,
            cfg_mgr,
            history,
            marks,
            catalog,
            specs,
            active: active_tool,
            status: "就绪".to_string(),
            focus_handle: cx.focus_handle(),
            focus: FocusTarget::None,
            help_open: false,
            show_settings: false,
            settings_tab: SettingsTab::Appearance,
            finder: crate::finder::FinderState::new(),
            page_menu: None,
            entry_menu: None,
            license_machine: license.machine.clone(),
            license_ok: license.ok,
            license_code: Editor::new(false, &license.code),
            show_orphan_cleaner: false,
            orphan_files: Vec::new(),
            orphan_picked: Vec::new(),
            parser,
            quick,
            catalog_tool,
            pdf_handle: None,
            template_tool: TemplateState::default(),
            page_tool,
            ui_scale: 1.0,
            view_w: 860.0,
            view_h: 900.0,
            repaint_soon: false,
            scroll_drag: None,
            search_epoch: 0,
            collapsed: [false, false],
            sidebar_collapsed: load_sidebar_collapsed(),
            caret_running: false,
            clipboard_watch,
            clip_watch_running: false,
            clip_last: String::new(),
            dark,
            follow_system_theme,
            title_tool: String::new(),
        };
        app.watch_system_theme(cx);
        app
    }

    // ------------------------------------------------------------------
    // 外壳状态
    // ------------------------------------------------------------------
    pub fn tool_title(&self) -> String {
        match self.active.as_str() {
            TOOL_QUICKLOOK => "编号查询".to_string(),
            TOOL_CATALOG => "标准件目录".to_string(),
            TOOL_COVERAGE => "挂图进度".to_string(),
            TOOL_TEMPLATE => "数据模板".to_string(),
            TOOL_PARSER => "标准件解析".to_string(),
            // 动态页：标题就是页面自己写的名字。
            // 先查扫目录得到的清单 —— 第一帧 `current` 还没装载，只靠它标题会空一拍。
            _ => {
                let name = self.active.strip_prefix(PAGE_PREFIX).unwrap_or("");
                if let Some(meta) = self.page_tool.pages.iter().find(|m| m.name == name) {
                    return meta.title.clone();
                }
                self.page_tool
                    .current
                    .as_ref()
                    .map(|page| page.title())
                    .unwrap_or_else(|| "数据页".to_string())
            }
        }
    }

    /// 侧栏里「当前工具」的一句说明：控制在十来个字，一行放得下（176px 宽）。
    pub fn tool_subtitle(&self) -> String {
        match self.active.as_str() {
            TOOL_QUICKLOOK => "单条查看 · 不写历史库".to_string(),
            TOOL_CATALOG => "编号对照 · 手册原图".to_string(),
            TOOL_COVERAGE => "还没挂图 · 点一行去挂".to_string(),
            TOOL_TEMPLATE => "定字段 · 定列 · 给页面用".to_string(),
            TOOL_PARSER => "编号拆解 · 查重 · 标记".to_string(),
            _ => {
                let template = self
                    .page_tool
                    .template
                    .as_ref()
                    .map(|t| t.title())
                    .unwrap_or_else(|| "没选模板".to_string());
                format!(
                    "{} · {} 条",
                    template,
                    self.page_tool
                        .current
                        .as_ref()
                        .map(|p| p.entries.len())
                        .unwrap_or(0)
                )
            }
        }
    }

    /// 往剪贴板里放一段文字（顺手在状态栏说一声，不然「复制了没」看不出来）。
    pub fn copy_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = text.trim().to_string();
        if text.is_empty() {
            self.set_status("没有可复制的内容");
            cx.notify();
            return;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
        self.set_status(format!("已复制：{text}"));
        cx.notify();
    }

    pub fn set_status(&mut self, text: impl Into<String>) {
        self.status = text.into();
    }

    pub fn switch_tool(&mut self, tool: &str, cx: &mut Context<Self>) {
        if self.active == tool {
            return;
        }
        self.active = tool.to_string();
        self.focus = FocusTarget::None;
        self.help_open = false;
        self.persist_ui();
        self.set_status(match tool {
            TOOL_QUICKLOOK => "粘贴或输入编号后按 Enter 速查",
            TOOL_CATALOG => "点左边任一条，右边就是它的手册原图",
            TOOL_COVERAGE => "点一行跳到目录挂图；右边可导出缺图清单",
            TOOL_TEMPLATE => "这里定模板；工具页的模板随页锁定，只能看",
            other if other.starts_with(PAGE_PREFIX) => "左边点一条改，右边按模板录；Ctrl+S 保存",
            _ => "就绪",
        });
        if tool == TOOL_CATALOG && self.catalog_tool.ensure_loaded(&self.catalog, &self.specs) {
            // 装了行数据才算真的「可用」，否则切过去是一片空白（见 ensure_loaded 注释）
            self.rebuild_row_items();
        }
        if tool == TOOL_TEMPLATE {
            // 每次点进来都从磁盘重读一遍：工具页会改模板（锁定 / 加块），
            // 别的编辑器也可能动过文件；只在第一次读的话，回来看到的是旧内容
            self.template_reenter(cx);
        }
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 设置的「后悔药」
    //
    // 设置面板里每一项都是「改完立刻写盘」，好处是所见即所得，坏处是
    // 手滑点一下「恢复默认」就再也回不去。所以每次**打开**面板前先拷一份
    // `config.bak.json`，面板里留个「恢复上次设置」—— 只覆盖打开面板之前的
    // 那一份，不会一路往前追。
    // ------------------------------------------------------------------

    /// 输入框内容变化后的统一处理（搜索防抖在外部）。
    pub(crate) fn on_editor_changed(&mut self, cx: &mut Context<Self>) {
        match self.focus {
            FocusTarget::ParserSearch => self.schedule_filter(cx),
            FocusTarget::CatalogSearch => self.catalog_apply_search(cx),
            FocusTarget::EntryParts(_) => self.page_parts_refresh(cx),
            // 全库搜索直接在索引上跑 contains，几百 KB 的扫描是毫秒级，
            // 不需要像解析结果那样加防抖。
            FocusTarget::GlobalSearch => {
                self.finder.refresh();
                cx.notify();
            }
            _ => {}
        }
    }
}

impl Render for CarreApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frame_setup(window, cx);

        let body = self.body(cx);
        let status_bar = self.status_bar();
        // 系统标题栏已经关掉了：这条自绘的就是窗口把手（含最小化 / 最大化 / 关闭）
        let title_bar = self.title_bar(cx);
        let overlays = self.render_overlays(cx);

        let mut root = div()
            .id("carre-root")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            // 没有系统标题栏就没有窗框：自己描一圈 1px，既是视觉收边，
            // 也提示「这一圈可以拖着改大小」（拖动实现在 platform.rs）
            .border_1()
            .border_color(theme::c(theme::BORDER))
            .bg(theme::c(theme::BG))
            .text_color(theme::c(theme::TEXT))
            .font_family(theme::FONT_UI)
            .text_size(px(13.))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event, window, cx| this.on_key(event, window, cx)))
            .child(title_bar)
            .child(body)
            .child(status_bar)
            // 弹层按「谁盖谁」的顺序追加，见 `render_overlays` 里的注释
            .children(overlays);

        // 拖分隔条的窗口级监听：on_mouse_up 常驻（空操作无副作用）；
        // on_mouse_move 只在拖动期间挂上 —— 常驻的 on_mouse_move 会让根节点
        // 参与每一帧的鼠标分发，实测会挡住右侧面板里的按钮点击。
        root = root.on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| this.drag_finished(cx)),
        );
        if self.parser.drag_start.is_some()
            || self.catalog_tool.split_drag.is_some()
            || self.scroll_drag.is_some()
            || self.dragging_pane().is_some()
            || self.preview_panning()
            || self.quick.result.selecting()
            || self.selecting_editor().is_some()
        {
            root = root.on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.drag_moved(
                    f32::from(event.position.x),
                    f32::from(event.position.y),
                    window,
                    cx,
                );
            }));
        }
        root
    }
}

impl CarreApp {
    /// 每帧开头那些「跟窗口打交道」的事：焦点、输入法、DPI、标题、首帧一次性设置。
    ///
    /// 都放在这里是因为它们要 `&mut Window`，而且顺序有意义（先说焦点和
    /// 输入法钩子，再记 DPI —— 后面画图要用这一帧的值）。
    fn frame_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_handle.is_focused(window) {
            self.focus_handle.focus(window);
        }
        // 输入法接线：把「根节点这个焦点」包成一个钩子，交给这一帧有焦点的
        // 那个输入框在 paint 时调 `window.handle_input`。中文能不能打就看这一句。
        {
            let focus_handle = self.focus_handle.clone();
            let entity = cx.entity();
            let hook: crate::editor::InputHook = std::rc::Rc::new(
                move |window: &mut Window,
                      bounds: gpui::Bounds<gpui::Pixels>,
                      cx: &mut gpui::App| {
                    window.handle_input(
                        &focus_handle,
                        gpui::ElementInputHandler::new(bounds, entity.clone()),
                        cx,
                    );
                },
            );
            crate::editor::set_input_hook(Some(hook));
        }
        self.ensure_caret_blink(cx);

        // 图片纹理要按物理像素生成：记下当前 DPI，供看图控件换算
        self.ui_scale = window.scale_factor();
        self.view_w = f32::from(window.viewport_size().width);
        self.view_h = f32::from(window.viewport_size().height);
        if self.repaint_soon {
            self.repaint_soon = false;
            let entity = cx.entity();
            window.on_next_frame(move |_, cx| {
                entity.update(cx, |_, cx| cx.notify());
            });
        }
        // 去掉顶部横幅后，工具名放到标题栏上（切换工具时才改，避免每帧设标题）
        if self.title_tool != self.active {
            self.title_tool = self.active.clone();
            window.set_window_title(&format!("{} · {}", APP_TITLE, self.tool_title()));
        }
        // 主题只在启动时套一次（运行期走 toggle_dark，它会自己 set_dark）
        if !self.chrome_applied {
            theme::set_dark(self.dark);
        }
        // 剪贴板监听：配置里开着就在这里起循环（首帧才有 cx 可用）
        if self.clipboard_watch && !self.clip_watch_running {
            self.start_clipboard_watch(cx);
        }
        if !self.chrome_applied {
            self.chrome_applied = true;
            let want_top = self.topmost;
            // 窗口句柄要从 `Window` 上拿：`App::windows()` 在首帧还是空的
            // （窗口还没登记进去），按它取会拿到 None —— 那样下面的图标、
            // 置顶、边框挂钩就一次都不会跑。
            let handle = window.window_handle();
            {
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(200))
                            .await;
                        let tick = crate::tick::run(handle, &this, cx, |app, cx| {
                            app.chrome_ready =
                                crate::platform::apply_icon(&carre_core::paths::icon_file());
                            // 没有系统标题栏就没了边框：这里给窗口挂上自绘边框的
                            // 拖动（八向改大小 + 边缘光标，详见 platform.rs）。
                            crate::platform::install_frame_hook();
                            if want_top && crate::platform::set_topmost(true) {
                                app.chrome_ready = true;
                            }
                            cx.notify();
                        });
                        // 模态框正占着 App 就再等一拍（图标晚一点设没关系）
                        if !matches!(tick, crate::tick::Tick::Busy) {
                            break;
                        }
                    }
                })
                .detach();
            }
        }
    }

    /// 这一帧要盖在界面上的所有弹层，**按从下往上的顺序**返回。
    ///
    /// 顺序就是「谁盖谁」，改动前先想清楚谁该在上面：
    /// 看大图盖在历史 / 回收站上；清理面板盖在设置上；全库搜索在最上面；
    /// 右键菜单最后（不然点一下就被别的层吃掉）。
    fn render_overlays(&mut self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let mut out: Vec<gpui::AnyElement> = Vec::new();
        if self.help_open {
            out.push(self.help_overlay().into_any_element());
        }
        if self.parser.show_fields {
            out.push(self.field_config_overlay(cx).into_any_element());
        }
        if self.parser.show_dup_settings {
            out.push(self.dup_settings_overlay(cx).into_any_element());
        }
        if self.parser.show_history {
            out.push(self.history_overlay(cx).into_any_element());
        }
        if self.catalog_tool.pending.is_some() {
            out.push(self.import_overlay(cx).into_any_element());
        }
        if self.catalog_tool.confirm_remove.is_some() {
            out.push(self.remove_overlay(cx).into_any_element());
        }
        if self.catalog_tool.edit.is_some() {
            out.push(self.edit_entry_overlay(cx).into_any_element());
        }
        if self.catalog_tool.dedupe.is_some() {
            out.push(self.dedupe_overlay(cx).into_any_element());
        }
        if self.catalog_tool.history.is_some() {
            out.push(self.image_history_overlay(cx).into_any_element());
        }
        if self.catalog_tool.trash.is_some() {
            out.push(self.trash_overlay(cx).into_any_element());
        }
        if self.catalog_tool.audit.is_some() {
            out.push(self.audit_overlay(cx).into_any_element());
        }
        if self.catalog_tool.preview.is_some() {
            out.push(self.preview_overlay(cx).into_any_element());
        }
        if self.template_tool.starter_open {
            out.push(self.template_starter_overlay(cx).into_any_element());
        }
        if self.template_tool.block.is_some() {
            out.push(self.template_block_overlay(cx).into_any_element());
        }
        if self.template_tool.column.is_some() {
            out.push(self.template_column_overlay(cx).into_any_element());
        }
        if self.template_tool.confirm_delete {
            out.push(self.template_delete_overlay(cx).into_any_element());
        }
        if self.page_tool.confirm_delete {
            out.push(self.page_delete_overlay(cx).into_any_element());
        }
        if self.page_tool.template_picker {
            out.push(self.page_template_overlay(cx).into_any_element());
        }
        if self.page_tool.confirm_delete_page {
            out.push(self.page_delete_page_overlay(cx).into_any_element());
        }
        if self.page_tool.wizard.is_some() {
            out.push(self.page_wizard_overlay(cx).into_any_element());
        }
        if self.page_tool.date_pick.is_some() {
            out.push(self.page_date_overlay(cx).into_any_element());
        }
        if self.page_tool.export_menu {
            out.push(self.page_export_overlay(cx).into_any_element());
        }
        if self.page_tool.rename.is_some() {
            out.push(self.page_rename_overlay(cx).into_any_element());
        }
        if self.page_tool.import_conflict.is_some() {
            out.push(self.page_import_conflict_overlay(cx).into_any_element());
        }
        if self.show_settings {
            out.push(self.settings_overlay(cx).into_any_element());
        }
        if self.show_orphan_cleaner {
            out.push(self.orphan_overlay(cx).into_any_element());
        }
        if self.finder.open {
            out.push(self.finder_overlay(cx).into_any_element());
        }
        if self.page_menu.is_some() {
            out.push(self.page_menu_overlay(cx).into_any_element());
        }
        if self.entry_menu.is_some() {
            out.push(self.entry_menu_overlay(cx).into_any_element());
        }
        out
    }
}

fn this_count(catalog: &Catalog) -> usize {
    catalog.len()
}

/// 侧栏折叠状态记在哪：`carre/config/ui.json`。
///
/// 为什么不塞进 config.json 的 `ui`：`ConfigManager::save()` 每次都按字段
/// 重写整个对象，不认识的键会被丢掉（core 里加字段要动 `UiState`），
/// 而这个开关纯属界面偏好，单独一份小文件就够。
fn sidebar_state_file() -> std::path::PathBuf {
    carre_core::paths::ui_file()
}

/// 读上次的侧栏折叠状态；没有文件或读坏了就按「默认折叠」。
fn load_sidebar_collapsed() -> bool {
    let Ok(text) = std::fs::read_to_string(sidebar_state_file()) else {
        return true;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return true;
    };
    value
        .get("sidebar_collapsed")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

/// 记住侧栏折叠状态（写坏了不影响用，下次启动就回到默认）。
fn save_sidebar_collapsed(collapsed: bool) {
    let text = serde_json::json!({ "sidebar_collapsed": collapsed }).to_string();
    let _ = std::fs::write(sidebar_state_file(), text);
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars().take(max).collect::<String>() + "…"
    }
}

/// 从一段文字里挑出「像标准件编号」的片段（字母开头 + 至少两个字母数字）。
pub fn code_candidates(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let prev_alnum = i > 0 && chars[i - 1].is_ascii_alphanumeric();
        if !prev_alnum && chars[i].is_ascii_alphabetic() {
            let start = i;
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_alphanumeric() {
                j += 1;
            }
            let token: String = chars[start..j].iter().collect::<String>().to_uppercase();
            if token.len() >= 3 && !out.contains(&token) {
                out.push(token);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// 默认窗口尺寸解析（config.json 的 ui.geometry）。
pub fn parse_geometry(text: &str) -> Option<(f32, f32, f32, f32)> {
    let text = text.trim();
    let xpos = text.find('x')?;
    let width: f32 = text[..xpos].parse().ok()?;
    let rest = &text[xpos + 1..];
    let hlen = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if hlen == 0 {
        return None;
    }
    let height: f32 = rest[..hlen].parse().ok()?;
    let mut rest = &rest[hlen..];
    let mut nums = [0f32; 2];
    for slot in nums.iter_mut() {
        let bytes = rest.as_bytes();
        if bytes.is_empty() || (bytes[0] != b'+' && bytes[0] != b'-') {
            return None;
        }
        rest = &rest[1..];
        let negative = rest.starts_with('-');
        if negative {
            rest = &rest[1..];
        }
        let n = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if n == 0 {
            return None;
        }
        let value: f32 = rest[..n].parse().ok()?;
        rest = &rest[n..];
        *slot = if negative { -value } else { value };
    }
    Some((width, height, nums[0], nums[1]))
}

pub fn default_window_size() -> (f32, f32) {
    WINDOW_SIZE
}

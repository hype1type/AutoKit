//! 轻量文本编辑器（多行 / 单行），用于编号输入区、搜索框、模板表单与只读展示。
//!
//! 为什么自己实现：gpui 核心不提供 TextInput。这里用 `shape_line` 精确排版，
//! 支持光标、选区（Shift + 方向键）、剪贴板、撤销、滚动、对齐与字号。
//!
//! **中文输入法**走平台那条正路：控件在 paint 时用 `window.handle_input` 注册
//! 一个 `EntityInputHandler`（实现在 `ime.rs`，挂在 `CarreApp` 上），
//! Windows 的 WM_IME_COMPOSITION 就会把「拼音串 / 上屏结果」送到这里。
//! 因为一旦注册，普通字符也会由平台从 `key_char` 转发进来，所以
//! `handle_key` **只处理编辑动作**（退格 / 方向 / 回车 / Tab），不再自己插入
//! 可打印字符 —— 否则一个字会进去两遍。
//!
//! 光标闪烁：`CARET_ON` 是一个进程级的开关，`CarreApp` 在焦点变化时起一个
//! 530ms 的循环去翻它。做在全局而不是每个 Editor 上，是因为同一时刻只有
//! 一个输入框有焦点，几十个 Editor 各养一个定时器没有意义。

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::prelude::*;
use gpui::{
    canvas, div, fill, font, point, px, App, Bounds, Div, ElementId, Pixels, Point, SharedString,
    Stateful, TextRun, Window,
};

use carre_core::block::Align;

use crate::theme;

const PAD_X: f32 = 6.0;
const PAD_Y: f32 = 4.0;
const GUTTER_W: f32 = 34.0;

/// 光标这一拍亮不亮。全局一个：同一时刻只有一个输入框有焦点。
static CARET_ON: AtomicBool = AtomicBool::new(true);

pub fn set_caret_visible(on: bool) {
    CARET_ON.store(on, Ordering::Relaxed);
}

pub fn caret_visible() -> bool {
    CARET_ON.load(Ordering::Relaxed)
}

/// 注册平台输入的钩子：`(窗口, 控件区域, App)` → 内部调 `window.handle_input`。
///
/// 放在线程局部而不是层层传参：`element()` 在十几个地方被调用，多一个参数
/// 就得挨个改；而钩子每帧只有「有焦点的那一个」需要，由 `CarreApp::render`
/// 每帧设一次即可。
pub type InputHook = Rc<dyn Fn(&mut Window, Bounds<Pixels>, &mut App)>;

thread_local! {
    static INPUT_HOOK: RefCell<Option<InputHook>> = const { RefCell::new(None) };
}

pub fn set_input_hook(hook: Option<InputHook>) {
    INPUT_HOOK.with(|slot| *slot.borrow_mut() = hook);
}

fn input_hook() -> Option<InputHook> {
    INPUT_HOOK.with(|slot| slot.borrow().clone())
}

/// 克隆 = 拍一张快照：光标、选区、文字一起复制。
///
/// 界面里需要「先克隆一份数据」再在循环里挂监听（`cx.listener` 要 `&mut cx`，
/// 而遍历又要借着 `self.xxx`），选型夹就是这种用法。注意 `bounds` / `caret_rect`
/// 是 `Rc`，克隆后共享 —— 那一帧的绘制尺寸会和原件一致，正好是想要的。
#[derive(Clone)]
pub struct Editor {
    pub text: String,
    pub cursor: usize,
    pub anchor: Option<usize>,
    /// 鼠标正按着拖选时，按下那一刻的位置；松手清空。
    ///
    /// 和 `anchor` 分开存：`anchor` 是「选区起点」的持久状态，拖动中它要一直
    /// 保持；而「是不是还在拖」是另一回事 —— 松手后选区要留着。
    drag_anchor: Option<usize>,
    /// 输入法正在拼的那一段（字节区间）。画一条下划线，上屏后被替换掉。
    pub marked: Option<(usize, usize)>,
    pub scroll_y: f32,
    pub multiline: bool,
    pub readonly: bool,
    pub gutter: bool,
    pub font_size: f32,
    pub line_height: f32,
    pub bold: bool,
    pub align: Align,
    pub family: SharedString,
    /// 文字色的来源（`None` = 跟随主题正文色）。
    ///
    /// **不能在这里存 `Hsla`**：深浅主题是运行期切换的，构造时算出来的颜色
    /// 会一直留在输入框里 —— 切到深色后正文还是近黑的，等于看不见。
    pub color_hex: Option<u32>,
    pub placeholder: String,
    undo: Vec<(String, usize)>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    viewport_h: Rc<Cell<f32>>,
    /// 上一帧画出来的光标矩形（窗口坐标）：输入法的候选窗按它定位。
    caret_rect: Rc<Cell<Bounds<Pixels>>>,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new(false, "")
    }
}

mod caret;
mod edit;
mod frame;
mod input;
mod offsets;

impl Editor {
    pub fn new(multiline: bool, text: &str) -> Self {
        let cursor = text.len();
        Self {
            text: text.to_string(),
            cursor,
            anchor: None,
            drag_anchor: None,
            marked: None,
            scroll_y: 0.0,
            multiline,
            readonly: false,
            gutter: multiline,
            font_size: theme::CODE_FONT_SIZE,
            line_height: theme::LINE_HEIGHT,
            bold: false,
            align: Align::Left,
            family: SharedString::from(theme::FONT_MONO),
            color_hex: None,
            placeholder: String::new(),
            undo: Vec::new(),
            bounds: Rc::new(Cell::new(Bounds::default())),
            viewport_h: Rc::new(Cell::new(0.0)),
            caret_rect: Rc::new(Cell::new(Bounds::default())),
        }
    }

    /// 当前主题下的正文颜色（每帧现算，所以切主题立刻生效）。
    pub fn color(&self) -> gpui::Hsla {
        theme::c(self.color_hex.unwrap_or(theme::TEXT))
    }

    fn text_font(&self) -> gpui::Font {
        let base = font(self.family.clone());
        if self.bold {
            base.bold()
        } else {
            base
        }
    }

    pub fn readonly(mut self, value: bool) -> Self {
        self.readonly = value;
        self
    }

    pub fn with_gutter(mut self, value: bool) -> Self {
        self.gutter = value;
        self
    }

    pub fn with_placeholder(mut self, text: &str) -> Self {
        self.placeholder = text.to_string();
        self
    }

    // ------------------------------------------------------------------
    // 鼠标拖选
    //
    // 只读文本（解析结果、速查结果）以前根本选不了：`handle_key` 一看
    // `readonly` 就 return，方向键 / Shift 都不动，也没人处理拖动。于是
    // 「想复制其中一行」只能整块重打一遍。这三个方法把「按下 → 拖 → 松手」
    // 接成一条线，选区本身仍由 `anchor` / `cursor` 表达，绘制那块不用改。
    // ------------------------------------------------------------------

    fn run(&self, len: usize) -> TextRun {
        TextRun {
            len,
            font: self.text_font(),
            color: self.color(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    // ------------------------------------------------------------------
    // 渲染
    // ------------------------------------------------------------------
    /// 生成编辑器控件（背景 / 边框由调用方补充）。光标常亮。
    pub fn element(&self, id: impl Into<ElementId>) -> Stateful<Div> {
        self.element_focused(id, false)
    }

    /// `focused` = 这一帧键盘焦点在它身上：才画光标、才挂输入法处理器。
    ///
    /// 不挂处理器时中文进不来，所以「焦点在谁身上」必须由调用方准确给出。
    pub fn element_focused(&self, id: impl Into<ElementId>, focused: bool) -> Stateful<Div> {
        let bounds_cell = self.bounds.clone();
        let viewport = self.viewport_h.clone();

        let frame = EditorFrame {
            text: self.text.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
            marked: self.marked,
            scroll_y: self.scroll_y,
            font_size: self.font_size,
            line_height: self.line_height,
            gutter: self.gutter,
            color: self.color(),
            text_font: self.text_font(),
            placeholder: self.placeholder.clone(),
            multiline: self.multiline,
            align: self.align,
            focused,
            caret_rect: self.caret_rect.clone(),
            hook: if focused && !self.readonly {
                input_hook()
            } else {
                None
            },
        };

        div()
            .id(id)
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            // 输入框本体也声明 I 型光标：外层容器虽然设了，但指针落在最里层这块
            // 画布上时，命中路径上最近的那个声明才决定指针形状 —— 只在外层声明
            // 时，指针一进文字区就变回箭头（「没有选择光标」）。
            .cursor_text()
            .bg(theme::c(theme::PANEL))
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        bounds_cell.set(bounds);
                        viewport.set(f32::from(bounds.size.height));
                        bounds
                    },
                    move |bounds, _state, window, cx| frame.paint(bounds, window, cx),
                )
                .flex_1(),
            )
    }

    /// 输入法候选窗的落点（窗口坐标）。
    pub fn caret_bounds(&self) -> Bounds<Pixels> {
        self.caret_rect.get()
    }
}

/// 画一帧编辑器要用的快照值。
///
/// 以前这些都直接摆在 `element_focused` 的绘制闭包里，两百多行的闭包既没法
/// 单测也读不通；现在按「选区 / 行号 / 拼字下划线 / 光标 / 占位」拆成小函数。
struct EditorFrame {
    text: String,
    cursor: usize,
    anchor: Option<usize>,
    marked: Option<(usize, usize)>,
    scroll_y: f32,
    font_size: f32,
    line_height: f32,
    gutter: bool,
    color: gpui::Hsla,
    text_font: gpui::Font,
    placeholder: String,
    multiline: bool,
    align: Align,
    focused: bool,
    caret_rect: Rc<Cell<Bounds<Pixels>>>,
    hook: Option<InputHook>,
}

impl EditorFrame {}

/// 每一行的起始字节偏移（第 0 行从 0 开始）。
fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

/// 对齐后的左偏移：居中 / 靠右都是「(可用宽 - 文字宽) 的一半或全部」。
fn align_offset(align: Align, avail: f32, width: f32) -> f32 {
    let slack = (avail - width).max(0.0);
    match align {
        Align::Left => 0.0,
        Align::Center => slack / 2.0,
        Align::Right => slack,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTF-16 与字节偏移来回换：汉字 3 字节 1 单元，不能错位。
    #[test]
    fn utf16_offsets_round_trip() {
        let mut editor = Editor::new(false, "");
        editor.set_text("标准M12件");
        // 字节：标0 准3 M6 1 7 2 8 件9；UTF-16 单元：标0 准1 M2 1 3 2 4 件5
        assert_eq!(editor.utf16_to_byte(0), 0);
        assert_eq!(editor.utf16_to_byte(1), 3);
        assert_eq!(editor.utf16_to_byte(2), 6);
        assert_eq!(editor.utf16_to_byte(4), 8);
        assert_eq!(editor.utf16_to_byte(5), 9);
        assert_eq!(editor.byte_to_utf16(6), 2);
        assert_eq!(editor.byte_to_utf16(9), 5);
        assert_eq!(editor.utf16_to_byte(6), editor.text.len());
        // 越界给末尾，不 panic
        assert_eq!(editor.utf16_to_byte(99), editor.text.len());
    }

    /// 拼字：先插标记段，再上屏整段替换，正文里不留拼音残渣。
    #[test]
    fn composing_text_is_replaced_on_commit() {
        let mut editor = Editor::new(false, "");
        editor.insert_text("螺栓");
        editor.replace_marked(None, "luo");
        assert_eq!(editor.text, "螺栓luo");
        assert_eq!(editor.marked, Some((6, 9)));
        editor.replace_range(None, "螺");
        assert_eq!(editor.text, "螺栓螺");
        assert!(editor.marked.is_none());
    }

    /// 拼字中按退格只撤掉拼的那一段。
    #[test]
    fn backspace_drops_composition_first() {
        let mut editor = Editor::new(false, "");
        editor.insert_text("A");
        editor.replace_marked(None, "shuan");
        editor.backspace();
        assert_eq!(editor.text, "A");
    }

    /// 有选区时拼字：选区被替换，而不是插在光标后面。
    #[test]
    fn composition_replaces_selection() {
        let mut editor = Editor::new(false, "");
        editor.insert_text("旧词");
        editor.select_all();
        editor.replace_marked(None, "xin");
        assert_eq!(editor.text, "xin");
        editor.replace_range(None, "新");
        assert_eq!(editor.text, "新");
    }

    /// 单行框不吃换行：粘贴多行会被压成一行。
    #[test]
    fn single_line_flattens_newlines() {
        let mut editor = Editor::new(false, "");
        editor.insert_text("甲\n乙");
        assert_eq!(editor.text, "甲 乙");
        let mut multi = Editor::new(true, "");
        multi.insert_text("甲\n乙");
        assert_eq!(multi.text, "甲\n乙");
    }

    #[test]
    fn align_offsets() {
        assert_eq!(align_offset(Align::Left, 100.0, 40.0), 0.0);
        assert_eq!(align_offset(Align::Center, 100.0, 40.0), 30.0);
        assert_eq!(align_offset(Align::Right, 100.0, 40.0), 60.0);
        // 字比框还宽：不能算出负数（否则文字跑到框外）
        assert_eq!(align_offset(Align::Center, 20.0, 40.0), 0.0);
    }

    /// 鼠标拖选：按下处就是锚点（不能少选一个字），拖到哪选到哪，松手留着。
    #[test]
    fn drag_selection_follows_the_mouse() {
        let mut editor = Editor::new(false, "标准M12件");
        // 点在「M」前面（字节 6）——锚点就该是 6，不是往左退到「准」
        editor.begin_select(6);
        assert_eq!(editor.cursor, 6);
        assert!(editor.selection().is_none(), "只是按下，还没拖");
        editor.extend_select(9);
        assert_eq!(editor.selection(), Some((6, 9)));
        assert_eq!(editor.selected_text().as_deref(), Some("M12"));
        // 往反方向拖：选区照样成立（起点在右、终点在左）
        editor.extend_select(3);
        assert_eq!(editor.selection(), Some((3, 6)));
        editor.end_select();
        assert!(!editor.selecting());
        assert_eq!(editor.selection(), Some((3, 6)), "松手后选区要留着");
    }

    /// 落在汉字中间的偏移要兜到字符边界上，不能 panic（UTF-8 切一半会崩）。
    #[test]
    fn drag_selection_lands_on_char_boundaries() {
        let mut editor = Editor::new(false, "中文");
        editor.begin_select(4); // 「文」的中间
        assert!(editor.text.is_char_boundary(editor.cursor));
        editor.extend_select(1); // 「中」的中间
        assert!(editor.text.is_char_boundary(editor.cursor));
        assert!(editor.selection().is_some());
    }

    /// 光标 / 选区越界时按键不能崩（release 一 panic 整个窗口就没了）。
    ///
    /// 真实崩过：`range end index 4 out of range for slice of length 3` ——
    /// 文本只有 3 字节，光标却停在 4，退格时 `replace_range(3..4)` 直接炸。
    #[test]
    fn out_of_range_offsets_never_panic() {
        let mut editor = Editor::new(false, "abc");
        editor.cursor = 9;
        editor.anchor = Some(8);
        editor.backspace();
        assert!(editor.text.len() <= 3);

        let mut editor = Editor::new(false, "中文");
        editor.cursor = 99;
        editor.anchor = Some(1); // 汉字中间
        editor.backspace();
        assert!(editor.text.is_char_boundary(editor.cursor));
        editor.delete_forward();
        editor.move_h(-1, false);
        editor.move_h(1, true);

        // 拼字段越界也一样：不能让 replace_range 炸
        let mut editor = Editor::new(false, "x");
        editor.marked = Some((2, 8));
        editor.backspace();
        assert_eq!(editor.text, "x");
    }
}

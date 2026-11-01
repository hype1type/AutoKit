//! 工具页（数据页）：左边条目列表，右边按模板渲染的表单。
//!
//! 页面本身是数据（`carre/data/pages/<页名>.json`），侧栏扫目录得到「有哪些页」，
//! 所以加一页不用改 Rust。这一页录什么由它选的模板决定（`tools/template.rs`）。
//!
//! 编辑用「草稿」：选中条目时按模板把值摊进一组 `Editor`，点保存才组装回
//! `Entry` 并落盘。这样编辑过程中不会把半截内容写进文件，Esc 丢掉草稿即可。
//!
//! 焦点用 `FocusTarget::EntryBlock(索引)`：模板的块数是运行期才知道的，
//! 带索引的变体让扁平枚举也能扛住动态表单（一个页面只有一个条目在编辑，
//! 索引与 `draft.blocks` 一一对应）。

use gpui::prelude::*;
use gpui::{div, px, Context, MouseButton, ScrollHandle, SharedString};
use serde_json::{json, Value};

use carre_core::block::{self, Align, BlockDef, BlockKind, BlockWidth, FontScale};
use carre_core::page::{self, Entry, Page, PageMeta};
use carre_core::template::{Level, Problem, TableDef, Template};

use crate::editor::Editor;
use crate::state::{CarreApp, FocusTarget};
use crate::theme;
use crate::tools::parser::TOOL_PARSER;

/// 侧栏里动态页的 id 前缀。`page:制图标准`。
pub const PAGE_PREFIX: &str = "page:";

/// 正在编辑的条目。
pub struct Draft {
    pub id: String,
    pub title: Editor,
    /// 与模板 `blocks` 同序，一个块一个输入框（下拉不用输入框，值在 `selects`）。
    pub blocks: Vec<Editor>,
    /// 下拉块选中的值，与 `blocks` 同序；空串表示没选。
    pub selects: Vec<String>,
    /// 表的列名（表头），一条表一列一个输入框。
    ///
    /// 模板把列定死了，这里只是模板列的快照（不给改）；模板说「列不固定」
    /// 时这几个输入框就是这一条的列定义 —— 改名、增删都只影响这一条。
    pub table_cols: Vec<Editor>,
    /// 表数据：行 × 列，列顺序跟 `table_cols` 一致。
    /// 没有表就是空；编辑时可以加行 / 删行，存盘时按列名写成对象。
    pub table: Vec<Vec<Editor>>,
    /// 这一条的表按哪一列对行。
    ///
    /// 模板没定死行键（不固定的表）时，新建条目这一步才挑；模板定死了这格
    /// 保持空、以模板为准。
    pub key_column: String,
    /// 这一条的表是否整栏（None = 跟随模板默认）。
    pub table_full_width: Option<bool>,
    /// 这一条的表列宽（0 = 跟随模板默认）。
    pub table_col_width: f32,
    /// 这一条的表行高（0 = 跟随模板默认）。
    pub table_row_height: f32,
    /// 这一条的表内容对齐（None = 跟随模板默认）。
    pub table_align: Option<carre_core::template::TableAlign>,
    /// 列宽自适应：每一列都按内容算宽（忽略列宽设置）。
    pub table_auto_width: bool,
    pub is_new: bool,
}

pub struct PageState {
    pub loaded: bool,
    /// 当前打开的页（含全部条目）。
    pub current: Option<Page>,
    /// 当前页用的模板（读不出来就是 None，界面提示去模板页建一个）。
    pub template: Option<Template>,
    /// 侧栏要列出的页。
    pub pages: Vec<PageMeta>,
    /// 列表里选中的条目 id。
    pub active_id: Option<String>,
    pub search: Editor,
    pub draft: Option<Draft>,
    pub problems: Vec<Problem>,
    pub confirm_delete: bool,
    /// 换模板的选择面板开着没有。
    pub template_picker: bool,
    /// 「删除整页」的确认框
    pub confirm_delete_page: bool,
    /// 「新建工具页」向导
    pub wizard: Option<PageWizard>,
    /// 这一条现在是「在改」还是「只看」。
    ///
    /// 录完就锁成只读：改数据是低频动作，误触改掉一条检测记录代价太大。
    /// 想改就点「编辑」，改完再点保存 —— 又变回只读。
    pub editing: bool,

    /// 哪个图片块被临时切到「手动改路径」模式。
    ///
    /// 图片块的正文是路径，但**路径不是给眼睛看的东西** —— 平时只显示缩略图，
    /// 需要粘一个链接 / 改一个错字时才把这个块单独翻回文本模式。
    pub image_path_edit: Option<usize>,

    /// 「标准件」块：正在搜哪个块（下标）、搜索词、候选编号。
    ///
    /// 搜索框是**共用**的一个：同一时刻只可能在一个块里打字，按块存会让
    /// 每个块各背一个 Editor，切来切去还得记谁有焦点。
    pub parts_index: Option<usize>,
    pub parts_search: Editor,
    pub parts_hits: Vec<String>,

    /// 下拉块「＋ 新值」：块下标 + 输入框（确认后加进候选并选中）。
    pub select_new: Option<(usize, Editor)>,

    /// 日期块的小日历：正在给第几个块挑日子 + 翻到的年月。
    pub date_pick: Option<DatePick>,

    /// 「导出 / 导入」小菜单开着没有。
    pub export_menu: bool,

    /// 表里点中的那一行（只读态用来高亮；换条目/换页就清掉）。
    ///
    /// 一页尺寸表动辄十几行，看的时候总得知道「我现在说的是哪一行」。
    pub table_row: Option<usize>,
    /// 表里点中的那一列：和 `table_row` 一起组成「十字高亮」。
    pub table_col: Option<usize>,

    /// 「改名」弹层：正在给哪一页改名（空 = 没有这一页 / 没开）。
    pub rename: Option<(String, Editor)>,

    /// 标准件块右栏正在看哪一件（型号）。空 = 看列表最后一件。
    pub parts_pick: Option<String>,

    /// 表那块自己滚：拿着它可以画一条真的滚动条（gpui 0.2 不画条），
    /// 也能记住滚到哪 —— 加一行/删一行之后视图不会跳回顶上。
    pub table_scroll: ScrollHandle,

    /// 螺纹名称生成器：件名 / 公称直径 / 挑中的螺距。
    pub thread_noun: Editor,
    pub thread_dia: Editor,
    pub thread_pitch: String,
    /// 上一次自动填进去的件名：件名跟它一样时才允许跟着换件自动变
    /// （用户手工改过就不再覆盖）。
    pub thread_last_name: String,
    /// 公称直径是哪一件自动解析出来的（型号），以及当时填进去的值。
    ///
    /// 有了这两个才能分清「这格是自动填的」还是「用户手改的纠错值」：
    /// 手改过就不覆盖，换了件才重新按新型号解析。
    pub thread_dia_model: String,
    pub thread_dia_auto: String,
    /// 单条导入撞了相同条目：弹「覆盖 / 跳过」确认框之前先存这里。
    ///
    /// 相同条目可能不止一条（同内容重复录过几遍），列表用滚动条显示，
    /// 用户看清了再决定覆盖还是跳过。
    pub import_conflict: Option<ImportConflict>,
}

/// 单条导入撞车：待导入的条目 + 页里跟它相同的那几条。
#[derive(Clone)]
pub struct ImportConflict {
    /// 待导入的条目。
    pub entry: carre_core::page::Entry,
    /// 页里相同条目的标题（供列表显示；下标在决定覆盖时再算一次）。
    pub duplicates: Vec<String>,
}

/// 日期块的小日历状态。
///
/// 只记「哪个块 + 翻到哪个月」：挑中的那一天直接写进那个块的输入框，
/// 不另存一份值 —— 数据只有一个来源，免得两处对不上。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePick {
    pub block: usize,
    pub year: i32,
    /// 1..=12
    pub month: u32,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            loaded: false,
            current: None,
            template: None,
            pages: Vec::new(),
            active_id: None,
            search: Editor::new(false, "").with_placeholder("搜标题"),
            draft: None,
            problems: Vec::new(),
            confirm_delete: false,
            template_picker: false,
            confirm_delete_page: false,
            wizard: None,
            image_path_edit: None,
            parts_index: None,
            parts_search: Editor::new(false, "").with_placeholder("输入编号或名称，如 Q3 / 螺栓"),
            parts_hits: Vec::new(),
            select_new: None,
            date_pick: None,
            export_menu: false,
            table_row: None,
            table_col: None,
            rename: None,
            parts_pick: None,
            table_scroll: ScrollHandle::new(),
            thread_noun: Editor::new(false, "").with_placeholder("件名，如 螺母"),
            thread_dia: Editor::new(false, "M5").with_placeholder("M5"),
            thread_pitch: String::new(),
            thread_last_name: String::new(),
            thread_dia_model: String::new(),
            thread_dia_auto: String::new(),
            import_conflict: None,
            editing: false,
        }
    }
}

impl PageState {
    /// 这个块在表单里要不要多行输入（长文本、图片/链接列表）。
    pub fn is_multiline(&self, index: usize) -> bool {
        self.template
            .as_ref()
            .and_then(|t| t.blocks.get(index))
            .map(|b| b.kind.is_multiline() || b.kind.is_list())
            .unwrap_or(false)
    }

    /// 换条目 / 换页 / 存盘之后，把「正在搜标准件」「正在新增下拉值」清掉。
    fn reset_transient(&mut self) {
        self.parts_index = None;
        self.parts_hits.clear();
        self.parts_search.clear();
        self.select_new = None;
        self.date_pick = None;
        self.table_row = None;
        self.table_col = None;
        self.parts_pick = None;
    }

    /// 当前页的模板是不是「随工具页锁定」。
    pub fn template_locked(&self) -> bool {
        self.template.as_ref().map(|t| t.locked).unwrap_or(false)
    }
}

/// 把自动解析出来的公称直径写进螺纹区（纯逻辑，方便单测）。
///
/// 规则（「手动填写＝纠错」）：
/// - 换了一件：一律按新型号填，之前的纠错只对那一件有效；
/// - 还是这一件：只在「没被改过」时跟着新解析值走，改过就留着；
/// - 解析不出直径（型号里没有尺寸代号）：一个字都不动。
fn apply_auto_dia(page: &mut PageState, model: &str, auto: Option<String>) -> Option<bool> {
    let model = model.trim();
    let auto = auto?;
    let current = page.thread_dia.text.trim().to_string();
    let other_model = !page.thread_dia_model.eq_ignore_ascii_case(model);
    let untouched = current.is_empty() || current == page.thread_dia_auto;
    if other_model || (untouched && current != auto) {
        page.thread_dia.set_text(&auto);
        page.thread_dia_model = model.to_string();
        page.thread_dia_auto = auto.clone();
    }
    // 同一件、而且用户在这一件上手改过：留着他的纠错值
    Some(page.thread_dia.text.trim() != auto)
}

/// 把草稿组装成条目。空的块不写键（`Entry::set` 会删掉空值）。
fn draft_to_entry(draft: &Draft, template: &Template) -> Entry {
    let mut entry = Entry {
        id: draft.id.clone(),
        title: draft.title.text.trim().to_string(),
        ..Entry::default()
    };
    for (index, block) in template.blocks.iter().enumerate() {
        // 小标题 / 分隔线只是排版，不落数据
        if !block.kind.is_input() {
            continue;
        }
        let text = draft
            .blocks
            .get(index)
            .map(|e| e.text.clone())
            .unwrap_or_default();
        entry.set(&block.key, block_value(block, draft, index, &text));
    }

    if let Some(def) = template.table.as_ref() {
        fill_table(&mut entry, draft, def);
    }
    entry
}

/// 一个块的值：选择 / 数字 / 列表（图片、链接、标准件）/ 纯文本。
fn block_value(block: &BlockDef, draft: &Draft, index: usize, text: &str) -> Value {
    match block.kind {
        BlockKind::Select => {
            let picked = draft.selects.get(index).cloned().unwrap_or_default();
            if picked.trim().is_empty() {
                Value::Null
            } else {
                json!(picked.trim())
            }
        }
        BlockKind::Number => {
            let raw = text.trim();
            if raw.is_empty() {
                Value::Null
            } else if let Ok(number) = raw.parse::<f64>() {
                // 能转数就存数（排序、右对齐都靠它）；转不了保留原文
                // （「由工艺控制」这种写法是真实存在的，不能拦）
                json!(number)
            } else {
                json!(raw)
            }
        }
        BlockKind::Image | BlockKind::Link | BlockKind::Parts => {
            let list: Vec<String> = text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                // 图片一律存成相对路径：手粘进来的绝对路径在这一步落地成
                // `media/<页名>/x.png`（文件不在就原样留着，让人看见错）
                .map(|line| {
                    if block.kind == BlockKind::Image {
                        carre_core::media::normalize(line)
                    } else {
                        line.to_string()
                    }
                })
                .filter(|line| !line.is_empty())
                .collect();
            if list.is_empty() {
                Value::Null
            } else {
                json!(list)
            }
        }
        _ => {
            if text.trim().is_empty() {
                Value::Null
            } else {
                json!(text)
            }
        }
    }
}

/// 表：列先定下来（模板固定的用模板的，列不固定的用这一条自己的），
/// 再按列名把每行摊成对象；整行全空的跳过。
fn fill_table(entry: &mut Entry, draft: &Draft, def: &TableDef) {
    let open = def.columns_open();
    let columns = if open {
        table_columns_from_names(
            draft
                .table_cols
                .iter()
                .map(|editor| editor.text.clone())
                .collect(),
        )
    } else {
        def.columns.clone()
    };
    // 列不固定才把列写进条目；模板固定列时留空，改模板能一次改到所有条目
    entry.table_columns = if open { columns.clone() } else { Vec::new() };
    // 行键：模板定死了就用模板的，模板留空 / 列不固定就用这一条自己挑的那一列
    entry.key_column = if def.key_fixed() {
        String::new()
    } else if columns.iter().any(|c| c.key == draft.key_column.trim()) {
        draft.key_column.trim().to_string()
    } else {
        String::new()
    };
    let mut rows: Vec<Value> = Vec::new();
    for row in &draft.table {
        let mut object = serde_json::Map::new();
        let mut any = false;
        for (col, column) in columns.iter().enumerate() {
            let text = row
                .get(col)
                .map(|editor| editor.text.trim().to_string())
                .unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            any = true;
            let value = if column.kind.trim() == "数值" {
                text.parse::<f64>()
                    .map(|number| json!(number))
                    .unwrap_or_else(|_| json!(text))
            } else {
                json!(text)
            };
            object.insert(column.key.clone(), value);
        }
        if any {
            rows.push(Value::Object(object));
        }
    }
    entry.table = if rows.is_empty() {
        None
    } else {
        Some(json!({ "行": rows }))
    };
    // 这一条自己的展示偏好：None/0 不写（等于跟随模板），用户改过才落进文件
    entry.table_full_width = draft.table_full_width;
    entry.table_col_width = draft.table_col_width;
    entry.table_row_height = draft.table_row_height;
    entry.table_align = draft.table_align;
    entry.table_auto_width = draft.table_auto_width;
}

/// 列名 → 列定义：键就是列名本身，重名的自动加序号（同一行里两列同名会互相盖掉）。
fn table_columns_from_names(names: Vec<String>) -> Vec<carre_core::template::ColumnDef> {
    let mut out: Vec<carre_core::template::ColumnDef> = Vec::new();
    for raw in names {
        let name = raw.trim();
        if name.is_empty() {
            continue;
        }
        let mut key = name.to_string();
        let mut n = 2;
        while out.iter().any(|c| c.key == key) {
            key = format!("{name}{n}");
            n += 1;
        }
        out.push(carre_core::template::ColumnDef {
            // 重名时键加序号保证唯一，但表头还显示原来那个名字
            header: if key == name {
                Vec::new()
            } else {
                vec![name.to_string()]
            },
            key,
            ..Default::default()
        });
    }
    out
}

/// 按块的排版声明造一个输入框：字体、字号、对齐、加粗都跟着模板走。
///
/// 输入框是「同一份东西」，所以对齐/字号在造草稿时就定好，
/// 渲染时不用再改 —— 不然每帧重建 Editor 会把光标位置丢掉。
fn block_editor(block: &BlockDef, text: &str) -> Editor {
    let multiline = block.kind.is_multiline() || block.kind.is_list();
    let mut editor = Editor::new(multiline, text);
    // 表单输入框不要行号：那是给编号/正文那类「看行」的输入区用的
    editor.gutter = false;
    editor.family = SharedString::from(theme::FONT_UI);
    editor.font_size = block.size.px();
    editor.line_height = if multiline {
        block.size.px() + 8.0
    } else {
        (block.size.px() + 7.0).max(18.0)
    };
    editor.align = block.align;
    editor.bold = block.bold;
    editor
}

/// 从条目摊成草稿：值按块类型摊进输入框。
fn draft_of(entry: &Entry, template: &Template) -> Draft {
    let mut blocks = Vec::with_capacity(template.blocks.len());
    let mut selects = Vec::with_capacity(template.blocks.len());
    for block in &template.blocks {
        let value = entry.value(&block.key);
        let text = match block.kind {
            // 图片：老数据里可能是绝对路径或 `carre/data/...`，打开时就换成
            // `media/<页名>/x.png`，存一次就彻底干净了
            BlockKind::Image => block::as_texts(value)
                .iter()
                .map(|stored| carre_core::media::normalize(stored))
                .filter(|stored| !stored.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
            BlockKind::Link | BlockKind::Parts => block::as_texts(value).join("\n"),
            _ => block::as_text(value),
        };
        blocks.push(block_editor(block, &text));
        selects.push(if block.kind == BlockKind::Select {
            block::as_text(value)
        } else {
            String::new()
        });
    }
    let mut title = Editor::new(false, &entry.title);
    title.family = SharedString::from(theme::FONT_UI);
    title.font_size = 17.0;
    title.line_height = 24.0;
    title.bold = true;
    // 表：先定列（模板固定的用模板的，列不固定的用这一条自己的），
    // 再按列把每行摊成输入框（只读时用不到，但编辑时现成）
    let (table_cols, table) = match template.table.as_ref() {
        Some(_) => {
            let columns = entry.effective_columns(Some(template));
            let cols = columns
                .iter()
                .map(|column| table_col_editor(&column.header_text()))
                .collect::<Vec<_>>();
            let rows = entry
                .table
                .as_ref()
                .and_then(|value| value.get("行"))
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .map(|row| {
                            columns
                                .iter()
                                .map(|column| {
                                    let text = row
                                        .get(&column.key)
                                        .map(|value| block::as_text(Some(value)))
                                        .unwrap_or_default();
                                    table_cell_editor(&text)
                                })
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            (cols, rows)
        }
        None => (Vec::new(), Vec::new()),
    };
    Draft {
        id: entry.id.clone(),
        title,
        blocks,
        selects,
        table_cols,
        table,
        // 模板没定行键时，把这一条自己挑的那列带进草稿（换条目时跟着变）
        key_column: template
            .table
            .as_ref()
            .filter(|def| !def.key_fixed())
            .map(|_| entry.key_column.clone())
            .unwrap_or_default(),
        // 表的展示偏好：这一条自己定过就带进草稿，没定过（None / 0）就留空，
        // 渲染时再退回模板默认。
        table_full_width: entry.table_full_width,
        table_col_width: entry.table_col_width,
        table_row_height: entry.table_row_height,
        table_align: entry.table_align,
        table_auto_width: entry.table_auto_width,
        is_new: false,
    }
}

/// 表头那一格（列名）的输入框：比数据格略小，但一眼看得出是「列名」。
fn table_col_editor(text: &str) -> Editor {
    let mut editor = Editor::new(false, text);
    editor.gutter = false;
    editor.family = SharedString::from(theme::FONT_UI);
    editor.font_size = 11.0;
    editor.line_height = 18.0;
    editor.bold = true;
    editor
}

/// 表里一个单元格的输入框：比正文小一号，紧凑排。
fn table_cell_editor(text: &str) -> Editor {
    let mut editor = Editor::new(false, text);
    editor.gutter = false;
    editor.family = SharedString::from(theme::FONT_UI);
    editor.font_size = 12.0;
    editor.line_height = 20.0;
    editor
}

/// 从一串人写的东西里认出年月（和日）：
/// `2026-10-28`、`2026/10/28`、`2026年10月28日`、`20261028`、`2026-10` 都认。
///
/// 为什么自己抠数字而不是 `NaiveDate::parse_from_str`：日期块里的值是手填的，
/// 从来五花八门（还有「2026.10.28」）。解析只为了「日历打开时翻到哪个月」，
/// 认不出就当没填，绝不因为格式怪就报错拦人。
pub fn parse_date_parts(text: &str) -> Option<(i32, u32, Option<u32>)> {
    let mut numbers: Vec<u32> = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            numbers.push(current.parse().ok()?);
            current.clear();
        }
    }
    if !current.is_empty() {
        numbers.push(current.parse().ok()?);
    }
    // `20261028` 这种连写的：拆成 4 + 2 + 2
    if numbers.len() == 1 {
        let digits = numbers[0];
        let raw: String = digits.to_string();
        if raw.len() == 8 {
            numbers = vec![
                raw[0..4].parse().ok()?,
                raw[4..6].parse().ok()?,
                raw[6..8].parse().ok()?,
            ];
        }
    }
    let year = *numbers.first()? as i32;
    if !(1900..=2200).contains(&year) {
        return None;
    }
    let month = numbers.get(1).copied().unwrap_or(1);
    if !(1..=12).contains(&month) {
        return None;
    }
    let day = numbers.get(2).copied().filter(|day| (1..=31).contains(day));
    Some((year, month, day))
}

/// 一个月的天数（含闰年）。
pub fn month_days(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first = chrono::NaiveDate::from_ymd_opt(year, month, 1);
    let next = chrono::NaiveDate::from_ymd_opt(next_year, next_month, 1);
    match (first, next) {
        (Some(first), Some(next)) => (next - first).num_days().max(1) as u32,
        _ => 30,
    }
}

/// 这个月 1 号是周几（周一 = 0），日历前面要留几个空格。
pub fn month_offset(year: i32, month: u32) -> u32 {
    use chrono::Datelike;
    chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .map(|date| date.weekday().num_days_from_monday())
        .unwrap_or(0)
}

/// 把块切成「行」：相邻的两个半栏块并排，整栏 / 小标题 / 分隔线独占一行。
fn group_blocks(blocks: &[BlockDef]) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut pending: Option<usize> = None;
    for (index, block) in blocks.iter().enumerate() {
        let half = block.is_input() && block.width == BlockWidth::Half;
        if !half {
            // 独占一行：先把挂着的半栏收尾，顺序才不乱
            if let Some(first) = pending.take() {
                rows.push(vec![first]);
            }
            rows.push(vec![index]);
        } else if let Some(first) = pending.take() {
            rows.push(vec![first, index]);
        } else {
            pending = Some(index);
        }
    }
    if let Some(first) = pending {
        rows.push(vec![first]);
    }
    rows
}

/// 「随页锁定」的小徽标。
fn locked_badge() -> gpui::Div {
    div()
        .px_2()
        .py(px(1.))
        .rounded_sm()
        .bg(theme::c(theme::ACCENT_SOFT))
        .text_size(px(10.5))
        .text_color(theme::c(theme::ACCENT))
        .child("🔒 模板随页锁定")
}

mod entry;
mod export;
mod overlays;
mod page_ops;
mod parts;
mod parts_ops;
mod render;
mod table_ops;
mod wizard;

use wizard::PageWizard;

impl CarreApp {
    // ------------------------------------------------------------------
    // 打开 / 选择
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 导出 / 导入
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 单条目导出 / 导入
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 只读态里「点一下能到别处」的两处：标准件 → 目录，链接 → 浏览器
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 日期块：小日历
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 给工具页改名
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 保存 / 删除
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 标准件块：左搜型号、右看规格、螺纹名称
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 下拉块：临时加一个新候选值
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // 表：加行 / 删行（单元格本身是普通输入框）
    // ------------------------------------------------------------------
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 日期块里的值是手写的：常见几种写法都要认得出「年月」，
    /// 认不出就当没填（弹出日历从今天开始），绝不因为格式怪就报错。
    #[test]
    fn date_text_parses_in_common_shapes() {
        assert_eq!(parse_date_parts("2026-10-28"), Some((2026, 10, Some(28))));
        assert_eq!(parse_date_parts("2026/10/28"), Some((2026, 10, Some(28))));
        assert_eq!(parse_date_parts("2026.10.28"), Some((2026, 10, Some(28))));
        assert_eq!(
            parse_date_parts("2026年10月28日"),
            Some((2026, 10, Some(28)))
        );
        assert_eq!(parse_date_parts("20261028"), Some((2026, 10, Some(28))));
        // 只写到月也能翻到那个月
        assert_eq!(parse_date_parts("2026-10"), Some((2026, 10, None)));
        assert_eq!(parse_date_parts(""), None);
        assert_eq!(parse_date_parts("待定"), None);
        // 年月明显不对的不许当成日期
        assert_eq!(parse_date_parts("13-45"), None);
        assert_eq!(parse_date_parts("100-01"), None);
    }

    /// 月历：闰年 2 月 29 天，4 月 30 天；1 号是周几要跟真实日历对得上。
    #[test]
    fn month_grid_matches_calendar() {
        assert_eq!(month_days(2024, 2), 29, "2024 是闰年");
        assert_eq!(month_days(2025, 2), 28);
        assert_eq!(month_days(2026, 4), 30);
        assert_eq!(month_days(2026, 12), 31);
        // 2026-10-01 是周四 → 周一为 0 时偏移 3
        assert_eq!(month_offset(2026, 10), 3);
        // 2026-11-01 是周日 → 偏移 6
        assert_eq!(month_offset(2026, 11), 6);
    }

    /// 公称直径的自动填充 / 手改纠错：换件才覆盖，同一件上手改过就保留。
    #[test]
    fn auto_diameter_fills_and_respects_manual_fix() {
        let mut page = PageState::default();
        page.thread_dia.clear();

        // 第一次：按型号解析，填进去并标成「自动」
        assert_eq!(
            apply_auto_dia(&mut page, "Q3240510T13F61", Some("M5".into())),
            Some(false)
        );
        assert_eq!(page.thread_dia.text.trim(), "M5");

        // 同一件：解析值没变，不动
        assert_eq!(
            apply_auto_dia(&mut page, "Q3240510T13F61", Some("M5".into())),
            Some(false)
        );
        assert_eq!(page.thread_dia.text.trim(), "M5");

        // 用户手改成 M6（纠错）：同一件再同步不能把它冲掉
        page.thread_dia.set_text("M6");
        assert_eq!(
            apply_auto_dia(&mut page, "Q3240510T13F61", Some("M5".into())),
            Some(true)
        );
        assert_eq!(page.thread_dia.text.trim(), "M6");

        // 换到另一件：纠错只对上一件有效，按新型号重填
        assert_eq!(
            apply_auto_dia(&mut page, "Q3241016T13F61", Some("M10".into())),
            Some(false)
        );
        assert_eq!(page.thread_dia.text.trim(), "M10");

        // 解析不出直径：一个字都不动
        assert_eq!(apply_auto_dia(&mut page, "Q126", None), None);
        assert_eq!(page.thread_dia.text.trim(), "M10");
    }

    /// 列名 → 列定义：空名跳过，重名自动加序号（同一行里两列同名会互相盖掉值）。
    #[test]
    fn table_columns_dedupe_names() {
        let cols = table_columns_from_names(vec![
            "规格".to_string(),
            "".to_string(),
            "  单价 ".to_string(),
            "规格".to_string(),
        ]);
        assert_eq!(cols.len(), 3);
        assert_eq!(cols[0].key, "规格");
        assert_eq!(cols[1].key, "单价");
        assert_eq!(cols[2].key, "规格2");
        // 表头还显示原来那个名字，不让人看见「规格2」这种内部键
        assert_eq!(cols[2].header_text(), "规格");
    }
}

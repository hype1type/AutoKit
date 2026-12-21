//! 配置 / 历史库 / 录入标记的持久化。
//!
//! 约定：
//! - 所有从磁盘读到的数据都做类型校验，畸形内容回退默认值，绝不 panic；
//! - 历史库与标记一律以**归一化编号**为键；
//! - 写盘返回 `Result<(), String>`，由界面层决定提示文案。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::constants::{all_fields, DEFAULT_FIELDS};
use crate::parser::normalize_code;
use crate::paths;

fn as_bool(value: Option<&Value>, default: bool) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(default),
        Some(Value::String(s)) => matches!(
            s.trim().to_lowercase().as_str(),
            "1" | "true" | "yes" | "y" | "on"
        ),
        _ => default,
    }
}

fn as_str(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn as_int(value: Option<&Value>, default: i64) -> i64 {
    match value {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(default),
        Some(Value::String(s)) => s.trim().parse::<i64>().unwrap_or(default),
        _ => default,
    }
}

fn as_f32(value: Option<&Value>, default: f32) -> f32 {
    let parsed = match value {
        Some(Value::Number(n)) => n.as_f64().map(|f| f as f32),
        Some(Value::String(s)) => s.trim().parse::<f32>().ok(),
        _ => None,
    };
    match parsed {
        Some(f) if f.is_finite() => f,
        _ => default,
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_json(path: &Path, data: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    // 先写临时文件再改名，避免写一半留下损坏的 JSON。
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// 窗口几何 `宽x高+X+Y`（坐标可为负，支持多显示器）。
///
/// 等价于 `^\d+x\d+[+-]-?\d+[+-]-?\d+$`。
fn valid_geometry(text: &str) -> bool {
    let t = text.trim();
    let Some(xpos) = t.find('x') else {
        return false;
    };
    let (width, rest) = t.split_at(xpos);
    if width.is_empty() || !width.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let rest = &rest[1..];
    let height_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if height_len == 0 {
        return false;
    }
    let mut rest = &rest[height_len..];
    for _ in 0..2 {
        let bytes = rest.as_bytes();
        if bytes.is_empty() || (bytes[0] != b'+' && bytes[0] != b'-') {
            return false;
        }
        rest = &rest[1..];
        if rest.starts_with('-') {
            rest = &rest[1..];
        }
        let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        rest = &rest[digits..];
    }
    rest.is_empty()
}

/// 目录工具两栏比例的合法区间与默认值（左边「标准件图片」占多少）。
pub const SPLIT_MIN: f32 = 0.15;
pub const SPLIT_MAX: f32 = 0.85;
pub const SPLIT_DEFAULT: f32 = 0.40;

/// 标准件目录左栏里「选型夹」占的高度比例（占左栏高度的百分比）。
///
/// 选型常在挑件时一边收一边比，有人要它矮（多看几行目录），有人要它高
/// （一次看全三格代号）。写字不如给个滑杆式的一档档调，调完记进 config。
pub const PICK_RATIO_MIN: f32 = 0.10;
pub const PICK_RATIO_MAX: f32 = 0.60;
pub const PICK_RATIO_DEFAULT: f32 = 0.26;
/// 解析工具输入栏宽度区间与默认值。
pub const INPUT_WIDTH_MIN: f32 = 240.0;
pub const INPUT_WIDTH_MAX: f32 = 900.0;
pub const INPUT_WIDTH_DEFAULT: f32 = 430.0;

/// 界面配色方案的可选值（与前端 `ui/ui/colorSchemes.ts` 的 id 一一对应）。
pub const COLOR_SCHEMES: [&str; 6] = ["blue", "teal", "purple", "amber", "green", "slate"];
pub const COLOR_SCHEME_DEFAULT: &str = "blue";

/// 认不出的配色名一律回到默认蓝：手改坏配置不能把界面变成无色。
pub fn normalize_color_scheme(text: &str) -> String {
    let id = text.trim().to_lowercase();
    if COLOR_SCHEMES.contains(&id.as_str()) {
        id
    } else {
        COLOR_SCHEME_DEFAULT.to_string()
    }
}

/// 外壳界面状态（config.json 的 ui 段）。
#[derive(Debug, Clone)]
pub struct UiState {
    pub input_pane_visible: bool,
    pub window_topmost: bool,
    pub floating_ball: bool,
    pub geometry: String,
    pub active_tool: String,
    pub floating_ball_position: Option<(i32, i32)>,
    /// 目录工具两栏的宽度比例（左栏占比，0.15~0.85）。
    /// 拖分隔条或「设置」里都能改，改完立刻写回配置。
    pub catalog_split: f32,
    /// 选型夹占左栏的高度比例（0.10~0.60）。
    pub pick_ratio: f32,
    /// 解析工具输入栏宽度（像素）。
    pub parser_input_width: f32,
    /// 剪贴板监听：开着时轮询剪贴板，复制到一个编号就自动查（替代原版悬浮球）。
    pub clipboard_watch: bool,
    /// 深色主题（看图时白底黑线的扫描件在深色背景上更省眼）。
    pub theme_dark: bool,
    /// 配色方案 id（blue / teal / purple / amber / green / slate）。
    pub color_scheme: String,
    /// 启动时把窗口放到**鼠标所在那块显示器**的正中间。
    ///
    /// 多屏用户的痛点：软件上次关在副屏，这次人在主屏工作，双击后窗口开在
    /// 看不见的那块屏上。开着这个就不再有这个问题；关掉则回到「记住上次位置」。
    pub follow_cursor: bool,
    /// 未知键原样保留（向前兼容）。
    pub extra: BTreeMap<String, Value>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            input_pane_visible: true,
            window_topmost: false,
            floating_ball: true,
            geometry: String::new(),
            active_tool: String::new(),
            floating_ball_position: None,
            catalog_split: SPLIT_DEFAULT,
            pick_ratio: PICK_RATIO_DEFAULT,
            parser_input_width: INPUT_WIDTH_DEFAULT,
            clipboard_watch: false,
            theme_dark: false,
            color_scheme: COLOR_SCHEME_DEFAULT.to_string(),
            follow_cursor: true,
            extra: BTreeMap::new(),
        }
    }
}

impl UiState {
    pub fn from_value(value: Option<&Value>) -> Self {
        let mut state = UiState::default();
        let Some(Value::Object(obj)) = value else {
            return state;
        };
        state.input_pane_visible = as_bool(obj.get("input_pane_visible"), true);
        state.window_topmost = as_bool(obj.get("window_topmost"), false);
        state.floating_ball = as_bool(obj.get("floating_ball"), true);
        let geometry = as_str(obj.get("geometry"));
        state.geometry = if valid_geometry(&geometry) {
            geometry
        } else {
            String::new()
        };
        state.active_tool = as_str(obj.get("active_tool")).trim().to_string();
        if let Some(Value::Array(pos)) = obj.get("floating_ball_position") {
            if pos.len() == 2 {
                if let (Some(x), Some(y)) = (pos[0].as_i64(), pos[1].as_i64()) {
                    state.floating_ball_position = Some((x as i32, y as i32));
                }
            }
        }
        state.catalog_split =
            as_f32(obj.get("catalog_split"), SPLIT_DEFAULT).clamp(SPLIT_MIN, SPLIT_MAX);
        state.pick_ratio =
            as_f32(obj.get("pick_ratio"), PICK_RATIO_DEFAULT).clamp(PICK_RATIO_MIN, PICK_RATIO_MAX);
        state.parser_input_width = as_f32(obj.get("parser_input_width"), INPUT_WIDTH_DEFAULT)
            .clamp(INPUT_WIDTH_MIN, INPUT_WIDTH_MAX);
        state.clipboard_watch = as_bool(obj.get("clipboard_watch"), false);
        state.theme_dark = as_bool(obj.get("theme_dark"), false);
        state.color_scheme = normalize_color_scheme(&as_str(obj.get("color_scheme")));
        // 缺省 true：老 config 里没有这个键，升级上来的人应当直接受益
        state.follow_cursor = as_bool(obj.get("follow_cursor"), true);
        let known = [
            "input_pane_visible",
            "window_topmost",
            "floating_ball",
            "geometry",
            "active_tool",
            "floating_ball_position",
            "catalog_split",
            "pick_ratio",
            "parser_input_width",
            "clipboard_watch",
            "theme_dark",
            "color_scheme",
            "follow_cursor",
        ];
        for (k, v) in obj {
            if !known.contains(&k.as_str()) {
                state.extra.insert(k.clone(), v.clone());
            }
        }
        state
    }

    pub fn to_value(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("input_pane_visible".into(), json!(self.input_pane_visible));
        obj.insert("window_topmost".into(), json!(self.window_topmost));
        obj.insert("floating_ball".into(), json!(self.floating_ball));
        obj.insert("geometry".into(), json!(self.geometry));
        obj.insert("active_tool".into(), json!(self.active_tool));
        obj.insert("catalog_split".into(), json!(self.catalog_split));
        obj.insert("pick_ratio".into(), json!(self.pick_ratio));
        obj.insert("parser_input_width".into(), json!(self.parser_input_width));
        obj.insert("clipboard_watch".into(), json!(self.clipboard_watch));
        obj.insert("theme_dark".into(), json!(self.theme_dark));
        obj.insert("color_scheme".into(), json!(self.color_scheme));
        obj.insert("follow_cursor".into(), json!(self.follow_cursor));
        if let Some((x, y)) = self.floating_ball_position {
            obj.insert("floating_ball_position".into(), json!([x, y]));
        }
        for (k, v) in &self.extra {
            obj.entry(k.clone()).or_insert_with(|| v.clone());
        }
        Value::Object(obj)
    }
}

/// config.json 的结构化内容。
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub order: Option<Vec<String>>,
    pub checked: BTreeMap<String, bool>,
    pub enable_dup_check: bool,
    pub auto_add_history: bool,
    pub ui: UiState,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            order: None,
            checked: BTreeMap::new(),
            enable_dup_check: true,
            auto_add_history: true,
            ui: UiState::default(),
        }
    }
}

impl AppConfig {
    /// 字段顺序（补齐新增字段，剔除已不存在的字段）。
    pub fn field_order(&self) -> Vec<String> {
        let all = all_fields();
        let mut order: Vec<String> = Vec::new();
        if let Some(raw) = &self.order {
            for f in raw {
                if all.contains(&f.as_str()) && !order.contains(f) {
                    order.push(f.clone());
                }
            }
        }
        for f in all {
            if !order.iter().any(|x| x == f) {
                order.push(f.to_string());
            }
        }
        order
    }

    /// 勾选状态（未记录的字段按默认字段集决定）。
    pub fn checked_fields(&self) -> BTreeMap<String, bool> {
        let mut out = BTreeMap::new();
        for f in all_fields() {
            let value = self
                .checked
                .get(f)
                .copied()
                .unwrap_or_else(|| DEFAULT_FIELDS.contains(&f));
            out.insert(f.to_string(), value);
        }
        out
    }

    /// 当前勾选且按顺序排列的输出字段。
    pub fn selected_fields(&self) -> Vec<String> {
        let checked = self.checked_fields();
        self.field_order()
            .into_iter()
            .filter(|f| checked.get(f).copied().unwrap_or(false))
            .collect()
    }
}

pub struct ConfigManager {
    pub path: PathBuf,
}

impl Default for ConfigManager {
    fn default() -> Self {
        Self {
            path: paths::config_file(),
        }
    }
}

impl ConfigManager {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn load(&self) -> AppConfig {
        let Some(Value::Object(obj)) = read_json(&self.path) else {
            return AppConfig::default();
        };

        let is_legacy =
            !obj.contains_key("order") && !obj.contains_key("checked") && !obj.contains_key("ui");
        if is_legacy {
            let mut cfg = AppConfig::default();
            for (k, v) in &obj {
                cfg.checked.insert(k.clone(), as_bool(Some(v), false));
            }
            return cfg;
        }

        let mut cfg = AppConfig::default();
        if let Some(Value::Array(raw)) = obj.get("order") {
            let order: Vec<String> = raw
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            if !order.is_empty() {
                cfg.order = Some(order);
            }
        }
        if let Some(Value::Object(checked)) = obj.get("checked") {
            let reserved = [
                "order",
                "checked",
                "ui",
                "enable_dup_check",
                "auto_add_history",
            ];
            for (k, v) in checked {
                if !reserved.contains(&k.as_str()) {
                    cfg.checked.insert(k.clone(), as_bool(Some(v), false));
                }
            }
        }
        cfg.enable_dup_check = as_bool(obj.get("enable_dup_check"), true);
        cfg.auto_add_history = as_bool(obj.get("auto_add_history"), true);
        cfg.ui = UiState::from_value(obj.get("ui"));
        cfg
    }

    pub fn save(
        &self,
        order: &[String],
        checked: &BTreeMap<String, bool>,
        enable_dup_check: bool,
        auto_add_history: bool,
        ui: &UiState,
    ) -> Result<(), String> {
        let checked_obj: Map<String, Value> =
            checked.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        let data = json!({
            "order": order,
            "checked": Value::Object(checked_obj),
            "enable_dup_check": enable_dup_check,
            "auto_add_history": auto_add_history,
            "ui": ui.to_value(),
        });
        write_json(&self.path, &data)
    }

    /// 只更新 ui 段，保留其余配置（窗口关闭 / 状态变化时用）。
    pub fn save_ui(&self, ui: &UiState) -> Result<(), String> {
        let mut data = read_json(&self.path).unwrap_or_else(|| json!({}));
        if !data.is_object() {
            data = json!({});
        }
        if let Value::Object(obj) = &mut data {
            obj.insert("ui".into(), ui.to_value());
        }
        write_json(&self.path, &data)
    }
}

// ---------------------------------------------------------------------------
// 历史编号库
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Default)]
pub struct HistoryEntry {
    pub count: i64,
    pub first: String,
    pub last: String,
}

pub struct HistoryManager {
    pub path: PathBuf,
    pub history: BTreeMap<String, HistoryEntry>,
}

impl Default for HistoryManager {
    fn default() -> Self {
        Self {
            path: paths::history_file(),
            history: BTreeMap::new(),
        }
    }
}

impl HistoryManager {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            history: BTreeMap::new(),
        }
    }

    pub fn load(&mut self) {
        self.history.clear();
        let Some(Value::Object(obj)) = read_json(&self.path) else {
            return;
        };
        for (code, info) in obj {
            let entry = match info {
                Value::Object(ref map) => HistoryEntry {
                    count: as_int(map.get("count"), 1).max(1),
                    first: as_str(map.get("first")),
                    last: as_str(map.get("last")),
                },
                _ => HistoryEntry {
                    count: 1,
                    first: String::new(),
                    last: String::new(),
                },
            };
            let key = normalize_code(&code);
            match self.history.get_mut(&key) {
                Some(current) => {
                    current.count += entry.count;
                    if !entry.first.is_empty()
                        && (current.first.is_empty() || entry.first < current.first)
                    {
                        current.first = entry.first;
                    }
                    if entry.last > current.last {
                        current.last = entry.last;
                    }
                }
                None => {
                    self.history.insert(key, entry);
                }
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let mut obj = Map::new();
        for (code, e) in &self.history {
            obj.insert(
                code.clone(),
                json!({"count": e.count, "first": e.first, "last": e.last}),
            );
        }
        write_json(&self.path, &Value::Object(obj))
    }

    pub fn add(&mut self, code: &str, now: Option<&str>) {
        let code = normalize_code(code);
        let stamp = now
            .map(|s| s.to_string())
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        match self.history.get_mut(&code) {
            Some(entry) => {
                entry.count += 1;
                entry.last = stamp;
            }
            None => {
                self.history.insert(
                    code,
                    HistoryEntry {
                        count: 1,
                        first: stamp.clone(),
                        last: stamp,
                    },
                );
            }
        }
    }

    /// 查重：返回 (是否重复, 历史次数, 首次出现时间)。
    pub fn query(&self, code: &str) -> (bool, i64, String) {
        match self.history.get(&normalize_code(code)) {
            Some(e) => (true, e.count.max(1), e.first.clone()),
            None => (false, 0, String::new()),
        }
    }

    /// 从历史库里删掉一条（**立刻落盘**），返回删掉的是不是真存在。
    ///
    /// 历史库是「打错一个编号也照记」的流水，清空太重、留着又碍眼，
    /// 所以要能一条条删。
    pub fn remove(&mut self, code: &str) -> Result<bool, String> {
        let removed = self.history.remove(&normalize_code(code)).is_some();
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.history.clear();
        self.save()
    }
}

// ---------------------------------------------------------------------------
// 录入标记
// ---------------------------------------------------------------------------
pub struct MarkManager {
    pub path: PathBuf,
    pub marks: BTreeSet<String>,
}

impl Default for MarkManager {
    fn default() -> Self {
        Self {
            path: paths::mark_file(),
            marks: BTreeSet::new(),
        }
    }
}

impl MarkManager {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            marks: BTreeSet::new(),
        }
    }

    pub fn load(&mut self) {
        self.marks.clear();
        let Some(Value::Object(obj)) = read_json(&self.path) else {
            return;
        };
        if let Some(Value::Array(codes)) = obj.get("marked") {
            for c in codes {
                if let Some(s) = c.as_str() {
                    self.marks.insert(normalize_code(s));
                }
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let codes: Vec<&String> = self.marks.iter().collect();
        write_json(&self.path, &json!({"marked": codes}))
    }

    pub fn is_marked(&self, code: &str) -> bool {
        self.marks.contains(&normalize_code(code))
    }

    pub fn mark_many(&mut self, codes: &[String], marked: bool) -> Result<(), String> {
        for code in codes {
            let code = normalize_code(code);
            if marked {
                self.marks.insert(code);
            } else {
                self.marks.remove(&code);
            }
        }
        self.save()
    }

    pub fn set_marked(&mut self, code: &str, marked: bool) -> Result<(), String> {
        self.mark_many(&[code.to_string()], marked)
    }

    /// 整体替换（撤销用）。
    pub fn replace_all(&mut self, codes: &BTreeSet<String>) -> Result<(), String> {
        self.marks = codes.iter().map(|c| normalize_code(c)).collect();
        self.save()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.marks.clear();
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_is_checked_map() {
        let dir = std::env::temp_dir().join("carre_core_test_cfg");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("legacy.json");
        std::fs::write(&path, r#"{"备注": true, "类别": false}"#).unwrap();
        let cfg = ConfigManager::new(&path).load();
        assert_eq!(cfg.checked.get("备注"), Some(&true));
        assert_eq!(cfg.checked.get("类别"), Some(&false));
    }

    #[test]
    fn history_merges_case_variants() {
        let dir = std::env::temp_dir().join("carre_core_test_hist");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("history.json");
        std::fs::write(
            &path,
            r#"{"q32012": {"count": 2, "first": "2026-01-01 00:00:00", "last": "2026-01-02 00:00:00"},
                "Q32012": {"count": 3, "first": "2025-12-31 00:00:00", "last": "2026-01-03 00:00:00"}}"#,
        )
        .unwrap();
        let mut h = HistoryManager::new(&path);
        h.load();
        let (dup, count, first) = h.query("Q32012");
        assert!(dup);
        assert_eq!(count, 5);
        assert_eq!(first, "2025-12-31 00:00:00");
    }

    #[test]
    fn geometry_validation() {
        assert!(valid_geometry("1500x950+96+0"));
        assert!(valid_geometry("1250x780+100-80"));
        assert!(!valid_geometry("abc"));
        assert!(!valid_geometry("1250x780"));
    }

    #[test]
    fn ui_layout_prefs_roundtrip_and_clamp() {
        let dir = std::env::temp_dir().join("carre_core_test_ui");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let mgr = ConfigManager::new(&path);

        let mut ui = UiState {
            catalog_split: 0.62,
            parser_input_width: 512.0,
            ..Default::default()
        };
        ui.active_tool = "catalog".into();
        mgr.save(&["编号".to_string()], &BTreeMap::new(), true, true, &ui)
            .unwrap();

        let loaded = ConfigManager::new(&path).load();
        assert!((loaded.ui.catalog_split - 0.62).abs() < 1e-4);
        assert!((loaded.ui.parser_input_width - 512.0).abs() < 1e-4);
        assert_eq!(loaded.ui.active_tool, "catalog");

        // 手改 config.json 写成离谱的值：读回来要夹回合法区间，不能把界面搞崩
        std::fs::write(
            &path,
            r#"{"order": [], "checked": {}, "ui": {"catalog_split": 5.0, "parser_input_width": 20}}"#,
        )
        .unwrap();
        let loaded = ConfigManager::new(&path).load();
        assert!((loaded.ui.catalog_split - SPLIT_MAX).abs() < 1e-6);
        assert!((loaded.ui.parser_input_width - INPUT_WIDTH_MIN).abs() < 1e-6);
    }

    #[test]
    fn follow_cursor_defaults_on_for_old_configs() {
        // 老 config 里没有 `follow_cursor` 这个键：升级上来的人应当直接开始跟随鼠标，
        // 而不是被默认为「关」、继续开在看不见的那块屏上。
        let ui = UiState::from_value(Some(&json!({ "theme_dark": true })));
        assert!(ui.follow_cursor);

        // 显式关掉要留住
        let ui = UiState::from_value(Some(&json!({ "follow_cursor": false })));
        assert!(!ui.follow_cursor);

        // 写回去要带上这个键，否则每次读回来都被缺省成 true —— 开关就永远关不掉
        let back = UiState {
            follow_cursor: false,
            ..Default::default()
        }
        .to_value();
        assert_eq!(
            back.get("follow_cursor").and_then(|v| v.as_bool()),
            Some(false)
        );
        // 且不能被当成「未知键」塞进 extra 原样保留
        assert!(!UiState::from_value(Some(&back))
            .extra
            .contains_key("follow_cursor"));
    }

    #[test]
    fn color_scheme_defaults_and_roundtrips() {
        // 老 config 没有 color_scheme：默认经典钴蓝
        let old = UiState::from_value(Some(&json!({ "theme_dark": true })));
        assert_eq!(old.color_scheme, "blue");

        // 合法值原样读回；大小写 / 前后空格都收
        let teal = UiState::from_value(Some(&json!({ "color_scheme": " Teal " })));
        assert_eq!(teal.color_scheme, "teal");
        assert!(!teal.extra.contains_key("color_scheme"));

        // 手改成不存在的方案：回退默认蓝，不能把界面搞成无色
        let broken = UiState::from_value(Some(&json!({ "color_scheme": "neon" })));
        assert_eq!(broken.color_scheme, "blue");

        // 写回去要带上这个键（否则每次读都会回到默认蓝）
        let back = UiState {
            color_scheme: "amber".into(),
            ..Default::default()
        }
        .to_value();
        assert_eq!(
            back.get("color_scheme").and_then(|v| v.as_str()),
            Some("amber")
        );
    }
}

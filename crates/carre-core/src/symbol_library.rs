//! 原理图符号库（自定义符号的持久化）。
//!
//! 内置符号（GB/T 4728 摘编）写在前端 `ui/ui/schematicSymbols.ts`，这里只存
//! 用户在符号库里绘制 / 修改的自定义符号 —— 单独一份 `data/symbol_library.json`，
//! 不与项目数据混在一起（符号是跨项目的公共库）。
//!
//! 落盘走 `catalog::write_atomic`；整份改写用模块级互斥锁串行化，避免两个
//! 保存命令并发时后写的把先写的覆盖。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;
const MAX_ELEMENTS: usize = 600;
const MAX_PINS: usize = 64;

/// 符号里的一个矢量图元。坐标统一在 24 × 24 的符号坐标系里。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolElement {
    /// `line` / `polyline` / `rect` / `circle` / `arc` / `text`
    pub kind: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub x2: f64,
    #[serde(default)]
    pub y2: f64,
    #[serde(default)]
    pub w: f64,
    #[serde(default)]
    pub h: f64,
    #[serde(default)]
    pub r: f64,
    /// 折线顶点（`polyline`）。
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
    /// 文字内容（`text`）。
    #[serde(default)]
    pub text: String,
    /// 文字字号（`text`），符号坐标系单位。
    #[serde(default = "default_text_size")]
    pub size: f64,
    /// 圆弧方向（`arc`）：1 = 正向，-1 = 反向。
    #[serde(default = "default_sweep")]
    pub sweep: f64,
}

fn default_text_size() -> f64 {
    5.0
}

fn default_sweep() -> f64 {
    1.0
}

impl Default for SymbolElement {
    fn default() -> Self {
        Self {
            kind: String::new(),
            x: 0.0,
            y: 0.0,
            x2: 0.0,
            y2: 0.0,
            w: 0.0,
            h: 0.0,
            r: 0.0,
            points: Vec::new(),
            text: String::new(),
            size: default_text_size(),
            sweep: default_sweep(),
        }
    }
}

impl SymbolElement {
    fn normalize(&mut self) {
        self.kind = self.kind.trim().to_lowercase();
        self.x = round2(self.x);
        self.y = round2(self.y);
        self.x2 = round2(self.x2);
        self.y2 = round2(self.y2);
        self.w = round2(self.w);
        self.h = round2(self.h);
        self.r = round2(self.r);
        self.size = round2(if self.size <= 0.0 {
            default_text_size()
        } else {
            self.size
        });
        self.sweep = if self.sweep < 0.0 { -1.0 } else { 1.0 };
        self.text = self.text.trim().chars().take(24).collect();
        self.points = self
            .points
            .iter()
            .take(64)
            .map(|p| [round2(p[0]), round2(p[1])])
            .collect();
    }

    fn validate(&self) -> Result<(), String> {
        let in_range = |v: f64| v.is_finite() && (-8.0..=32.0).contains(&v);
        match self.kind.as_str() {
            "line" | "arc" => {
                if !(in_range(self.x) && in_range(self.y) && in_range(self.x2) && in_range(self.y2))
                {
                    return Err("线段 / 圆弧坐标超出 24×24 符号范围".into());
                }
            }
            "rect" => {
                if !(in_range(self.x)
                    && in_range(self.y)
                    && self.w > 0.0
                    && self.h > 0.0
                    && self.w <= 32.0
                    && self.h <= 32.0)
                {
                    return Err("矩形宽高必须大于 0".into());
                }
            }
            "circle" => {
                if !(in_range(self.x) && in_range(self.y) && self.r > 0.0 && self.r <= 16.0) {
                    return Err("圆的半径必须大于 0".into());
                }
            }
            "polyline" => {
                if self.points.len() < 2 {
                    return Err("折线至少需要两个点".into());
                }
                if self
                    .points
                    .iter()
                    .any(|p| !(in_range(p[0]) && in_range(p[1])))
                {
                    return Err("折线坐标超出 24×24 符号范围".into());
                }
            }
            "text" => {
                if self.text.is_empty() {
                    return Err("文字图元内容不能为空".into());
                }
                if !(in_range(self.x) && in_range(self.y) && self.size > 0.0 && self.size <= 24.0) {
                    return Err("文字位置或字号不合法".into());
                }
            }
            other => return Err(format!("不认识的图元类型：{other}")),
        }
        Ok(())
    }
}

/// 符号的连接端子（用于属性面板与后续映射）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolPin {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub default_target: String,
}

impl SymbolPin {
    fn sanitize(&mut self) {
        self.code = self.code.trim().chars().take(16).collect();
        self.name = self.name.trim().chars().take(24).collect();
        self.default_target = self.default_target.trim().chars().take(24).collect();
    }
}

/// 一条符号记录（自定义符号或对内置符号的覆盖）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub standard: String,
    #[serde(default)]
    pub clause: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub usage: u32,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub pins: Vec<SymbolPin>,
    /// 2.2 参数化画法模板：空 / relay / switch / fuseBox / twoTerminal / multiPin。
    /// 符号库只管图形骨架，器件功能逻辑由器件页的「功能定义」承载。
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub elements: Vec<SymbolElement>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

fn default_status() -> String {
    "草稿".into()
}

fn default_source() -> String {
    "项目自定义".into()
}

impl SymbolRecord {
    fn normalize(&mut self) {
        self.id = self.id.trim().to_string();
        self.name = self.name.trim().chars().take(40).collect();
        self.en = self.en.trim().chars().take(60).collect();
        self.category = self.category.trim().chars().take(20).collect();
        self.standard = self.standard.trim().chars().take(40).collect();
        self.clause = self.clause.trim().chars().take(30).collect();
        if !matches!(self.status.as_str(), "启用" | "待审核" | "草稿" | "已停用") {
            self.status = default_status();
        }
        if self.source.trim().is_empty() {
            self.source = default_source();
        } else {
            self.source = self.source.trim().chars().take(20).collect();
        }
        if self.version.trim().is_empty() {
            self.version = "v0.1".into();
        } else {
            self.version = self.version.trim().chars().take(16).collect();
        }
        self.description = self.description.trim().chars().take(400).collect();
        if !matches!(
            self.template.as_str(),
            "" | "relay" | "switch" | "fuseBox" | "twoTerminal" | "multiPin"
        ) {
            self.template.clear();
        }
        self.keywords = self
            .keywords
            .iter()
            .map(|k| k.trim().chars().take(20).collect::<String>())
            .filter(|k| !k.is_empty())
            .take(24)
            .collect();
        self.pins
            .iter_mut()
            .take(MAX_PINS)
            .for_each(SymbolPin::sanitize);
        self.pins.retain(|p| !p.code.is_empty());
        self.elements
            .iter_mut()
            .take(MAX_ELEMENTS)
            .for_each(SymbolElement::normalize);
    }

    fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() {
            return Err("符号 id 不能为空".into());
        }
        if self.id.len() > 64
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("符号 id 只能包含字母、数字、连字符和下划线".into());
        }
        if self.name.is_empty() {
            return Err("符号名称不能为空".into());
        }
        if self.elements.is_empty() {
            return Err("符号至少要有一个图元".into());
        }
        if self.elements.len() > MAX_ELEMENTS {
            return Err(format!("图元过多（上限 {MAX_ELEMENTS}）"));
        }
        for item in &self.elements {
            item.validate()?;
        }
        Ok(())
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SymbolFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    symbols: Vec<SymbolRecord>,
}

/// 符号库（内存 + 落盘）。空路径时使用默认数据目录。
#[derive(Debug, Clone, Default)]
pub struct SymbolLibrary {
    pub path: PathBuf,
    symbols: BTreeMap<String, SymbolRecord>,
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

impl SymbolLibrary {
    pub fn empty() -> Self {
        Self::default()
    }

    /// 从指定文件加载；文件缺失或损坏时退化为空库（不让整页打不开）。
    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let mut library = Self {
            path: path.clone(),
            symbols: BTreeMap::new(),
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return library;
        };
        let Ok(file) = serde_json::from_str::<SymbolFile>(&text) else {
            return library;
        };
        for mut record in file.symbols {
            record.normalize();
            if record.id.is_empty() {
                continue;
            }
            library.symbols.insert(record.id.clone(), record);
        }
        library
    }

    pub fn load_default() -> Self {
        Self::load(crate::paths::symbol_library_file())
    }

    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&SymbolRecord> {
        self.symbols.get(id)
    }

    /// 全部符号，按最近更新倒序（同时间按 id 稳定）。
    pub fn list(&self) -> Vec<SymbolRecord> {
        let mut list: Vec<SymbolRecord> = self.symbols.values().cloned().collect();
        list.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    pub fn upsert(&mut self, mut record: SymbolRecord) -> Result<SymbolRecord, String> {
        record.normalize();
        record.validate()?;
        let now = crate::page::now_text();
        if record.created_at.is_empty() {
            record.created_at = self
                .symbols
                .get(&record.id)
                .map(|old| old.created_at.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| now.clone());
        }
        record.updated_at = now;
        self.symbols.insert(record.id.clone(), record.clone());
        Ok(record)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.symbols.remove(id.trim()).is_some()
    }

    pub fn save(&self) -> Result<(), String> {
        let target = if self.path.as_os_str().is_empty() {
            crate::paths::symbol_library_file()
        } else {
            self.path.clone()
        };
        let file = SymbolFile {
            version: VERSION,
            symbols: self.symbols.values().cloned().collect(),
        };
        let text =
            serde_json::to_string_pretty(&file).map_err(|e| format!("序列化符号库失败：{e}"))?;
        crate::catalog::write_atomic(&target, text.as_bytes())
    }

    /// 带锁地读 → 改 → 写一条符号。
    pub fn save_symbol(record: SymbolRecord) -> Result<SymbolRecord, String> {
        let _guard = lock();
        let mut library = Self::load_default();
        let saved = library.upsert(record)?;
        library.save()?;
        Ok(saved)
    }

    /// 带锁地删除一条符号；返回是否真的删掉了。
    pub fn delete_symbol(id: &str) -> Result<bool, String> {
        let _guard = lock();
        let mut library = Self::load_default();
        let removed = library.remove(id);
        if removed {
            library.save()?;
        }
        Ok(removed)
    }

    /// 带锁地从记录回收站还原一条自定义符号（同 id 已存在时拒绝，不覆盖）。
    ///
    /// 查重与写回必须在同一把锁里：分开做的话，检查完到写回之间新存的同 id 符号会被静默覆盖。
    pub fn restore_symbol_from_trash(record: SymbolRecord) -> Result<SymbolRecord, String> {
        let _guard = lock();
        let id = record.id.trim();
        if id.is_empty() {
            return Err("符号快照没有编号，还原不了".to_string());
        }
        let mut library = Self::load_default();
        if library.get(id).is_some() {
            return Err(format!(
                "符号库里已经有「{id}」，没有覆盖；快照仍留在回收站"
            ));
        }
        let saved = library.upsert(record)?;
        library.save()?;
        Ok(saved)
    }

    /// 带锁地删除一条自定义符号，删前先把这条快照进记录回收站（界面删除用）。
    ///
    /// 快照写不出来就不删；保存失败时把刚写的快照撤掉。
    pub fn delete_symbol_to_trash(id: &str) -> Result<bool, String> {
        let _guard = lock();
        let mut library = Self::load_default();
        let Some(record) = library.get(id.trim()).cloned() else {
            return Ok(false);
        };
        let category = record.category.trim();
        let note = if category.is_empty() {
            format!("自定义符号 · {}", record.id)
        } else {
            format!("{category} · {}", record.id)
        };
        let payload =
            serde_json::to_value(&record).map_err(|e| format!("符号快照序列化失败：{e}"))?;
        let snapshot =
            crate::record_trash::push("symbol", &record.id, &record.name, &note, payload)?;
        if !library.remove(&record.id) {
            let _ = crate::record_trash::discard(&snapshot);
            return Ok(false);
        }
        if let Err(err) = library.save() {
            let _ = crate::record_trash::discard(&snapshot);
            return Err(err);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str) -> SymbolRecord {
        SymbolRecord {
            id: id.into(),
            name: "测试符号".into(),
            en: "Test".into(),
            category: "自定义".into(),
            standard: "项目约定".into(),
            clause: "C-01".into(),
            status: "草稿".into(),
            source: "项目自定义".into(),
            usage: 0,
            version: "v0.1".into(),
            description: "说明".into(),
            keywords: vec!["测试".into(), " ".into()],
            pins: vec![SymbolPin {
                code: "1".into(),
                name: "端子".into(),
                default_target: String::new(),
            }],
            elements: vec![SymbolElement {
                kind: "line".into(),
                x: 2.0,
                y: 12.0,
                x2: 22.0,
                y2: 12.0,
                ..Default::default()
            }],
            template: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn roundtrip_and_rounding() {
        let dir = std::env::temp_dir().join(format!("carre-symbol-test-{}", std::process::id()));
        let path = dir.join("symbol_library.json");
        let mut library = SymbolLibrary::load(&path);
        let saved = library.upsert(sample("custom-1")).expect("保存应成功");
        assert_eq!(saved.keywords, vec!["测试".to_string()]);
        assert!(!saved.created_at.is_empty());
        assert!(library.save().is_ok());
        let reloaded = SymbolLibrary::load(&path);
        assert_eq!(reloaded.len(), 1);
        let got = reloaded.get("custom-1").expect("应读回符号");
        assert_eq!(got.elements.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_bad_records() {
        let mut library = SymbolLibrary::empty();
        let mut bad = sample("bad id");
        assert!(library.upsert(bad.clone()).is_err());
        bad.id = "ok".into();
        bad.name = "  ".into();
        assert!(library.upsert(bad.clone()).is_err());
        bad.name = "有名字".into();
        bad.elements.clear();
        assert!(library.upsert(bad.clone()).is_err());
        bad.elements.push(SymbolElement {
            kind: "circle".into(),
            r: 0.0,
            ..Default::default()
        });
        assert!(library.upsert(bad).is_err());
    }

    #[test]
    fn remove_only_removes_existing() {
        let mut library = SymbolLibrary::empty();
        library.upsert(sample("custom-1")).expect("保存应成功");
        assert!(library.remove("custom-1"));
        assert!(!library.remove("custom-1"));
    }
}

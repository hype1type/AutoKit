//! 标准件编号对照表。
//!
//! 数据文件：`carre/data/standard_parts.json`，只读静态数据。
//! 读取容错：文件缺失 / 损坏 / 条目畸形一律退化为「目录为空」，绝不 panic。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths;

pub(crate) mod db;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub code: String,
    pub name: String,
    pub standard: String,
    pub remark: String,
    pub page: i64,
}

/// 手动分组覆盖：编号 → 组键。
///
/// 分组**不写死**：没出现在这里的编号一律按「页次」自动成组（组键 `P29`）。
/// 只要把几个编号写成同一个组键，它们就共用一套图与表 —— 跨页也能并组；
/// 想拆开就各自换一个键；把编号删掉就恢复按页次的自动分组。
///
/// `share`（`组共用`）是「组里到底用谁那一套」：组键 → { 用途 → 编号 }。
/// 用途是三个图片槽位（`标准件` / `技术条件` / `规格`）或 `表`。
/// 没有这一项时按「自己优先、没有才借」的老规则找；一旦指定，**整组都读它的**
/// —— 这样给组里任意一个编号裁图、挂图，组内其它编号立刻跟着变。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GroupOverrides {
    #[serde(default, rename = "编号组")]
    pub by_code: BTreeMap<String, String>,
    #[serde(default, rename = "组共用")]
    pub share: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub path: PathBuf,
    pub entries: BTreeMap<String, CatalogEntry>,
    /// 按长度降序排列的编号（前缀匹配时优先更长的）。
    codes_by_len: Vec<String>,
    pub meta: serde_json::Value,
    /// 手动分组覆盖（`page_groups.json`，与对照表同目录）
    pub groups: GroupOverrides,
    pub groups_path: PathBuf,
    pub(super) db_backed: bool,
}

impl Catalog {
    /// 空目录（关闭目录匹配时用）。
    pub fn empty() -> Self {
        Self {
            path: PathBuf::new(),
            entries: BTreeMap::new(),
            codes_by_len: Vec::new(),
            meta: serde_json::Value::Null,
            groups: GroupOverrides::default(),
            groups_path: PathBuf::new(),
            db_backed: false,
        }
    }

    /// 从指定文件加载；任何问题都退化为空目录。
    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        // 覆盖表跟着对照表走（同目录的 page_groups.json），
        // 这样换了数据目录也能读到配套的手动分组。
        let groups_path = path
            .parent()
            .map(|dir| dir.join("page_groups.json"))
            .unwrap_or_default();
        let mut catalog = Self {
            path: path.clone(),
            entries: BTreeMap::new(),
            codes_by_len: Vec::new(),
            meta: serde_json::Value::Null,
            groups: read_groups(&groups_path),
            groups_path,
            db_backed: false,
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return catalog;
        };
        let Ok(data) = serde_json::from_str::<serde_json::Value>(&text) else {
            return catalog;
        };
        if let Some(items) = data.get("条目").and_then(|v| v.as_array()) {
            catalog.load_entries(items);
        }
        if let Some(meta) = data.get("_meta") {
            catalog.meta = meta.clone();
        }
        catalog
    }

    /// 默认加载：生产环境走 SQLite（`carre/data/autokit.db`）。
    pub fn load_default() -> Self {
        db::load_default()
    }

    fn load_entries(&mut self, items: &[serde_json::Value]) {
        for item in items {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let code = obj
                .get("代号")
                .map(value_text)
                .unwrap_or_default()
                .trim()
                .to_uppercase();
            if code.is_empty() {
                continue;
            }
            let page = obj.get("页次").and_then(|v| v.as_i64()).unwrap_or(0);
            self.entries.insert(
                code.clone(),
                CatalogEntry {
                    code,
                    name: obj
                        .get("产品名称")
                        .map(value_text)
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                    standard: obj
                        .get("采用标准")
                        .map(value_text)
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                    remark: obj
                        .get("备注")
                        .map(value_text)
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                    page,
                },
            );
        }
        self.rebuild_index();
    }

    fn rebuild_index(&mut self) {
        let mut codes: Vec<String> = self.entries.keys().cloned().collect();
        codes.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        self.codes_by_len = codes;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, code: &str) -> Option<&CatalogEntry> {
        let key = code.trim().to_uppercase();
        self.entries.get(&key)
    }

    /// 在 `text` 开头匹配最长的目录编号，返回 `(条目, 剩余字符串)`。
    pub fn match_prefix(
        &self,
        text: &str,
        min_len: usize,
        max_len: usize,
    ) -> (Option<&CatalogEntry>, String) {
        let text = text.trim().to_uppercase();
        if self.entries.is_empty() {
            return (None, text);
        }
        let upper = text.len().min(max_len);
        if upper >= min_len {
            for length in (min_len..=upper).rev() {
                if !text.is_char_boundary(length) {
                    continue;
                }
                if let Some(entry) = self.entries.get(&text[..length]) {
                    return (Some(entry), text[length..].to_string());
                }
            }
        }
        (None, text)
    }

    /// 按编号 / 产品名称 / 采用标准 / 备注模糊搜索；空关键字返回全部。
    /// 关键词检索：**空格分隔多个词，全部命中才算匹配**（顺序不限）。
    ///
    /// 以前是整串当一个子串比：搜「Q320 螺栓」永远搜不到东西，因为正文里
    /// 根本没有「Q320 螺栓」这五个连续字符。车间和设计常用「编号＋名称」
    /// 一起窄范围，所以拆词是必须的。全角空格（`\u{3000}`）和换行也算分隔符
    /// —— 中文输入法里空格默认就是全角。
    pub fn search(&self, keyword: &str, limit: Option<usize>) -> Vec<&CatalogEntry> {
        let terms: Vec<String> = keyword
            .split_whitespace()
            .map(|term| term.to_uppercase())
            .collect();
        let mut out = Vec::new();
        for entry in self.entries.values() {
            if !terms.is_empty() {
                let haystack = format!(
                    "{} {} {} {}",
                    entry.code, entry.name, entry.standard, entry.remark
                )
                .to_uppercase();
                if !terms.iter().all(|term| haystack.contains(term.as_str())) {
                    continue;
                }
            }
            out.push(entry);
            if let Some(limit) = limit {
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }

    /// 某个类别（编号第 2 个字符）下的全部条目。
    pub fn by_category(&self, category: &str) -> Vec<&CatalogEntry> {
        let category = category.trim().to_uppercase();
        self.entries
            .values()
            .filter(|e| {
                let mut chars = e.code.chars();
                chars.next();
                chars.next().map(|c| c.to_string()) == Some(category.clone())
            })
            .collect()
    }

    /// 全部编号（升序）。
    pub fn codes(&self) -> impl Iterator<Item = &String> {
        self.entries.keys()
    }

    /// 按长度降序的编号表（目录工具展示/调试用）。
    pub fn codes_by_len(&self) -> &[String] {
        &self.codes_by_len
    }

    // -----------------------------------------------------------------
    // 分组（同页 = 同一个规格；可手动覆盖，覆盖写在 page_groups.json）
    // -----------------------------------------------------------------

    /// 自动分组的组键：有页次就是 `P29`，没页次统一是 `P0`。
    pub fn auto_group_key(&self, code: &str) -> String {
        let page = self.get(code).map(|e| e.page).unwrap_or(0);
        auto_key(page)
    }

    /// 实际组键：手动覆盖优先，否则按页次。
    pub fn group_key(&self, code: &str) -> String {
        let key = code.trim().to_uppercase();
        self.groups
            .by_code
            .get(&key)
            .cloned()
            .unwrap_or_else(|| self.auto_group_key(&key))
    }

    /// 这个编号的组是手动的吗（用于界面上标「手动」）。
    pub fn is_manual_group(&self, code: &str) -> bool {
        self.groups
            .by_code
            .contains_key(&code.trim().to_uppercase())
    }

    /// 把一批编号并进同一个组（跨页也能并）。返回组键。
    pub fn merge_into_new_group(&mut self, codes: &[String]) -> String {
        let base = codes
            .first()
            .map(|c| self.group_key(c))
            .unwrap_or_else(|| "P0".to_string());
        // 找一个没被占用的键：P29-2、P29-3…
        let used: Vec<String> = self.groups.by_code.values().cloned().collect();
        let mut n = 2;
        let key = loop {
            let candidate = format!("{base}-{n}");
            if !used.contains(&candidate) {
                break candidate;
            }
            n += 1;
        };
        for code in codes {
            self.groups
                .by_code
                .insert(code.trim().to_uppercase(), key.clone());
        }
        key
    }

    /// 让每个编号各成一组（拆开）。组键直接用编号本身：唯一、也好认。
    pub fn split_into_singletons(&mut self, codes: &[String]) {
        for code in codes {
            let key = code.trim().to_uppercase();
            self.groups.by_code.insert(key.clone(), key);
        }
    }

    /// 恢复自动（按页次）分组。
    pub fn clear_group_override(&mut self, codes: &[String]) {
        for code in codes {
            self.groups.by_code.remove(&code.trim().to_uppercase());
        }
    }

    /// 全部组键（含自动与手动）。
    pub fn group_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.entries.keys().map(|c| self.group_key(c)).collect();
        keys.sort();
        keys.dedup();
        keys
    }

    // -----------------------------------------------------------------
    // 组共用来源（「借用」要真借：整组读同一套图与表）
    // -----------------------------------------------------------------

    /// 这个编号所在组对某个用途（槽位 / `表`）指定的共用来源。
    ///
    /// 返回前会校验：来源必须还在**同一个组**里（手动并组、拆组之后旧记录会失效，
    /// 这时宁可不共用，也不能把别组的数据拿来用）。
    pub fn group_share(&self, code: &str, purpose: &str) -> Option<&String> {
        let key = code.trim().to_uppercase();
        let source = self.groups.share.get(&self.group_key(&key))?.get(purpose)?;
        if source.trim().is_empty() || self.group_key(source) != self.group_key(&key) {
            return None;
        }
        Some(source)
    }

    /// 把 `source` 指定成它所在组的共用来源（整组都用它的图 / 表）。
    pub fn set_group_share(&mut self, source: &str, purpose: &str) {
        let key = source.trim().to_uppercase();
        if key.is_empty() || purpose.trim().is_empty() {
            return;
        }
        let group = self.group_key(&key);
        self.groups
            .share
            .entry(group)
            .or_default()
            .insert(purpose.trim().to_string(), key);
    }

    /// 取消某个组的共用指定（`purpose` 为 `None` 时取消整个组）。
    pub fn clear_group_share(&mut self, code: &str, purpose: Option<&str>) {
        let group = self.group_key(&code.trim().to_uppercase());
        match purpose {
            Some(purpose) => {
                if let Some(map) = self.groups.share.get_mut(&group) {
                    map.remove(purpose);
                    if map.is_empty() {
                        self.groups.share.remove(&group);
                    }
                }
            }
            None => {
                self.groups.share.remove(&group);
            }
        }
    }

    /// 某个组当前显式指定的共用来源（界面展示用）。
    pub fn shares_of(&self, code: &str) -> BTreeMap<String, String> {
        self.groups
            .share
            .get(&self.group_key(&code.trim().to_uppercase()))
            .cloned()
            .unwrap_or_default()
    }

    /// 把分组覆盖写回 `page_groups.json`。
    pub fn save_groups(&self) -> Result<(), String> {
        if self.db_backed {
            return db::save_groups(self);
        }
        if self.groups_path.as_os_str().is_empty() {
            return Err("没有分组文件路径".into());
        }
        let mut root = serde_json::Map::new();
        let mut meta = serde_json::Map::new();
        meta.insert(
            "说明".into(),
            serde_json::json!(
                "手动分组覆盖：编号 → 组键。没列出的编号按「页次」自动成组（组键 P<页次>）。\
                 组键相同的编号共用一套图与表；删掉某个编号即恢复自动。\
                 「组共用」= 组键 → { 用途 → 编号 }：指定这一组到底用谁的图 / 表，\
                 用途可以是 标准件 / 技术条件 / 规格 / 表。"
            ),
        );
        root.insert("_meta".into(), serde_json::Value::Object(meta));
        root.insert(
            "编号组".into(),
            serde_json::to_value(&self.groups.by_code)
                .map_err(|e| format!("序列化分组失败：{e}"))?,
        );
        root.insert(
            "组共用".into(),
            serde_json::to_value(&self.groups.share)
                .map_err(|e| format!("序列化共用来源失败：{e}"))?,
        );
        let text = serde_json::to_string_pretty(&serde_json::Value::Object(root))
            .map_err(|e| format!("序列化分组失败：{e}"))?;
        write_atomic(&self.groups_path, text.as_bytes())
    }

    // -----------------------------------------------------------------
    // 目录条目就地编辑（写回 standard_parts.json）
    // -----------------------------------------------------------------

    /// 改一条目录条目并写回文件。
    ///
    /// 只改「产品名称 / 采用标准 / 备注 / 页次」四个字段，条目顺序、`_meta`、
    /// 以及文件里其它不认识的字段都原样保留 —— 这一份是对照表的唯一来源，
    /// 不能被界面写坏。
    pub fn update_entry(
        &mut self,
        code: &str,
        name: &str,
        standard: &str,
        remark: &str,
        page: i64,
    ) -> Result<(), String> {
        if self.db_backed {
            return db::update_entry(self, code, name, standard, remark, page);
        }
        if self.path.as_os_str().is_empty() {
            return Err("没有打开对照表文件".into());
        }
        let key = code.trim().to_uppercase();
        let text =
            std::fs::read_to_string(&self.path).map_err(|e| format!("读取对照表失败：{e}"))?;
        let mut data: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("对照表不是合法 JSON：{e}"))?;
        let items = data
            .get_mut("条目")
            .and_then(|v| v.as_array_mut())
            .ok_or_else(|| "对照表缺少「条目」数组".to_string())?;
        let mut found = false;
        for item in items.iter_mut() {
            let Some(obj) = item.as_object_mut() else {
                continue;
            };
            let same = obj
                .get("代号")
                .map(value_text)
                .unwrap_or_default()
                .trim()
                .to_uppercase()
                == key;
            if !same {
                continue;
            }
            found = true;
            set_text(obj, "产品名称", name);
            set_text(obj, "采用标准", standard);
            set_text(obj, "备注", remark);
            obj.insert("页次".into(), serde_json::json!(page.max(0)));
            break;
        }
        if !found {
            return Err(format!("对照表里没有「{code}」"));
        }
        let out = serde_json::to_string_pretty(&data).map_err(|e| format!("序列化失败：{e}"))?;
        write_atomic(&self.path, out.as_bytes())?;
        // 重新读一遍：编号表、页次派生出来的分组都要跟着变
        *self = Self::load(&self.path);
        Ok(())
    }
}

/// 自动组键：`P29`；没有页次的统一 `P0`。
fn auto_key(page: i64) -> String {
    if page > 0 {
        format!("P{page}")
    } else {
        "P0".to_string()
    }
}

fn set_text(obj: &mut serde_json::Map<String, serde_json::Value>, key: &str, value: &str) {
    // 已有键用 insert 覆盖：preserve_order 下位置不变，文件的字段顺序不被打乱
    obj.insert(key.to_string(), serde_json::json!(value));
}

fn read_groups(path: &Path) -> GroupOverrides {
    let Ok(text) = std::fs::read_to_string(path) else {
        return GroupOverrides::default();
    };
    serde_json::from_str::<GroupOverrides>(&text).unwrap_or_default()
}

/// 先写同目录临时文件再改名：中途崩了也不会留下半个 JSON。
/// 原子写：写临时文件，再 rename 覆盖。
///
/// 临时文件名必须**每次都不同**：以前固定叫 `xxx.json.tmp`，两个写操作撞在一起时
/// 会同时往同一个临时文件里写、其中一个 rename 完之后另一个 rename 就找不到文件了
/// （或者把对方写了一半的内容 rename 成了正式文件）。带上 pid + 自增序号就没这问题，
/// 多进程多线程都安全。
///
/// 公开给 command 层用：AGENTS §4.2 要求所有 JSON 落盘都走它，不许直接 `fs::write`。
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
        }
    }
    let stamp = format!("{}.{}.tmp", std::process::id(), crate::store::next_seq());
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(&stamp);
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).map_err(|e| format!("写入失败：{e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("替换文件失败：{e}")
    })
}

fn value_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------
// 进程内全局目录（首次使用时加载）
// ---------------------------------------------------------------------------
use std::sync::OnceLock;

pub fn get_catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(Catalog::load_default)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog_with(items: &[(&str, &str, &str, &str)]) -> Catalog {
        let mut catalog = Catalog::empty();
        for (code, name, standard, remark) in items {
            catalog.entries.insert(
                code.to_string(),
                CatalogEntry {
                    code: code.to_string(),
                    name: name.to_string(),
                    standard: standard.to_string(),
                    remark: remark.to_string(),
                    page: 0,
                },
            );
        }
        catalog
    }

    #[test]
    fn search_requires_every_space_separated_term() {
        let catalog = catalog_with(&[
            ("Q32012", "六角头螺栓", "GB/T 5782", "全螺纹"),
            ("Q32014", "六角头螺栓", "GB/T 5782", "半螺纹"),
            ("Q150B10", "六角头螺栓", "GB/T 5783", ""),
            ("Q120", "六角螺母", "GB/T 6170", ""),
        ]);

        // 单个词：老行为不变
        assert_eq!(catalog.search("螺栓", None).len(), 3);
        // 两个词（顺序也不限）：只留同时命中的
        let hit: Vec<&str> = catalog
            .search("Q320 全螺纹", None)
            .iter()
            .map(|e| e.code.as_str())
            .collect();
        assert_eq!(hit, vec!["Q32012"]);
        // 倒过来写也认得
        assert_eq!(catalog.search("全螺纹 Q320", None).len(), 1);
        // 全角空格（中文输入法下最常见）
        assert_eq!(catalog.search("六角\u{3000}螺母", None).len(), 1);
        // 一个词都没命中就是空，不是「全都要」
        assert!(catalog.search("Q320 不存在的词", None).is_empty());
        // 空白串 = 不过滤
        assert_eq!(catalog.search("   ", None).len(), 4);
        // 限制条数仍然生效
        assert_eq!(catalog.search("", Some(2)).len(), 2);
    }
}


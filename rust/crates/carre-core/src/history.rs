//! 图片编辑历史：每次挂图 / 裁剪 / 移除都记一条，能按条回滚。
//!
//! 记录里只存「槽位指向哪张图」的那段声明（`图.<槽位>`），不存图片本身；
//! 只有当那张图可能被覆盖或移走时，才把旧文件复制一份到 `_history/files/`。
//! 所以正常情况下历史目录很小，回滚也不必让用户自己去回收站里翻。
//!
//! 回滚 = 把槽位声明改回记录里的「先前」，需要时从备份把文件复原。
//! 回滚本身也会记一条，所以「回滚错了」还能再回滚回去。

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::parser::normalize_code;
use crate::paths;
use crate::specs::{self, image_dir_of, part_image_path};
use crate::thumb;

/// 最多留多少条（更早的连同备份一起清掉，免得历史目录无限长大）。
pub const MAX_RECORDS: usize = 100;
/// 备份总容量上限。条数够但图太大时，光靠 100 条能压出 200MB+，
/// 所以再加一道按体积回收（从最旧的开始丢）。
pub const MAX_BACKUP_BYTES: u64 = 120 * 1024 * 1024;
/// 按体积回收时至少留多少条 —— 否则一张巨图就能把历史清到只剩一条。
pub const MIN_RECORDS: usize = 8;

/// 一条图片编辑记录。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImageEdit {
    /// `2026-10-21 21:03:12`
    #[serde(rename = "时间", default)]
    pub time: String,
    #[serde(rename = "编号", default)]
    pub code: String,
    #[serde(rename = "槽位", default)]
    pub slot: String,
    /// 挂图 / 裁剪 / 移除 / 回滚
    #[serde(rename = "动作", default)]
    pub action: String,
    /// 改之前的声明（`None` = 原本没挂这张图）
    #[serde(rename = "先前", default)]
    pub before: Option<Value>,
    #[serde(rename = "之后", default)]
    pub after: Option<Value>,
    /// 改之前那张图的备份（`_history/files/` 里的文件名）
    #[serde(rename = "备份", default)]
    pub backup: Option<String>,
    /// 备份那张图的**原文件名**：回滚时用来判断「这张图是不是被原地覆盖过」
    #[serde(rename = "备份原名", default)]
    pub backup_name: Option<String>,
    #[serde(rename = "说明", default)]
    pub note: String,
}

impl ImageEdit {
    /// 改之前指向的文件名。
    pub fn file_before(&self) -> Option<&str> {
        self.before
            .as_ref()
            .and_then(|decl| decl.get("文件"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// 改之后指向的文件名。
    pub fn file_after(&self) -> Option<&str> {
        self.after
            .as_ref()
            .and_then(|decl| decl.get("文件"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// 这条记录「改之前」那张图的缩略图（没有备份、或缩略图没生成出来就是 `None`）。
    pub fn thumb_path(&self) -> Option<PathBuf> {
        let backup = self.backup.as_deref()?;
        let path = thumb::thumb_path_for(&files_dir().join(backup));
        path.is_file().then_some(path)
    }

    /// 这条记录「改之前」那张图的**备份本体**（点缩略图看大图用）。
    ///
    /// 备份可能是被多条记录共用的（内容寻址：同一份图只留一个文件），
    /// 所以这个路径只用于**看**，不要拿它当「这张图现在该长什么样」。
    pub fn backup_path(&self) -> Option<PathBuf> {
        let backup = self.backup.as_deref()?;
        let path = files_dir().join(backup);
        path.is_file().then_some(path)
    }

    /// 备份文件有多少字节（界面上写「2.7 MB」）。
    pub fn backup_size(&self) -> u64 {
        self.backup_path()
            .and_then(|path| std::fs::metadata(path).ok())
            .map(|meta| meta.len())
            .unwrap_or(0)
    }

    /// 一句话说清这条记录改了什么（给界面用）。
    pub fn delta_text(&self) -> String {
        match (self.file_before(), self.file_after()) {
            (Some(a), Some(b)) if a == b => "同名文件内容被换掉".to_string(),
            (Some(a), Some(b)) => format!("{a} → {b}"),
            (None, Some(b)) => format!("（原来没挂）→ {b}"),
            (Some(a), None) => format!("{a} →（移除）"),
            (None, None) => "（没有变化）".to_string(),
        }
    }
}

/// 改之前的现场：声明 + 备份文件名。
pub struct Pending {
    pub before: Option<Value>,
    pub backup: Option<String>,
    /// 备份那张图的原始文件名（判断「同名原地覆盖」用）
    pub backup_name: Option<String>,
}

// ---------------------------------------------------------------------------
// 路径
// ---------------------------------------------------------------------------

/// `carre/data/specs/_history/`
pub fn history_dir() -> PathBuf {
    paths::specs_dir().join("_history")
}

/// 历史里备份的旧图：`_history/files/`
pub fn files_dir() -> PathBuf {
    history_dir().join("files")
}

/// `_history/history.json`
pub fn file_path() -> PathBuf {
    history_dir().join("history.json")
}

// ---------------------------------------------------------------------------
// 读写
// ---------------------------------------------------------------------------

/// 读历史（最新在前）。文件不在 / 坏了就当空的：历史不该挡住正常使用。
pub fn load() -> Vec<ImageEdit> {
    let Ok(text) = std::fs::read_to_string(file_path()) else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    root.get("记录")
        .cloned()
        .and_then(|list| serde_json::from_value::<Vec<ImageEdit>>(list).ok())
        .unwrap_or_default()
}

/// 整体写回（临时文件 + 改名，避免写一半）。
pub fn save(list: &[ImageEdit]) -> Result<(), String> {
    let dir = history_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("历史目录建不出来：{e}"))?;
    let root = serde_json::json!({
        "_meta": {
            "说明": format!(
                "图片编辑历史（最多 {MAX_RECORDS} 条）：挂图 / 裁剪 / 移除 / 回滚都会记一条。\
                 回滚只改「槽位指向哪张图」，旧图被覆盖或移走时会从 files/ 里复原。\
                 删掉这个目录等于清空历史。"
            )
        },
        "记录": list,
    });
    let text = serde_json::to_string_pretty(&root).map_err(|e| format!("历史序列化失败：{e}"))?;
    let path = file_path();
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("历史写不进去：{e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("历史写不进去：{e}"))
}

/// 追加一条（最新在前），超出上限的老记录连备份一起清掉。
///
/// 两道闸：**条数**（100 条）和**备份总体积**（120MB）。后者是为了「图很大」
/// 的场景 —— 一张 2.7MB 的扫描件重裁几十次，光靠条数限制也能堆出两百多兆。
pub fn record(edit: ImageEdit) -> Result<(), String> {
    let mut list = load();
    list.insert(0, edit);
    list.truncate(MAX_RECORDS);
    trim_by_size(&mut list, MAX_BACKUP_BYTES, |name| {
        std::fs::metadata(files_dir().join(name))
            .map(|meta| meta.len())
            .unwrap_or(0)
    });
    save(&list)?;
    collect_garbage(&list);
    Ok(())
}

/// 按备份总体积回收最旧的记录（至少留 `MIN_RECORDS` 条）。
///
/// `size_of` 抽出来是为了能单测：不必真往磁盘上写几十兆的图。
fn trim_by_size(list: &mut Vec<ImageEdit>, cap: u64, size_of: impl Fn(&str) -> u64) -> bool {
    let mut dropped = false;
    while list.len() > MIN_RECORDS {
        if referenced_bytes(list, &size_of) <= cap {
            break;
        }
        list.pop();
        dropped = true;
    }
    dropped
}

/// 被记录引用的备份总字节数（同一份备份被多条记录共用时只算一次）。
fn referenced_bytes(list: &[ImageEdit], size_of: &impl Fn(&str) -> u64) -> u64 {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut total = 0u64;
    for name in list.iter().filter_map(|edit| edit.backup.as_deref()) {
        if seen.insert(name) {
            total += size_of(name);
        }
    }
    total
}

/// 清掉没有任何记录再引用的备份。
///
/// 有了「按内容去重」，同一份备份可能被好几条记录共用 —— 所以**不能**在丢弃
/// 记录时直接删文件，否则会把还在引用的那份一起删掉。统一在这里按引用关系清。
fn collect_garbage(list: &[ImageEdit]) {
    let referenced: HashSet<&str> = list
        .iter()
        .filter_map(|edit| edit.backup.as_deref())
        .collect();
    let Ok(entries) = std::fs::read_dir(files_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !path.is_file() || name.ends_with(".tmp") {
            continue;
        }
        // 缩略图是备份的附属品：备份留着就留着，备份被清时下面一起删。
        // （这里要是把它当「没人引用」删掉，列表里就全是空框了。）
        if name.ends_with(".thumb.png") {
            continue;
        }
        if referenced.contains(name.as_str()) {
            continue;
        }
        let _ = std::fs::remove_file(&path);
        thumb::remove_thumb(&path);
    }
}

/// 历史占用情况：(记录条数, 备份总体积)。给界面显示用。
pub fn stats() -> (usize, u64) {
    let list = load();
    let bytes = referenced_bytes(&list, &|name| {
        std::fs::metadata(files_dir().join(name))
            .map(|meta| meta.len())
            .unwrap_or(0)
    });
    (list.len(), bytes)
}

// ---------------------------------------------------------------------------
// 记录一次改动
// ---------------------------------------------------------------------------

/// 改动前调用：拿到这个槽位现在的声明，顺便把当前那张图备份下来
/// （重裁同名文件会原地覆盖，不备份就回不去了）。
pub fn begin(code: &str, slot: &str) -> Pending {
    let part = part_of(code);
    let before = part
        .as_ref()
        .and_then(|part| specs::part_image_decl(part, slot))
        .cloned();
    let mut backup = None;
    let mut backup_name = None;
    if let (Some(part), Some(_)) = (&part, &before) {
        if let Some(path) = part_image_path(part, slot, Some(code)) {
            backup_name = path.file_name().map(|n| n.to_string_lossy().to_string());
            backup = backup_file(&path);
        }
    }
    Pending {
        before,
        backup,
        backup_name,
    }
}

/// 改动后调用：没变化就不记；变了就落一条，返回它。
///
/// 「变化」有两种：声明换了另一张图，或者**同名文件被原地覆盖**（重裁同一组
/// 会算出同一个文件名，直接盖掉上一张）—— 后者靠比内容和备份才看得出来。
pub fn end(
    code: &str,
    slot: &str,
    action: &str,
    note: &str,
    pending: Pending,
) -> Option<ImageEdit> {
    let after = part_of(code)
        .as_ref()
        .and_then(|part| specs::part_image_decl(part, slot))
        .cloned();
    let changed = pending.before != after || content_changed(code, &pending);
    if !changed && action != "回滚" {
        // 什么都没变（比如挂图失败）：备份白做了，删掉。
        // 回滚总要记：同名覆盖时声明没变但内容回去了，那条记录是「再退回去」的依据。
        // 去重之后这份备份可能已经被别的记录引用着，那就不能删。
        if let Some(backup) = pending.backup {
            let shared = load()
                .iter()
                .any(|edit| edit.backup.as_deref() == Some(backup.as_str()));
            if !shared {
                let path = files_dir().join(&backup);
                let _ = std::fs::remove_file(&path);
                thumb::remove_thumb(&path);
            }
        }
        return None;
    }
    let edit = ImageEdit {
        time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        code: normalize_code(code),
        slot: slot.to_string(),
        action: action.to_string(),
        before: pending.before,
        after,
        backup: pending.backup,
        backup_name: pending.backup_name,
        note: note.to_string(),
    };
    let _ = record(edit.clone());
    Some(edit)
}

/// 同名文件是否被原地换掉了（重裁同一组会算出同一个文件名，直接盖掉上一张）。
fn content_changed(code: &str, pending: &Pending) -> bool {
    let (Some(backup), Some(name)) = (pending.backup.as_deref(), pending.backup_name.as_deref())
    else {
        return false;
    };
    let current = image_dir_of(code).join(name);
    let old = files_dir().join(backup);
    current.is_file() && old.is_file() && !specs::same_file_content(&current, &old)
}

/// 把图片备份进 `_history/files/`，返回文件名。
///
/// **按内容去重**：同一张图（比如整组借用的那一份）被不同编号分别改过几次，
/// 以前会存好几份一模一样的拷贝；现在先算内容哈希，命中就复用已有的那份。
/// 文件名带哈希前缀（`b<hash>-原名`），是否真的同一份还要再逐字节比一遍 ——
/// 光看哈希有碰撞的可能，而回滚写错一张图的代价太大。
fn backup_file(path: &std::path::Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let dir = files_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let bytes = std::fs::read(path).ok()?;
    let hash = content_hash(&bytes);
    let prefix = format!("b{hash:016x}-");
    let stem = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());

    // 1) 已经有内容完全一样的一份：直接复用（重裁同一组会反复备份同一张图）
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with(&prefix) {
                continue;
            }
            let candidate = entry.path();
            if std::fs::read(&candidate)
                .map(|old| old == bytes)
                .unwrap_or(false)
            {
                // 缩略图可能在上次清理时丢了，顺手补上
                thumb::ensure_thumb(&candidate);
                return Some(name);
            }
        }
    }

    // 2) 没有就按内容寻址存一份
    let mut target = dir.join(format!("{prefix}{stem}"));
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{prefix}{n}-{stem}"));
        n += 1;
    }
    std::fs::write(&target, &bytes).ok()?;
    // 顺手把缩略图做出来：列表里就不用再解一遍原图（2.7MB 的扫描件要一百多毫秒）
    thumb::make_thumb(&bytes, &thumb::thumb_path_for(&target));
    target
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
}

/// FNV-1a 64：只用来给「可能是同一份」挑候选，命中后再逐字节确认。
fn content_hash(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 某个编号分片里的「部件」对象（读不出来就当没有）。
fn part_of(code: &str) -> Option<Value> {
    let code = normalize_code(code);
    let text = std::fs::read_to_string(specs::shard_path(&code)).ok()?;
    let root: Value = serde_json::from_str(&text).ok()?;
    root.get("部件")
        .and_then(|parts| parts.get(&code))
        .filter(|part| part.is_object())
        .cloned()
}

// ---------------------------------------------------------------------------
// 回滚
// ---------------------------------------------------------------------------

/// 回滚到某条记录**之前**的样子（`index` 是 `load()` 里的下标）。
pub fn rollback(index: usize) -> Result<String, String> {
    let list = load();
    let entry = list
        .get(index)
        .cloned()
        .ok_or_else(|| "这条记录已经不在了（可能刚被清掉）".to_string())?;
    let pending = begin(&entry.code, &entry.slot);
    let summary = restore(
        &entry.code,
        &entry.slot,
        entry.before.as_ref(),
        entry.backup.as_deref(),
        entry.backup_name.as_deref(),
    )?;
    let note = format!(
        "回滚到 {} 之前（{} · {}）",
        entry.time, entry.action, entry.slot
    );
    end(&entry.code, &entry.slot, "回滚", &note, pending);
    Ok(summary)
}

/// 删掉第 `index` 条记录。
///
/// 只是「这一条翻篇了」：备份文件按引用关系回收 —— 同一份备份可能被好几条
/// 记录共用（按内容去重），这里绝不能直接删文件，交给 `collect_garbage`。
pub fn forget(index: usize) -> Result<String, String> {
    let mut list = load();
    if index >= list.len() {
        return Err("这条记录已经不在清单里了（可能刚被清掉）".to_string());
    }
    let edit = list.remove(index);
    save(&list)?;
    collect_garbage(&list);
    Ok(format!(
        "已删掉一条历史：{} · {} · {}",
        edit.time,
        if edit.code.is_empty() {
            "—"
        } else {
            &edit.code
        },
        if edit.action.is_empty() {
            "编辑"
        } else {
            &edit.action
        }
    ))
}

/// 清空全部历史（记录 + 不再被引用的备份图）。
pub fn forget_all() -> Result<usize, String> {
    let count = load().len();
    save(&[])?;
    collect_garbage(&[]);
    Ok(count)
}

/// 把槽位恢复成指定声明；要的图不在了、或者这张图当时是被原地覆盖的，
/// 就从备份把文件内容复原。
pub fn restore(
    code: &str,
    slot: &str,
    decl: Option<&Value>,
    backup: Option<&str>,
    backup_name: Option<&str>,
) -> Result<String, String> {
    let code = normalize_code(code);
    let shard = specs::shard_path(&code);
    if !shard.is_file() {
        return Err(format!("{code} 还没有规格数据，没法回滚"));
    }
    let text =
        std::fs::read_to_string(&shard).map_err(|e| format!("{code} 的数据读不出来：{e}"))?;
    let mut root: Value =
        serde_json::from_str(&text).map_err(|e| format!("{code} 的数据不是合法 JSON（{e}）"))?;

    // 1) 先把文件准备好（声明要的那张图不在了 → 从备份复制回来）
    let mut target_name: Option<String> = None;
    let mut copied = false;
    if let Some(decl) = decl {
        let name = decl
            .get("文件")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "这条记录里没有文件名，回滚不了".to_string())?
            .to_string();
        let path = image_dir_of(&code).join(&name);
        // 文件不在了（被移除/删掉）**或**这张图当时是被原地覆盖的（同名重裁），
        // 都得用备份把内容写回去。名字不同的情况不能乱写，否则会把别的图盖掉。
        let overwritten = backup_name.map(|n| n == name).unwrap_or(false);
        if !path.is_file() || overwritten {
            let backup =
                backup.ok_or_else(|| format!("原图 {name} 已经不在了，这条记录也没有留备份"))?;
            let from = files_dir().join(backup);
            if !from.is_file() {
                return Err(format!("备份 {backup} 不在了，没法还原 {name}"));
            }
            let dir = image_dir_of(&code);
            std::fs::create_dir_all(&dir).map_err(|e| format!("图片目录建不出来：{e}"))?;
            std::fs::copy(&from, &path).map_err(|e| format!("{name} 复原不回去：{e}"))?;
            copied = true;
        }
        target_name = Some(name);
    }

    // 2) 再改声明
    let part = root
        .get_mut("部件")
        .and_then(Value::as_object_mut)
        .and_then(|parts| parts.get_mut(&code))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("{code} 的数据里没有这一条，没法回滚"))?;
    match decl {
        Some(decl) => {
            if !part.get("图").map(Value::is_object).unwrap_or(false) {
                part.insert("图".to_string(), Value::Object(Default::default()));
            }
            if let Some(images) = part.get_mut("图").and_then(Value::as_object_mut) {
                images.insert(slot.to_string(), decl.clone());
            }
        }
        None => {
            // 原来就没挂这张图：摘掉声明即可，磁盘上的文件留着（可能还有别处在用）
            if let Some(images) = part.get_mut("图").and_then(Value::as_object_mut) {
                images.remove(slot);
                if images.is_empty() {
                    part.remove("图");
                }
            }
        }
    }

    let text = serde_json::to_string_pretty(&root).map_err(|e| format!("序列化失败：{e}"))?;
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("{code} 存盘失败：{e}"))?;
    std::fs::rename(&tmp, &shard).map_err(|e| format!("{code} 存盘失败：{e}"))?;

    Ok(match target_name {
        Some(name) if copied => format!("{code} · {slot} → {name}（从备份复原）"),
        Some(name) => format!("{code} · {slot} → {name}"),
        None => format!("{code} · {slot} → 不再挂图"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(backup: Option<&str>) -> ImageEdit {
        ImageEdit {
            time: String::new(),
            code: "Q1".to_string(),
            slot: "规格".to_string(),
            action: "裁剪".to_string(),
            before: None,
            after: None,
            backup: backup.map(str::to_string),
            backup_name: None,
            note: String::new(),
        }
    }

    /// 备份总体积超上限：从最旧的开始丢，丢掉一条就重新算。
    #[test]
    fn trims_oldest_records_when_backups_get_too_big() {
        let mut list: Vec<ImageEdit> = (0..30).map(|i| edit(Some(&format!("b{i}")))).collect();
        let per_file = 10 * 1024 * 1024;
        trim_by_size(&mut list, 100 * 1024 * 1024, |_| per_file);
        // 100MB / 10MB = 10 条
        assert_eq!(list.len(), 10);
    }

    /// 上限再小也要留够 MIN_RECORDS 条：否则一张巨图就能把历史清到只剩一条。
    #[test]
    fn keeps_min_records_even_when_cap_is_tiny() {
        let mut list: Vec<ImageEdit> = (0..30).map(|i| edit(Some(&format!("b{i}")))).collect();
        trim_by_size(&mut list, 0, |_| 10 * 1024 * 1024);
        assert_eq!(list.len(), MIN_RECORDS);
    }

    /// 同一份备份被多条记录共用时，只按一份算体积。
    #[test]
    fn shared_backup_counts_once() {
        let list = vec![edit(Some("same")), edit(Some("same")), edit(Some("other"))];
        assert_eq!(referenced_bytes(&list, &|_| 5), 10);
    }

    /// 没有备份的记录不占体积，也不能因此被提前丢掉（走条数上限那条路）。
    #[test]
    fn records_without_backup_take_no_space() {
        let list = vec![edit(None), edit(None)];
        assert_eq!(referenced_bytes(&list, &|_| 1024), 0);
    }
}

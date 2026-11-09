//! 图片回收站：摘下来的图先挪进 `.trash/`，还能看、还能挂回去。

use super::*;

// ---------------------------------------------------------------------------
// 回收站（浏览 / 挂回去）
// ---------------------------------------------------------------------------

/// 回收站里的一条：文件还在 `.trash/`，但已经从某个槽位摘下来了。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrashItem {
    /// `.trash/` 里的文件名（带时间戳，可能重名加了序号）
    #[serde(rename = "文件", default)]
    pub file: String,
    #[serde(rename = "编号", default)]
    pub code: String,
    #[serde(rename = "槽位", default)]
    pub slot: String,
    #[serde(rename = "时间", default)]
    pub time: String,
    /// 挪进回收站之前的原文件名（挂回去时用回这个名字）
    #[serde(rename = "原名", default)]
    pub original: String,
    #[serde(rename = "大小", default)]
    pub size: u64,
}

impl TrashItem {
    pub fn path(&self) -> PathBuf {
        trash_dir().join(&self.file)
    }

    /// 能不能一键挂回去（不知道编号 / 槽位就只能手动放）。
    pub fn can_restore(&self) -> bool {
        !self.code.is_empty() && IMAGE_SLOTS.contains(&self.slot.as_str())
    }

    pub fn size_text(&self) -> String {
        let kb = self.size as f64 / 1024.0;
        if kb < 1024.0 {
            format!("{kb:.0} KB")
        } else {
            format!("{:.1} MB", kb / 1024.0)
        }
    }
}

fn trash_index_path() -> PathBuf {
    trash_dir().join("index.json")
}

fn read_trash_index() -> Vec<TrashItem> {
    let Ok(text) = std::fs::read_to_string(trash_index_path()) else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    root.get("条目")
        .cloned()
        .and_then(|list| serde_json::from_value::<Vec<TrashItem>>(list).ok())
        .unwrap_or_default()
}

fn write_trash_index(items: &[TrashItem]) -> Result<(), String> {
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收站目录建不出来：{e}"))?;
    let root = serde_json::json!({
        "_meta": {
            "说明": "回收站索引：「移除」「去重」挪走的图都记在这里，界面上的「回收站」读它\
                     显示原编号 / 槽位。「挂回去」成功后会从这里删掉一条。删掉这个文件不影响\
                     还原——界面会退回按文件名猜。"
        },
        "条目": items,
    });
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("回收站索引序列化失败：{e}"))?;
    let path = trash_index_path();
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("回收站索引写不进去：{e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("回收站索引写不进去：{e}"))
}

/// 回收站里的全部条目（最新的在前）。
///
/// 索引里没有的文件（早期版本挪进去的、或者用户自己丢进来的）按文件名尽力解析，
/// 解析不出来也照样列出来 —— 至少能看见、能手动处理。
pub fn trash_items() -> Vec<TrashItem> {
    let mut items = read_trash_index();
    let mut known: std::collections::BTreeSet<String> =
        items.iter().map(|it| it.file.clone()).collect();
    items.retain(|item| item.path().is_file());

    if let Ok(entries) = std::fs::read_dir(trash_dir()) {
        let mut extra: Vec<TrashItem> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".thumb.png") || name.ends_with(".json") || name.ends_with(".tmp") {
                continue;
            }
            if known.contains(&name) {
                continue;
            }
            if let Some(mut item) = parse_trash_name(&name) {
                item.size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                extra.push(item);
                known.insert(name);
            }
        }
        items.extend(extra);
    }

    items.sort_by(|a, b| b.time.cmp(&a.time));
    items
}

/// 从文件名反推「谁 · 哪个槽位」：`20261021-211824-Q126-规格-Q126-规格.png`。
///
/// 只在索引缺失时兜底 —— 编号本身可能带 `-`，所以先按已知槽位名切开，
/// 槽位左边是编号、右边是原文件名（可能带去重序号）。
fn parse_trash_name(name: &str) -> Option<TrashItem> {
    let bytes = name.as_bytes();
    if name.len() < 18 || bytes.get(8) != Some(&b'-') || bytes.get(15) != Some(&b'-') {
        return None;
    }
    let stamp = &name[..15];
    let time = format!(
        "{}-{}-{} {}:{}:{}",
        &stamp[0..4],
        &stamp[4..6],
        &stamp[6..8],
        &stamp[9..11],
        &stamp[11..13],
        &stamp[13..15]
    );
    let rest = &name[16..];
    // 找最先出现的槽位名（`标准件` / `技术条件` / `规格`）
    let mut best: Option<(usize, &str)> = None;
    for slot in IMAGE_SLOTS {
        if let Some(pos) = rest.find(&format!("-{slot}")) {
            if best.map(|(at, _)| pos < at).unwrap_or(true) {
                best = Some((pos, slot));
            }
        }
    }
    let (pos, slot) = best?;
    let code = rest[..pos].trim_matches('-').to_string();
    let mut tail = &rest[pos + 1 + slot.len()..];
    tail = tail.trim_start_matches('-');
    // 同一秒里重复挪同一个槽位会加序号：`2-Q126-规格.png`
    if let Some(dash) = tail.find('-') {
        let head = &tail[..dash];
        if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
            let after = &tail[dash + 1..];
            if !after.is_empty() {
                tail = after;
            }
        }
    }
    Some(TrashItem {
        file: name.to_string(),
        code: normalize_code(&code),
        slot: slot.to_string(),
        time,
        original: tail.to_string(),
        size: 0,
    })
}

/// 把回收站里的一张图挂回它原来的编号 / 槽位。
pub fn restore_from_trash(item: &TrashItem) -> Result<String, String> {
    let path = item.path();
    if !path.is_file() {
        return Err(format!("{} 已经不在了", item.file));
    }
    if !item.can_restore() {
        return Err("这条不知道原来挂在哪个编号 / 槽位，只能手动把文件放回去".to_string());
    }
    let name = item.original.trim();
    let name = if name.is_empty() { None } else { Some(name) };
    let done = attach_image(
        &item.code,
        &item.slot,
        &path,
        name,
        None,
        Some("从回收站挂回"),
        None,
    )?;
    // attach_image 是复制进去的：回收站里这份可以删了
    let _ = std::fs::remove_file(&path);
    crate::thumb::remove_thumb(&path);
    let mut items = read_trash_index();
    items.retain(|it| it.file != item.file);
    let _ = write_trash_index(&items);
    Ok(format!(
        "{} · {} ← {}（从回收站挂回）",
        normalize_code(&item.code),
        item.slot,
        done.name
    ))
}

/// 永久删除回收站里的一张图（不可恢复，界面先确认）。
///
/// 顺手删缩略图、把索引里那条划掉 —— 留着的话下次列表会指向一个不存在的文件。
pub fn purge_trash_item(item: &TrashItem) -> Result<(), String> {
    let path = item.path();
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("删不掉 {}：{e}", path.display()))?;
    }
    crate::thumb::remove_thumb(&path);
    let mut items = read_trash_index();
    items.retain(|it| it.file != item.file);
    let _ = write_trash_index(&items);
    Ok(())
}

/// 清空图片回收站：返回（张数, 字节）。
///
/// 只删 `trash_items()` 能列出来的图（索引里的 + 能按文件名认出来的），
/// 索引文件本身留着。
pub fn purge_trash() -> Result<(usize, u64), String> {
    let items = trash_items();
    let mut count = 0;
    let mut bytes = 0;
    let mut first_err: Option<String> = None;
    for item in &items {
        match purge_trash_item(item) {
            Ok(()) => {
                count += 1;
                bytes += item.size;
            }
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }
    match first_err {
        Some(err) if count == 0 => Err(err),
        Some(err) => Err(format!("删掉 {count} 张，还有删不掉的：{err}")),
        None => Ok((count, bytes)),
    }
}

/// 回收站占用：(条目数, 总字节)。
pub fn trash_usage() -> (usize, u64) {
    let items = trash_items();
    (items.len(), items.iter().map(|item| item.size).sum())
}

/// 移除某个槽位挂的图：先摘掉规格数据里的声明，再把图片文件**挪进回收站**。
///
/// 只动 `images/<编号>/` 里的文件 —— 声明里写的是外部绝对路径时不碰用户的原图。
/// 返回回收站里的路径；本来就没挂图时返回 `None`。
pub fn detach_image(code: &str, slot: &str) -> Result<Option<PathBuf>, String> {
    let code = normalize_code(code);
    if code.is_empty() {
        return Err("编号是空的".to_string());
    }
    if !IMAGE_SLOTS.contains(&slot) {
        return Err(format!(
            "没有「{}」这种图片（可选 {}）",
            slot,
            IMAGE_SLOTS.join("/")
        ));
    }
    let shard = shard_path(&code);
    if !shard.is_file() {
        return Ok(None);
    }
    let text =
        std::fs::read_to_string(&shard).map_err(|e| format!("{} 的数据读不出来：{e}", code))?;
    let mut root: Value =
        serde_json::from_str(&text).map_err(|e| format!("{code} 的数据不是合法 JSON（{e}）"))?;
    let Some(part) = root
        .get_mut("部件")
        .and_then(Value::as_object_mut)
        .and_then(|p| p.get_mut(&code))
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    let name = part
        .get("图")
        .and_then(|i| i.get(slot))
        .and_then(|d| d.get("文件"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let Some(name) = name.filter(|n| !n.trim().is_empty()) else {
        return Ok(None);
    };

    // ---- 先改数据，再删文件：数据没写成就不动磁盘上的图 ----
    let mut removed_slot = false;
    if let Some(images) = part.get_mut("图").and_then(Value::as_object_mut) {
        removed_slot = images.remove(slot).is_some();
        if images.is_empty() {
            part.remove("图");
        }
    }
    if !removed_slot {
        return Ok(None);
    }
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("规格数据序列化失败：{e}"))?;
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("规格数据存盘失败：{e}"))?;
    std::fs::rename(&tmp, &shard).map_err(|e| format!("规格数据存盘失败：{e}"))?;

    let path = image_dir_of(&code).join(&name);
    if path.is_file() {
        let trashed = move_to_trash(&path, &code, slot)?;
        Ok(Some(trashed))
    } else {
        Ok(None)
    }
}

/// 对调两个槽位的图片（`技术条件` ⇄ `规格`）。
///
/// 手册里这两张图常常挨着排版，导入时标反是高频错误。图片文件本身不动
/// （文件名只是标签），只把「图」段里两个槽位的**声明整体互换** ——
/// 页次、说明这些跟着声明一起走，等于交换了两张图的身份。
///
/// 返回 (是否真的换了, 互换后的情况说明)。
pub fn swap_slots(code: &str, a: &str, b: &str) -> Result<bool, String> {
    let code = normalize_code(code);
    if code.is_empty() {
        return Err("编号是空的".to_string());
    }
    if a == b {
        return Err("两个槽位是同一个".to_string());
    }
    for slot in [a, b] {
        if !IMAGE_SLOTS.contains(&slot) {
            return Err(format!(
                "没有「{}」这种图片（可选 {}）",
                slot,
                IMAGE_SLOTS.join("/")
            ));
        }
    }
    let shard = shard_path(&code);
    if !shard.is_file() {
        return Err(format!("{code} 还没有任何规格数据"));
    }
    let text =
        std::fs::read_to_string(&shard).map_err(|e| format!("{} 的数据读不出来：{e}", code))?;
    let mut root: Value =
        serde_json::from_str(&text).map_err(|e| format!("{code} 的数据不是合法 JSON（{e}）"))?;
    let Some(part) = root
        .get_mut("部件")
        .and_then(Value::as_object_mut)
        .and_then(|p| p.get_mut(&code))
    else {
        return Err(format!("{code} 的数据里没有这个编号"));
    };
    let images = part
        .get_mut("图")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("{code} 还没有挂过图"))?;
    let decl_a = images.get(a).cloned();
    let decl_b = images.get(b).cloned();
    if decl_a.is_none() && decl_b.is_none() {
        return Ok(false);
    }
    match decl_b {
        Some(decl) => images.insert(a.to_string(), decl),
        None => images.remove(a),
    };
    match decl_a {
        Some(decl) => images.insert(b.to_string(), decl),
        None => images.remove(b),
    };
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("规格数据序列化失败：{e}"))?;
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n")).map_err(|e| format!("规格数据存盘失败：{e}"))?;
    std::fs::rename(&tmp, &shard).map_err(|e| format!("规格数据存盘失败：{e}"))?;
    Ok(true)
}

/// 回收站目录：`carre/data/specs/.trash/`（「移除」的图都放这儿，不真删）。
pub fn trash_dir() -> PathBuf {
    paths::specs_dir().join(".trash")
}

/// 把一张图**挪进回收站**，返回它在回收站里的路径。
///
/// 挂图是人工一张张挂的，扫错、切错都在所难免；直接删掉意味着那张图只能
/// 重新去手册里找。所以「移除」只摘声明 + 把文件挪到 `.trash/`，
/// 文件名前加时间戳，重复移除同一个槽位也不会互相覆盖。
pub fn move_to_trash(path: &Path, code: &str, slot: &str) -> Result<PathBuf, String> {
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收站目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let stem = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());
    let mut target = dir.join(format!("{stamp}-{}-{slot}-{stem}", normalize_code(code)));
    // 同一秒里移除同一个槽位两次：加序号，别把前一份盖掉
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!(
            "{stamp}-{}-{slot}-{n}-{stem}",
            normalize_code(code)
        ));
        n += 1;
    }
    std::fs::rename(path, &target).map_err(|e| format!("图片挪进回收站失败：{e}"))?;
    // 顺手做张缩略图：回收站列表里要一眼看出是哪张图（原图 2.7MB，现解太慢）
    crate::thumb::ensure_thumb(&target);
    // 记一笔「它原来是谁的、哪个槽位」：文件名里的时间戳会盖掉这些信息，
    // 光靠文件名回推既不牢靠（编号里也有 '-'）也不好看。
    let mut items = read_trash_index();
    items.insert(
        0,
        TrashItem {
            file: target
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            code: normalize_code(code),
            slot: slot.to_string(),
            time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            original: stem.clone(),
            size: std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0),
        },
    );
    // 索引写不进去不影响「图已经安全挪走了」这件事
    let _ = write_trash_index(&items);
    Ok(target)
}

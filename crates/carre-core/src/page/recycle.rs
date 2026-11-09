//! 页面回收站：删页 / 删条目都先挪进 `pages/.trash/`，不真删。

use super::*;

/// 回收目录：`pages/.trash/`。
pub fn trash_dir() -> PathBuf {
    paths::pages_dir().join(".trash")
}

/// 回收站里的工具页：带「几条数据 / 用的哪个模板」。
pub fn trash_list() -> Vec<crate::trash::FileItem> {
    let mut items = crate::trash::list(&trash_dir());
    for item in &mut items {
        item.note = match load_page_from(&item.path) {
            Ok(p) => {
                let template = if p.template.trim().is_empty() {
                    "没绑模板".to_string()
                } else {
                    format!("模板 {}", p.template)
                };
                format!("{} 条 · {template}", p.entries.len())
            }
            Err(_) => "读不出来".to_string(),
        };
    }
    items
}

/// 回收站里跟这份页面文件同批次的图片目录。
///
/// 先按文件名主干精确找（新版本删页时两份已经同名了）；找不到再按
/// 「`<页名>-`」前缀找时间戳最新的一份 —— 旧版本删页时 json 和图片目录
/// 各取了一次时间戳，能差几毫秒，那时候删的页只能靠前缀配。
fn media_trash_for(item: &crate::trash::FileItem) -> Option<PathBuf> {
    let root = paths::pages_dir().join("media").join(".trash");
    let stem = item.path.file_stem().and_then(|s| s.to_str())?.to_string();
    let exact = root.join(&stem);
    if exact.is_dir() {
        return Some(exact);
    }
    let prefix = format!("{}-", item.name.trim());
    if item.name.trim().is_empty() {
        return None;
    }
    let mut best: Option<(String, PathBuf)> = None;
    for entry in std::fs::read_dir(&root).ok()?.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(&prefix) {
            continue;
        }
        if best
            .as_ref()
            .map(|(old, _)| name.as_str() > old.as_str())
            .unwrap_or(true)
        {
            best = Some((name, path));
        }
    }
    best.map(|(_, path)| path)
}

/// 把回收站里的一页还原回去（**连它的图片目录一起**）。
///
/// 删页时 `pages/<页>.json` 和 `pages/media/<页>/` 是同一时刻挪走的，回收站里
/// 两份文件名的主干一模一样；按这个配对，不用猜。
/// 图片目录挪不动（同名的已经在了）不影响页面本身，返回里说明一句。
pub fn restore_from_trash(
    item: &crate::trash::FileItem,
) -> Result<(String, Option<String>), String> {
    let media_trash = media_trash_for(item);
    let landed = crate::trash::restore(item, &paths::pages_dir())?;
    let name = crate::trash::landed_name(&landed);
    let mut warn = None;
    if let Some(media_trash) = media_trash.filter(|path| path.is_dir()) {
        let target = paths::pages_dir().join("media").join(&name);
        if target.exists() {
            warn = Some(format!(
                "页面回来了，但图片目录「{}」已经存在，图片没跟着回来（在 {}）",
                name,
                media_trash.display()
            ));
        } else if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
            if std::fs::rename(&media_trash, &target).is_err() {
                warn = Some(format!(
                    "页面回来了，图片目录没挪回来（在 {}）",
                    media_trash.display()
                ));
            }
        }
    }
    Ok((name, warn))
}

/// 永久删除回收站里的一页：页面 json 和它那批图片目录一起删。
///
/// 这是**不可恢复**的 —— 界面上要先确认。图片目录按 `<页名>-<时间戳>` 配对，
/// 跟还原用的是同一套规则。
pub fn purge_from_trash(item: &crate::trash::FileItem) -> Result<(), String> {
    // 先找图片目录再删 json：配对要用到文件名。
    let media_trash = media_trash_for(item);
    crate::trash::purge(item)?;
    if let Some(media_trash) = media_trash.filter(|path| path.is_dir()) {
        std::fs::remove_dir_all(&media_trash)
            .map_err(|e| format!("页面删了，图片目录删不掉（{}）：{e}", media_trash.display()))?;
    }
    Ok(())
}

/// 清空工具页回收站：页面 json + 挪过去的图片一起删。返回（页数, 字节）。
///
/// `media/.trash/` 里的**目录**都是删页时整目录挪进来的、散**文件**是「清理未引用
/// 图片」挪进来的单张；两者都只属于这一栏，所以一起清掉，别留一堆看不见的残渣。
pub fn purge_all() -> Result<(usize, u64), String> {
    let (count, bytes) = crate::trash::purge_dir(&trash_dir())?;
    let media_trash = paths::pages_dir().join("media").join(".trash");
    let failed = purge_media_trash(&media_trash);
    if failed.is_empty() {
        return Ok((count, bytes));
    }
    // 以前这里是 `let _ = remove_*`：图片还占着几百兆，界面照样弹「已清空」。
    // 清不掉的必须说出来 —— 用户据此才知道是文件被占用、还是该重开程序。
    Err(format!(
        "清空了 {count} 份，但图片回收目录还有 {} 项删不掉（{}）",
        failed.len(),
        failed.join("；")
    ))
}

/// 清空 `media/.trash/`，返回删不掉的项（附原因）。
fn purge_media_trash(dir: &Path) -> Vec<String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // 目录不在 = 本来就没东西可清
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(err) => return vec![format!("{}：{err}", dir.display())],
    };
    let mut failed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let result = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        if let Err(err) = result {
            failed.push(format!("{}：{err}", path.display()));
        }
    }
    failed
}

/// 条目回收目录：`pages/.trash/entries/`。跟「删掉的工具页」分开，因为它俩
/// 的粒度不同 —— 一页是一整份 json，一条只是页里的一行。
pub fn entry_trash_dir() -> PathBuf {
    trash_dir().join("entries")
}

/// 被删条目的回收文件：包一层，记下它原来属于哪一页，还原时才知道放回哪。
#[derive(Serialize, Deserialize)]
struct EntryTrashFile {
    /// 原页面名。
    #[serde(rename = "页面", default)]
    page: String,
    /// 条目本身。
    #[serde(rename = "条目")]
    entry: Entry,
}

/// 把一条条目挪进回收站（不删，只挪）。返回它在回收站里的文件名主干。
///
/// 文件名叫 `<标题>-<时间戳>.json`，和工具页 / 模板的回收站同一套约定；
/// 标题里可能有非法文件名字符，这里只取能安全当名字的前 40 个字符，
/// 取不到就用「未命名条目」。
pub fn trash_entry(page_name: &str, entry: &Entry) -> Result<PathBuf, String> {
    let dir = entry_trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("条目回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let title = entry
        .title
        .trim()
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(40)
        .collect::<String>();
    let stem = if title.is_empty() {
        "未命名条目".to_string()
    } else {
        title
    };
    let target = dir.join(format!("{stem}-{stamp}.json"));
    let payload = EntryTrashFile {
        page: page_name.to_string(),
        entry: entry.clone(),
    };
    let text =
        serde_json::to_string_pretty(&payload).map_err(|e| format!("条目序列化失败：{e}"))?;
    std::fs::write(&target, text).map_err(|e| format!("条目写不进回收站：{e}"))?;
    Ok(target)
}

/// 列出条目回收站里的条目，note 填「原来属于哪一页」。
pub fn entry_trash_list() -> Vec<crate::trash::FileItem> {
    let mut items = crate::trash::list(&entry_trash_dir());
    for item in &mut items {
        item.note = match std::fs::read_to_string(&item.path) {
            Ok(text) => {
                match serde_json::from_str::<EntryTrashFile>(text.trim_start_matches('\u{feff}')) {
                    Ok(payload) => {
                        if payload.page.trim().is_empty() {
                            "来源页不明".to_string()
                        } else {
                            format!("来自「{}」", payload.page)
                        }
                    }
                    Err(_) => "读不出来".to_string(),
                }
            }
            Err(_) => "读不出来".to_string(),
        };
    }
    items
}

/// 把回收站里的一条条目还原回原页面（追加到末尾，重分配 id）。
///
/// 原页面已经不在了就报错：没法凭空猜放哪，让用户自己处理。
pub fn restore_entry_from_trash(item: &crate::trash::FileItem) -> Result<String, String> {
    let text = std::fs::read_to_string(&item.path).map_err(|e| format!("条目读不出来：{e}"))?;
    let payload: EntryTrashFile = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("条目格式不对：{e}"))?;
    let page_name = payload.page.trim();
    if page_name.is_empty() {
        return Err("这条条目没记下来源页，手动到回收目录里处理".to_string());
    }
    // 「读页面 → 加一条 → 写回」要在锁里，不然和同时进行的编辑互相覆盖
    let mut entry = payload.entry.clone();
    entry.id.clear();
    let title = entry.title.clone();
    update(page_name, |page| {
        page.add(entry);
        Ok(())
    })?;
    // 页面确实写进去了才清回收站里的那份；反过来的话写失败就等于永久删了
    crate::trash::purge(item)?;
    Ok(if title.trim().is_empty() {
        format!("「{page_name}」里加回一条")
    } else {
        format!("「{title}」回到「{page_name}」")
    })
}

/// 永久清空条目回收站。返回（条数, 字节）。
pub fn purge_entry_trash() -> Result<(usize, u64), String> {
    crate::trash::purge_dir(&entry_trash_dir())
}

/// 删页面：挪进 `pages/.trash/`。整页数据动辄几百条，直接删太狠。
pub fn delete_page(name: &str) -> Result<PathBuf, String> {
    let path = page_path(name)?;
    let dir = trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("页面");
    let target = dir.join(format!("{stem}-{stamp}.json"));
    std::fs::rename(&path, &target).map_err(|e| format!("页面挪进回收目录失败：{e}"))?;
    Ok(target)
}

//! 工具页里「图片块」的落库：选进来的文件**拷进数据目录**，块里只存相对路径。
//!
//! 为什么不能只存绝对路径：块里存 `E:\某处\IMG_0001.jpg` 时，图一挪位置、
//! 换台机器、或者把 `carre/data` 拷给别人看，这条记录就只剩「读不出来」。
//! 数据要能跟着数据目录走，所以走「拷进来 + 存相对路径」。
//!
//! **存哪一段**：`media/<页名>/<文件名>` —— 相对 `carre/data/pages/`。
//! 不写 `carre/data/...` 这种「相对项目根」的长串：数据目录一搬（只带 `data`）
//! 就断；也不写绝对路径。老数据里的两种写法 `resolve` 都认，
//! 打开条目时会由 `normalize` 顺手改写成新写法（存一次就干净了）。
//!
//! 与 `specs::attach_image`（挂图）同一套思路，差别只在目的地：
//! 挂图去 `specs/images/<编号>/`，这里去 `pages/media/<页名>/`。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::paths;
use crate::template::safe_name;

/// 认得的图片扩展名（清理孤儿文件时用）。
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"];

/// 一页的图片目录：`carre/data/pages/media/<页名>/`。
pub fn media_dir(page: &str) -> PathBuf {
    let name = safe_name(page).unwrap_or_else(|_| "未命名".to_string());
    paths::pages_dir().join("media").join(name)
}

/// 块里的字符串 → 真实路径。
///
/// 认三种写法：
/// - 绝对路径（老数据，原样返回）；
/// - `media/<页名>/x.png`（现在写的，按 `pages/` 拼）；
/// - 其它相对路径（老的 `carre/data/...`，按项目根拼）。
pub fn resolve(stored: &str) -> PathBuf {
    let text = stored.trim();
    if text.is_empty() {
        return PathBuf::new();
    }
    let path = Path::new(text);
    let flat = text.replace('\\', "/");
    if path.is_absolute() {
        // 老数据里存过数据目录的绝对路径；目录布局迁到 json/pages、library/specs
        // 之后要改指新位置，否则升级前挂的图片全部打不开。
        if let Some(pos) = flat.find("/carre/data/") {
            if let Some(mapped) = map_legacy_data_rel(&flat[pos + "/carre/data/".len()..]) {
                return mapped;
            }
        }
        return path.to_path_buf();
    }
    if flat.starts_with("media/") {
        return paths::pages_dir().join(flat);
    }
    if let Some(rest) = flat.strip_prefix("carre/data/") {
        if let Some(mapped) = map_legacy_data_rel(rest) {
            return mapped;
        }
    }
    paths::base_dir().join(flat)
}

/// 旧布局 `carre/data/<rest>` → 新三类目录（页面 / 规格分片 / 其它内容）。
fn map_legacy_data_rel(rest: &str) -> Option<PathBuf> {
    if let Some(tail) = rest.strip_prefix("pages/") {
        return Some(paths::pages_dir().join(tail));
    }
    if let Some(tail) = rest.strip_prefix("specs/") {
        return Some(paths::specs_dir().join(tail));
    }
    if rest.starts_with("templates/")
        || rest.starts_with("checks/")
        || rest.starts_with("harness/")
        || rest.starts_with("terminal-codes/")
        || rest.starts_with("harness-codes/")
        || rest.starts_with("connector-codes/")
    {
        return Some(paths::json_dir().join(rest));
    }
    if rest == "electric.json" {
        return Some(paths::library_dir().join("connector_library.json"));
    }
    if rest.starts_with("standard_parts.json")
        || rest.starts_with("page_groups.json")
        || rest.starts_with("connector_library.json")
        || rest.starts_with("symbol_library.json")
    {
        return Some(paths::library_dir().join(rest));
    }
    None
}

/// 真实路径 → 该写进块里的值（相对 `pages/`，实在不在里面才退回相对项目根）。
///
/// 图片块与附件块共用（见 [`crate::attach`]）：两边都得把「拷进来的文件」
/// 写成 `media/<页名>/x.ext` 这种跟着数据目录走的相对路径。
pub fn stored_form(path: &Path) -> String {
    if let Ok(rel) = path.strip_prefix(paths::pages_dir()) {
        return rel.to_string_lossy().replace('\\', "/");
    }
    if let Ok(rel) = path.strip_prefix(paths::base_dir()) {
        return rel.to_string_lossy().replace('\\', "/");
    }
    path.to_string_lossy().replace('\\', "/")
}

/// 把块里的旧写法（绝对路径 / `carre/data/...`）改写成 `media/<页名>/x.png`。
///
/// 文件不在就原样返回（只统一斜杠）：路径错了该让人看见错，而不是被悄悄「修」
/// 成一个看着对、其实也不存在的路径。
pub fn normalize(stored: &str) -> String {
    let text = stored.trim();
    if text.is_empty() {
        return String::new();
    }
    let real = resolve(text);
    if !real.is_file() {
        return text.replace('\\', "/");
    }
    stored_form(&real)
}

/// 把一个外面的图片拷进这一页的图片目录，返回**该写进块里的值**。
///
/// 已经是本页目录里的文件就原样用（重复「选图」不会越拷越多）；
/// 否则按「原名-内容指纹.扩展名」落一份 —— 同一张图选第二次会命中同名，
/// 直接复用，不会产生两份拷贝。
pub fn import(page: &str, source: &Path) -> Result<String, String> {
    if !source.is_file() {
        return Err(format!("找不到这个文件：{}", source.display()));
    }
    let dir = media_dir(page);

    if source.parent() == Some(dir.as_path()) {
        return Ok(stored_form(source));
    }

    let bytes = std::fs::read(source).map_err(|err| format!("读不了源文件：{err}"))?;
    let name = target_name(source, &bytes);

    std::fs::create_dir_all(&dir).map_err(|err| format!("建不了图片目录：{err}"))?;
    let target = dir.join(&name);
    if target.is_file() {
        // 同名同内容：之前就拷过了，直接用
        return Ok(stored_form(&target));
    }
    std::fs::write(&target, &bytes).map_err(|err| format!("拷不进图片目录：{err}"))?;
    Ok(stored_form(&target))
}

/// `IMG_0001.jpg` → `IMG_0001-1a2b3c4d.jpg`。指纹取内容，同名不同图也不会互相覆盖。
fn target_name(source: &Path, bytes: &[u8]) -> String {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    let fingerprint = format!("{:08x}", hasher.finish() as u32);

    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "图片".to_string());
    let stem = sanitize_stem(&stem);
    // 扩展名要跟着**文件头**走：图库里一堆 `*_thumbnail.png` 其实是 WebP，
    // 照原样落库的话，用别的看图软件打开、导出给别人看都是错的
    // （我们自己已经按内容解码，但名字骗人不该一路传下去）。
    let claimed = source
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
    let actual = crate::imaging::extension_of(bytes);
    let ext = match (claimed, actual) {
        (Some(claimed), Some(actual)) if !crate::imaging::extension_matches(&claimed, bytes) => {
            Some(actual.to_string())
        }
        (Some(claimed), _) => Some(claimed),
        (None, Some(actual)) => Some(actual.to_string()),
        (None, None) => None,
    };
    match ext {
        Some(ext) => format!("{stem}-{fingerprint}.{ext}"),
        None => format!("{stem}-{fingerprint}"),
    }
}

/// 文件名只留「不会在 Windows 上炸」的字符；太长的截到 60 个字符（按字符算）。
///
/// 附件块复用（见 [`crate::attach::copy_into`]）：那边保留原文件名，所以同样
/// 要过一遍这套清洗。
pub fn sanitize_stem(stem: &str) -> String {
    let mut out: String = stem
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(60)
        .collect();
    // Windows 不允许文件名以点或空格结尾
    while out.ends_with(' ') || out.ends_with('.') {
        out.pop();
    }
    if out.is_empty() {
        "图片".to_string()
    } else {
        out
    }
}

/// 一张「没有任何工具页引用」的图片。
pub struct OrphanFile {
    pub path: PathBuf,
    /// 显示用的相对路径：`media/<页名>/x.png`。
    pub rel: String,
    pub size: u64,
}

/// 扫 `pages/media/` 下所有图片，挑出没有任何页面引用的那些。
///
/// 用途：删页 / 删条目之后，图片文件会留在磁盘上（数据是数据、磁盘是磁盘），
/// 越攒越多还占地方。这里做一次「谁在用」的对照：把每个 `pages/*.json` 里
/// 所有字符串形式的图片路径解析成真实路径收进集合，剩下没被收进去的就是没人用的。
///
/// 保守起见：**只要有任何字段提到这个文件就算在用**（不管那个块是什么类型），
/// 宁可少报，也不要误删别人还指着的东西。
///
/// 注意：这只扫 `pages/media/`。标准件目录的图在 `specs/images/`，由
/// [`scan_specs_orphans`] 负责，调用方通常两个都扫（见 [`scan_all_orphans`]）。
pub fn scan_orphans() -> Vec<OrphanFile> {
    let used = referenced_images();
    let media_root = paths::pages_dir().join("media");
    let mut out = Vec::new();
    let mut ctx = ScanCtx::noop();
    let _ = collect_unused(&media_root, &media_root, "media", &used, &mut out, &mut ctx);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// 扫 `specs/images/` 下所有图片，挑出没有任何规格分片引用的那些。
///
/// 跟 [`scan_orphans`] 同一套「谁在用」的对照：把每个 `specs/parts/*.json` 里
/// 「图.标准件 / 图.技术条件 / 图.规格」声明的文件名解析成真实路径收进集合，
/// `specs/images/` 下没被收进去的就是没人用的（删条目 / 换图后留下的）。
pub fn scan_specs_orphans() -> Vec<OrphanFile> {
    let used = specs_referenced_images();
    let root = paths::images_dir();
    let mut out = Vec::new();
    let mut ctx = ScanCtx::noop();
    let _ = collect_unused(&root, &root, "specs/images", &used, &mut out, &mut ctx);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// 两个目录一起扫：`pages/media/` + `specs/images/`（设置面板「清理未使用的图片」用）。
pub fn scan_all_orphans() -> Vec<OrphanFile> {
    let mut out = scan_orphans();
    out.extend(scan_specs_orphans());
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// 扫描取消时的错误文本（命令层原样透给前端）。
pub const CANCELLED: &str = "已取消";

/// 扫描进度：`(已完成, 总数, 当前文件)` → 返回 `false` 表示取消。
pub type ScanProgress<'a> = dyn FnMut(u64, u64, &str) -> bool + 'a;

struct ScanCtx<'a> {
    done: u64,
    total: u64,
    on: Option<&'a mut ScanProgress<'a>>,
}

impl<'a> ScanCtx<'a> {
    fn noop() -> Self {
        Self {
            done: 0,
            total: 0,
            on: None,
        }
    }

    /// 记一个文件并汇报；`Err` 表示被取消。
    fn step(&mut self, name: &str) -> Result<(), String> {
        self.done += 1;
        let Some(on) = self.on.as_deref_mut() else {
            return Ok(());
        };
        if self.done % 20 != 0 && self.done < self.total {
            return Ok(());
        }
        if on(self.done, self.total, name) {
            Ok(())
        } else {
            Err(CANCELLED.to_string())
        }
    }

    /// 阶段切换（数引用那一步没有逐文件进度，但要让用户知道在干什么）。
    fn stage(&mut self, text: &str) {
        if let Some(on) = self.on.as_deref_mut() {
            on(self.done, self.total, text);
        }
    }
}

/// 带进度、可取消的整库扫描。
///
/// 先数一遍图片总数（`read_dir` 递归，不读内容），进度条才是确定的；
/// 然后两个目录各扫一遍，每 20 个文件汇报一次并查取消标志。
pub fn scan_all_orphans_with(on: &mut ScanProgress<'_>) -> Result<Vec<OrphanFile>, String> {
    let media_root = paths::pages_dir().join("media");
    let specs_root = paths::images_dir();
    let total = count_images(&media_root) + count_images(&specs_root);
    let mut ctx = ScanCtx {
        done: 0,
        total,
        on: Some(on),
    };

    ctx.stage("收集页面引用…");
    let used = referenced_images();
    let mut out = Vec::new();
    collect_unused(&media_root, &media_root, "media", &used, &mut out, &mut ctx)?;

    ctx.stage("收集规格分片引用…");
    let used = specs_referenced_images();
    collect_unused(
        &specs_root,
        &specs_root,
        "specs/images",
        &used,
        &mut out,
        &mut ctx,
    )?;

    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

/// 数一遍要扫多少张图（跳过 `.trash` 与不算图片的文件，口径与收集时一致）。
fn count_images(dir: &Path) -> u64 {
    let mut total = 0;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".trash" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            total += count_images(&path);
        } else if looks_like_image(&name) {
            total += 1;
        }
    }
    total
}

/// 所有页面里引用到的图片（真实路径的小写形式，便于不区分大小写比对）。
fn referenced_images() -> HashSet<String> {
    let mut used = HashSet::new();
    let Ok(entries) = std::fs::read_dir(paths::pages_dir()) else {
        return used;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(entries) = value.get("条目").and_then(|v| v.as_array()) else {
            continue;
        };
        for entry in entries {
            let Some(blocks) = entry.get("块").and_then(|v| v.as_object()) else {
                continue;
            };
            for value in blocks.values() {
                for text in strings_of(value) {
                    mark_used(&text, &mut used);
                }
            }
        }
    }
    used
}

/// 所有规格分片里引用到的图片（真实路径的小写形式）。
///
/// 每个 `specs/parts/<编号>.json` 的 `部件.<编号>.图.<槽位>.文件` 声明一张图，
/// 用 `specs::part_image_path` 解析成真实路径（`images/<编号>/` 优先，其次
/// `images/`、规格目录，绝对路径直接认）。
fn specs_referenced_images() -> HashSet<String> {
    let mut used = HashSet::new();
    let Ok(entries) = std::fs::read_dir(paths::specs_dir().join("parts")) else {
        return used;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(parts) = value.get("部件").and_then(|v| v.as_object()) else {
            continue;
        };
        for (code, part) in parts {
            for slot in crate::specs::IMAGE_SLOTS {
                if let Some(image) = crate::specs::part_image_path(part, slot, Some(code)) {
                    used.insert(key_of(&image));
                }
            }
        }
    }
    used
}

/// 扫 `specs/images/` 这棵树，挑出没人引用的图片（比 `collect_unused` 多一层：
/// specs 的图按「编号」分子目录，rel 要带出 `specs/images/<编号>/` 前缀）。

/// 把一个 JSON 值里所有的字符串摊平（数组 / 嵌套数组都拆）。
fn strings_of(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::String(text) => vec![text.clone()],
        serde_json::Value::Array(list) => list.iter().flat_map(strings_of).collect(),
        _ => Vec::new(),
    }
}

fn mark_used(text: &str, used: &mut HashSet<String>) {
    let trimmed = text.trim();
    if trimmed.is_empty() || !looks_like_image(trimmed) {
        return;
    }
    let real = resolve(trimmed);
    used.insert(key_of(&real));
}

fn looks_like_image(text: &str) -> bool {
    Path::new(text)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| IMAGE_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// 路径比对键：统一小写 + 正斜杠（Windows 不区分大小写）。
fn key_of(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// 递归挑出没人引用的图片。
///
/// 两个目录（`pages/media` 与 `specs/images`）的规则**只差一个路径前缀**，
/// 所以合成一个：以前是两份几乎一样的递归，改一处忘另一处就会两边判断不一致。
fn collect_unused(
    dir: &Path,
    root: &Path,
    prefix: &str,
    used: &HashSet<String>,
    out: &mut Vec<OrphanFile>,
    ctx: &mut ScanCtx<'_>,
) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".trash" {
            continue;
        }
        if path.is_dir() {
            collect_unused(&path, root, prefix, used, out, ctx)?;
            continue;
        }
        if !looks_like_image(&name) {
            continue;
        }
        ctx.step(&name)?;
        if used.contains(&key_of(&path)) {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .map(|rel| format!("{prefix}/{}", rel.to_string_lossy().replace('\\', "/")))
            .unwrap_or_else(|_| name.clone());
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        out.push(OrphanFile { path, rel, size });
    }
    Ok(())
}

/// 图片回收目录：`carre/data/pages/media/.trash/`。
fn media_trash_dir() -> PathBuf {
    paths::pages_dir().join("media").join(".trash")
}

/// specs 图片的回收目录：`carre/data/specs/images/.trash/`。
fn specs_trash_dir() -> PathBuf {
    paths::images_dir().join(".trash")
}

/// 按图片所在目录挑回收目录：specs 的图去 specs/images/.trash，其余去
/// pages/media/.trash。
fn trash_dir_for(path: &Path) -> PathBuf {
    if path.starts_with(paths::images_dir()) {
        specs_trash_dir()
    } else {
        media_trash_dir()
    }
}

/// 把一张没人用的图片挪进回收目录（不永久删除）。
pub fn trash_file(path: &Path) -> Result<PathBuf, String> {
    let dir = trash_dir_for(path);
    std::fs::create_dir_all(&dir).map_err(|err| format!("建不了回收目录：{err}"))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "图片".to_string());
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let mut target = dir.join(format!("{stamp}-{name}"));
    let mut guard = 1;
    while target.exists() && guard < 100 {
        target = dir.join(format!("{stamp}-{guard}-{name}"));
        guard += 1;
    }
    std::fs::rename(path, &target).map_err(|err| format!("挪不进回收目录：{err}"))?;
    // 这一页 / 这一编号的图都清完了就把空目录收掉，别留一堆空壳
    if let Some(parent) = path.parent() {
        let keep_root = if path.starts_with(paths::images_dir()) {
            paths::images_dir()
        } else {
            paths::pages_dir().join("media")
        };
        if parent != keep_root {
            let empty = std::fs::read_dir(parent)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(false);
            if empty {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
    Ok(target)
}

/// 删工具页时，把这一页的图片目录整个挪进 `media/.trash/`。
///
/// `stem` 传入页面 json 在回收站里的文件名主干，**两份用同一个名字** ——
/// 还原 / 清空时按名字配对，各取一次时间戳就会差几毫秒，配不上。
/// 传 `None` 才自己取时间戳（老调用 / 单独挪目录）。
///
/// 空目录直接删掉（不留一个空壳在回收站里）；没有目录就返回 `None`。
pub fn trash_page_dir(page: &str, stem: Option<&str>) -> Result<Option<PathBuf>, String> {
    let dir = media_dir(page);
    if !dir.is_dir() {
        return Ok(None);
    }
    let empty = std::fs::read_dir(&dir)
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(false);
    if empty {
        let _ = std::fs::remove_dir(&dir);
        return Ok(None);
    }
    let trash = media_trash_dir();
    std::fs::create_dir_all(&trash).map_err(|err| format!("建不了回收目录：{err}"))?;
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "页面".to_string());
    let folder = match stem.filter(|s| !s.trim().is_empty()) {
        Some(stem) => stem.to_string(),
        None => format!(
            "{name}-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S%.3f")
        ),
    };
    let target = trash.join(folder);
    std::fs::rename(&dir, &target).map_err(|err| format!("图片目录挪不进回收：{err}"))?;
    Ok(Some(target))
}

/// 给工具页改名时，把它的图片目录一起改名（`media/旧名/` → `media/新名/`）。
///
/// 改名只应该改**目录名**：块里存的是 `media/<页名>/x.png`，目录跟着改，
/// 页面 JSON 里的相对路径就得跟着重写 —— 那一步在页面层做（见
/// `page::rename_page`），这里只负责把文件挪过去。
///
/// 老目录不存在 / 是空的就返回 `Ok(false)`；新目录已经存在（同名页删过又建）
/// 时报错，不合并 —— 两份图片混在一起，谁也说不清哪张是这一页的。
pub fn rename_page_dir(from: &str, to: &str) -> Result<bool, String> {
    let old = media_dir(from);
    let new = media_dir(to);
    if !old.is_dir() || old == new {
        return Ok(false);
    }
    if new.exists() {
        return Err(format!("新页的图片目录已经存在：{}", new.display()));
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("建不了 media 目录：{err}"))?;
    }
    std::fs::rename(&old, &new).map_err(|err| format!("图片目录改名失败：{err}"))?;
    Ok(true)
}

/// 把「页名」从 `old` 换成 `new` 时，块里的图片路径也要跟着改：
/// `media/旧名/x.png` → `media/新名/x.png`。
///
/// 只改**本页目录下的**那一段，别的路径（绝对路径、别人的目录）一律不动。
pub fn retarget_page_paths(value: &mut serde_json::Value, old: &str, new: &str) {
    let old_prefix = format!("media/{old}/");
    let new_prefix = format!("media/{new}/");
    match value {
        serde_json::Value::String(text) => {
            if let Some(rest) = text.strip_prefix(&old_prefix) {
                *text = format!("{new_prefix}{rest}");
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                retarget_page_paths(item, old, new);
            }
        }
        serde_json::Value::Object(map) => {
            for (_, item) in map.iter_mut() {
                retarget_page_paths(item, old, new);
            }
        }
        _ => {}
    }
}

///
/// 导出 Markdown 时要用：`.md` 落在哪都得能找到图。
pub fn relative_from(from_dir: &Path, to: &Path) -> String {
    let flat = |path: &Path| -> Option<(String, Vec<String>)> {
        let mut comps = path.components();
        let first = comps.next()?;
        let prefix = first.as_os_str().to_string_lossy().to_string();
        let parts: Vec<String> = comps
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect();
        Some((prefix, parts))
    };
    let (Some((a_drive, a_parts)), Some((b_drive, b_parts))) = (flat(from_dir), flat(to)) else {
        return to.to_string_lossy().replace('\\', "/");
    };
    if !a_drive.eq_ignore_ascii_case(&b_drive) {
        return to.to_string_lossy().replace('\\', "/");
    }
    let common = a_parts
        .iter()
        .zip(b_parts.iter())
        .take_while(|(x, y)| x == y)
        .count();
    let mut out: Vec<String> = vec!["..".to_string(); a_parts.len() - common];
    out.extend(b_parts[common..].iter().cloned());
    if out.is_empty() {
        ".".to_string()
    } else {
        out.join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_from_walks_up_and_down() {
        let from = Path::new("C:/CarR/carre/data/pages");
        let to = Path::new("C:/CarR/carre/data/pages/media/页1/a.jpg");
        assert_eq!(relative_from(from, to), "media/页1/a.jpg");

        let to_other = Path::new("C:/CarR/导出/图/a.jpg");
        assert_eq!(relative_from(from, to_other), "../../../导出/图/a.jpg");
    }

    #[test]
    fn relative_from_falls_back_to_absolute_on_other_drive() {
        let from = Path::new("C:/a");
        let to = Path::new("D:/b/c.jpg");
        assert_eq!(relative_from(from, to), "D:/b/c.jpg");
    }

    #[test]
    fn target_name_keeps_stem_and_adds_fingerprint() {
        let name = target_name(Path::new("C:/x/IMG_0001.JPG"), b"abc");
        assert!(name.starts_with("IMG_0001-"), "{name}");
        assert!(name.ends_with(".jpg"), "{name}");
        // 同名不同内容 → 不同文件名（不会互相覆盖）
        assert_ne!(name, target_name(Path::new("C:/x/IMG_0001.JPG"), b"xyz"));
    }

    #[test]
    fn target_name_uses_real_format_when_extension_lies() {
        // `*_thumbnail.png` 其实是 WebP —— 落库要按真格式起名
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&32u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBPVP8 ");
        bytes.extend_from_slice(&[0u8; 24]);
        let name = target_name(Path::new("C:/x/IMG_0001.png"), &bytes);
        assert!(name.ends_with(".webp"), "{name}");
    }

    #[test]
    fn sanitize_stem_strips_windows_hostile_chars() {
        assert_eq!(sanitize_stem("a/b:c*?"), "a_b_c__");
        assert_eq!(sanitize_stem("   "), "图片");
        assert_eq!(sanitize_stem("尾巴. "), "尾巴");
    }

    #[test]
    fn resolve_honours_both_shapes() {
        assert_eq!(resolve(""), PathBuf::new());
        let absolute = resolve("C:/x/y.jpg");
        assert!(absolute.is_absolute());
        // 新写法：相对 pages 目录
        let fresh = resolve("media/某页/a.jpg");
        assert_eq!(fresh, paths::pages_dir().join("media/某页/a.jpg"));
        // 老写法：相对项目根
        let legacy = resolve("carre/data/pages/media/p/a.jpg");
        assert!(legacy.starts_with(paths::base_dir()));
        assert!(!legacy.starts_with(paths::pages_dir().join("carre")));
    }
}

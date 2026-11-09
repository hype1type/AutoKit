//! 模板的存读：一个模板一个 JSON 文件，`templates/<名字>.json`。
//!
//! 锁定的模板（工具页自己带来的那套）不许改结构，`save_*` 会挡回去。

use super::*;

// ---------------------------------------------------------------------------
// 文件读写
// ---------------------------------------------------------------------------

/// 模板列举用的一条摘要（列表上显示，不必为它读全部内容）。
#[derive(Clone, Debug)]
pub struct TemplateMeta {
    /// 文件名主干 —— 页面靠它引用模板。
    pub name: String,
    /// 模板里写的名称（可能跟文件名不同，手工改过文件时会这样）。
    pub title: String,
    pub blocks: usize,
    pub has_table: bool,
    pub note: String,
    /// 随工具页锁定（模板页只让看，不让改）。
    pub locked: bool,
    /// 读不出来的原因。有值就说明这个文件坏了，界面上该标红。
    pub error: Option<String>,
}

/// 把名字变成能当文件名的样子。
///
/// 用户会往名字里打 `/`、`:`、`"`，Windows 上这些字符建不出文件；
/// 一律换成下划线并去掉结尾的点和空格（Windows 会自己吃掉，导致找不到文件）。
pub fn safe_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("名字不能为空".to_string());
    }
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => out.push('_'),
            c if c.is_control() => out.push('_'),
            c => out.push(c),
        }
    }
    let out = out.trim_end_matches(['.', ' ']).to_string();
    if out.is_empty() {
        return Err("这个名字里全是不能用于文件名的字符".to_string());
    }
    if out.starts_with('.') {
        return Err("名字不能以「.」开头".to_string());
    }
    let mut chars: Vec<char> = out.chars().collect();
    if chars.len() > 60 {
        chars.truncate(60);
    }
    let name: String = chars.into_iter().collect();
    // Windows 的设备名不能当文件名，加个后缀绕开
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.iter().any(|r| name.eq_ignore_ascii_case(r)) {
        return Ok(format!("{name}_"));
    }
    Ok(name)
}

/// 模板文件路径（顺带挡住 `../` 这类路径穿越）。
pub fn template_path(name: &str) -> Result<PathBuf, String> {
    let file = safe_name(name)?;
    Ok(paths::templates_dir().join(format!("{file}.json")))
}

pub fn load_template(name: &str) -> Result<Template, String> {
    load_template_from(&template_path(name)?)
}

/// 一个新的模板 ID。
///
/// 不引 uuid：时间戳（纳秒）+ 进程内计数器已经够用 —— 同一毫秒内建两个模板
/// 也能分开，而且这个值只需要在本机的 `templates/` 目录里唯一。
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("t{nanos:x}-{seq:x}")
}

/// 给还没有 ID 的模板补一个并写回（老文件）。
///
/// 只在真的缺 ID 时写盘；写回绕开「锁定」检查 —— ID 是内部元数据，不是用户内容，
/// 锁定的模板（随工具页建的那种）也需要它。
pub fn ensure_ids() {
    let Ok(entries) = std::fs::read_dir(paths::templates_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(mut template) =
            serde_json::from_str::<Template>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if !template.id.trim().is_empty() {
            continue;
        }
        template.id = new_id();
        // 读不出来的（比本机新 / 校验不过）就算了：下一次正常的保存会带上 ID
        let _ = save_template_to_locked(&template, &path);
    }
}

/// 按 ID 找模板：返回（文件名主干, 模板）。
///
/// 认不出 ID 的模板跳过，不因为一个坏文件让整页打不开。
pub fn by_id(id: &str) -> Option<(String, Template)> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    let entries = std::fs::read_dir(paths::templates_dir()).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(template) = serde_json::from_str::<Template>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if template.id.trim() != id {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        return Some((stem, template));
    }
    None
}

/// 工具页该用哪个模板：**先按 ID**，ID 对不上（老数据 / ID 被手工删了）才退回按名字。
///
/// 返回（文件名主干, 模板）。名字那条路也要求模板真的存在 —— 宁可不给模板，
/// 也不要拿一份猜的模板把条目按错的块渲染出来。
pub fn resolve_for_page(page: &crate::page::Page) -> Option<(String, Template)> {
    if let Some(hit) = by_id(&page.template_id) {
        return Some(hit);
    }
    let name = page.template.trim();
    if name.is_empty() {
        return None;
    }
    let template = load_template(name).ok()?;
    Some((name.to_string(), template))
}

/// 从指定文件读模板。文件头带 BOM 也认（有人会用记事本改一下）。
pub fn load_template_from(path: &Path) -> Result<Template, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("模板读不出来：{e}"))?;
    let text = text.trim_start_matches('\u{feff}');
    let mut template: Template =
        serde_json::from_str(text).map_err(|e| format!("模板格式不对：{e}"))?;
    if template.name.trim().is_empty() {
        template.name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
    }
    // 版本守卫放在改名之后：报错时能说出模板的名字，而不是一个文件路径。
    // 比本机新的模板一律读不进来 —— 读不进来就不会被保存时降级写回（见 `schema`）。
    crate::schema::check(
        &format!("模板「{}」", template.name),
        template.version,
        FORMAT_VERSION,
    )?;
    Ok(template)
}

/// 存模板：先校验，再写临时文件改名。
///
/// 磁盘上那份如果已经「随工具页锁定」，内容又变了，这里拒绝覆盖 —— 界面会把
/// 按钮藏起来，但文件可能被别的途径写，落盘这一层守住才算数。
pub fn save_template(template: &Template) -> Result<PathBuf, String> {
    let _guard = crate::store::write_guard();
    save_template_locked(template)
}

/// 真正写盘（**调用方必须已经持有写锁**）。见 `crate::store`。
fn save_template_locked(template: &Template) -> Result<PathBuf, String> {
    if let Some(err) = template.first_error() {
        return Err(err);
    }
    let path = template_path(&template.name)?;
    check_not_locked(template, &path)?;
    save_template_to_locked(template, &path)?;
    Ok(path)
}

/// 磁盘上那份若已「随工具页锁定」、内容又变了，拒绝覆盖。
///
/// 界面会把按钮藏起来，但文件可能被别的途径写，落盘这一层守住才算数。
fn check_not_locked(template: &Template, path: &Path) -> Result<(), String> {
    if let Ok(existing) = load_template_from(path) {
        if existing.locked && !existing.same_content(template) {
            return Err(LOCKED_MESSAGE.to_string());
        }
    }
    Ok(())
}

/// 在写锁里做一次「读整份模板 → 你改 → 写回」，返回你给的返回值。
///
/// 与 `page::update` 同一个道理（见 `crate::store`）：改模板别自己 `load_template`
/// 了再 `save_template`，中间的空档足以让另一个命令插进来把整份覆盖掉。
///
/// 闭包返回 `Err` 时不写盘。闭包里**别**再调 `save_template`（锁不可重入）。
pub fn update<T>(
    name: &str,
    f: impl FnOnce(&mut Template) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = crate::store::write_guard();
    let old_path = template_path(name)?;
    let mut template = load_template(name)?;
    let before = serde_json::to_vec_pretty(&template).ok();
    let out = f(&mut template)?;
    // 改名叫另一个名字时要写到新路径，顺手把旧文件删掉（留着列表里会多一条）
    let saved = template_path(&template.name)?;
    let after =
        serde_json::to_vec_pretty(&template).map_err(|e| format!("模板序列化失败：{e}"))?;
    // 闭包没改内容就不写盘（同 `page::update`：别把修改时间顶新）
    if saved == old_path && before.as_deref() == Some(after.as_slice()) {
        return Ok(out);
    }
    let saved = save_template_locked(&template)?;
    if saved != old_path && old_path.exists() {
        let _ = std::fs::remove_file(&old_path);
    }
    Ok(out)
}

/// 锁定模板被改动时的统一说法。
pub const LOCKED_MESSAGE: &str = "这个模板随工具页锁定，不能改；要另一种字段就新建一个工具页";

pub fn save_template_to(template: &Template, path: &Path) -> Result<(), String> {
    let _guard = crate::store::write_guard();
    save_template_to_locked(template, path)
}

fn save_template_to_locked(template: &Template, path: &Path) -> Result<(), String> {
    crate::schema::refuse_downgrade(path, FORMAT_VERSION)?;
    let text =
        serde_json::to_string_pretty(template).map_err(|e| format!("模板序列化失败：{e}"))?;
    crate::catalog::write_atomic(path, format!("{text}\n").as_bytes())
}

/// 列出所有模板。坏文件也列出来（带 `error`），不能因为一个文件坏了就整页空白。
pub fn list_templates() -> Vec<TemplateMeta> {
    let dir = paths::templates_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.is_empty() || stem.ends_with(".tmp") {
            continue;
        }
        match load_template_from(&path) {
            Ok(t) => out.push(TemplateMeta {
                name: stem.to_string(),
                title: t.title(),
                blocks: t.blocks.len(),
                has_table: t.table.is_some(),
                note: t.note.clone(),
                locked: t.locked,
                error: None,
            }),
            Err(err) => out.push(TemplateMeta {
                name: stem.to_string(),
                title: stem.to_string(),
                blocks: 0,
                has_table: false,
                note: String::new(),
                locked: false,
                error: Some(err),
            }),
        }
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// 改名（同时改文件名）。有新模板同名时报错，不覆盖。
pub fn rename_template(old_name: &str, new_name: &str) -> Result<PathBuf, String> {
    let new_name = new_name.trim().to_string();
    // 改名同样是「读一整份 → 改 → 写到另一份」，也得在写锁里做：
    // 不然两个改名同时进行时会各自认为目标名没被占用，最后一个把前一个覆盖掉。
    update(old_name, |template| {
        if template.locked {
            // 页面靠名字引用模板：名字一改，那一页就指向空了
            return Err("这个模板随工具页锁定，名字也不能改".to_string());
        }
        let here = template_path(&template.name)?;
        let target = template_path(&new_name)?;
        if target != here && target.exists() {
            return Err(format!("已经有一个叫「{new_name}」的模板了"));
        }
        template.name = new_name.clone();
        Ok(())
    })?;
    template_path(&new_name)
}

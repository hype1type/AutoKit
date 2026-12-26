//! 图片入库：把用户选的图落到 `images/` 下、挂进某个槽位。

use super::*;

// ---------------------------------------------------------------------------
// 图片入库
// ---------------------------------------------------------------------------

/// 把文件名里不能用的字符换掉（Windows 上 `\/:*?"<>|` 都不行）。
fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "image".to_string()
    } else {
        trimmed
    }
}

/// 默认图片名：`<编号>.<后缀>`（标准件）或 `<编号>-<槽位>.<后缀>`。
///
/// 名字里带编号与槽位，是为了让人在 `images/` 里一眼看出哪张图属于谁、是哪一张。
pub fn default_image_name(code: &str, slot: &str, source: &Path) -> String {
    // 按文件头认格式：图库里有些 `*_thumbnail.png` 实际是 WebP，
    // 照扩展名落库的话，挂进 `images/<编号>/` 以后别人打开就是「坏图」。
    let suffix = crate::imaging::actual_extension(source)
        .map(str::to_string)
        .or_else(|| {
            source
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .filter(|e| !e.is_empty())
        })
        .unwrap_or_else(|| "png".to_string());
    let mut parts = vec![sanitize_filename(&normalize_code(code))];
    if !slot.trim().is_empty() && slot != SLOT_PART {
        parts.push(sanitize_filename(slot));
    }
    format!("{}.{}", parts.join("-"), suffix)
}

/// 某个编号的分片文件路径（`parts/<编号>.json`）。
pub fn shard_path(code: &str) -> PathBuf {
    paths::specs_dir()
        .join("parts")
        .join(format!("{}.json", normalize_code(code)))
}

/// 挂图结果：写进分片的文件名 + 最终落盘路径。
#[derive(Debug, Clone)]
pub struct AttachedImage {
    pub name: String,
    pub path: PathBuf,
    pub created_part: bool,
}

/// 把一张图片挂到某个标准件的某个槽位上：拷进 `images/<编号>/` + 写「图」+ 存盘。
///
/// 刻意保留那几条「防手滑」规则：
///
/// - **只有图、没有规格数据也能挂**：没有分片就现建一个（`part_name` 作产品名）；
/// - 分片存在但**读不出来/结构不对**时拒绝写入 —— 绝不能用「只有图的新分片」
///   把原有数据整份盖掉（那是最难发现的一种损失）；
/// - 先拷到临时名 → 写数据 → 顶替，中途失败不会留下半截图片或被引用的孤儿文件。
///
/// 流程按上面三条规则切成六步，每一步失败都直接返回、不留半成品：
/// [`check_attachment`] → [`resolve_file_name`] → [`load_shard`] →
/// [`write_image_decl`] → [`stage_image`] → [`save_shard`]。
pub fn attach_image(
    code: &str,
    slot: &str,
    source: &Path,
    name: Option<&str>,
    page: Option<i64>,
    note: Option<&str>,
    part_name: Option<&str>,
) -> Result<AttachedImage, String> {
    let code = normalize_code(code);
    check_attachment(&code, slot, source)?;

    let directory = paths::images_dir().join(&code);
    let file_name = resolve_file_name(&code, slot, source, &directory, name)?;

    let shard = shard_path(&code);
    let mut root = load_shard(&code, &shard)?;

    // 部件：有就沿用（哪怕是残缺的），没有才建骨架
    let created_part = root.get("部件").and_then(|p| p.get(&code)).is_none();
    let mut part = root
        .get("部件")
        .and_then(|p| p.get(&code))
        .cloned()
        .filter(Value::is_object)
        .unwrap_or_else(|| part_skeleton(&code, part_name));

    write_image_decl(&mut part, slot, &file_name, page, note);
    fill_part_skeleton(&mut part, &code);

    let final_path = directory.join(&file_name);
    let staged = stage_image(source, &directory, &file_name)?;

    if let Some(obj) = root.get_mut("部件").and_then(Value::as_object_mut) {
        obj.insert(code.clone(), part);
    }
    let text =
        serde_json::to_string_pretty(&root).map_err(|e| format!("规格数据序列化失败：{e}"))?;
    if let Err(err) = save_shard(&shard, &text) {
        // 分片没写成，临时图也别留下
        if let Some(tmp) = &staged {
            let _ = std::fs::remove_file(tmp);
        }
        return Err(format!("规格数据存盘失败：{err}"));
    }
    if let Some(tmp) = staged {
        std::fs::rename(&tmp, &final_path).map_err(|e| format!("图片就位失败：{e}"))?;
    }

    Ok(AttachedImage {
        name: file_name,
        path: final_path,
        created_part,
    })
}

/// 挂图前的三道闸：编号非空、槽位认识、源文件确实存在。
fn check_attachment(code: &str, slot: &str, source: &Path) -> Result<(), String> {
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
    if !source.is_file() {
        return Err(format!("找不到图片文件：{}", source.display()));
    }
    Ok(())
}

/// 定下落到 `images/<编号>/` 里的文件名。
///
/// 已经在该编号自己的图片目录里的图**按原名用**，否则每次重挂都会多一份拷贝。
fn resolve_file_name(
    code: &str,
    slot: &str,
    source: &Path,
    directory: &Path,
    name: Option<&str>,
) -> Result<String, String> {
    let inside = source.parent().map(|dir| dir == directory).unwrap_or(false);

    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(given) => {
            if given.contains('/') || given.contains('\\') {
                return Err(format!("图片名不能带目录：{given}"));
            }
            Ok(sanitize_filename(given))
        }
        None if inside => Ok(source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| default_image_name(code, slot, source))),
        None => Ok(default_image_name(code, slot, source)),
    }
}

/// 读分片：不存在就新建一份空骨架；存在但读不出来 / 结构不对就**拒绝**。
///
/// 这条拒绝是刻意的：宁可挂不上图，也不能用「只有图的新分片」把原有数据盖掉。
fn load_shard(code: &str, shard: &Path) -> Result<Value, String> {
    if !shard.is_file() {
        return Ok(serde_json::json!({
            "_meta": {"名称": "汽车工具箱（AutoKit）标准件规格", "说明": "由界面「导入图片」或命令行工具生成"},
            "部件": {}
        }));
    }

    let text =
        std::fs::read_to_string(shard).map_err(|e| format!("{} 的数据读不出来：{e}", code))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        format!("{code} 的数据不是合法 JSON（{e}）：先把它修好再挂图，否则会把原有数据覆盖掉")
    })?;
    if !value.is_object() || !value.get("部件").map(Value::is_object).unwrap_or(false) {
        return Err(format!(
            "{code} 的数据缺少「部件」段：先把它修好再挂图，否则会把原有数据覆盖掉"
        ));
    }
    Ok(value)
}

/// 新部件的骨架（只在分片里还没有这个编号时用）。
fn part_skeleton(code: &str, part_name: Option<&str>) -> Value {
    serde_json::json!({
        "编号": code,
        "产品名称": part_name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(code),
        "单位": "mm",
        "表": []
    })
}

/// 写「图」段里的这个槽位，**保留同槽位已有的其它键**（比如原来的「说明」没给就留着）。
fn write_image_decl(
    part: &mut Value,
    slot: &str,
    file_name: &str,
    page: Option<i64>,
    note: Option<&str>,
) {
    let mut decl = part
        .get("图")
        .and_then(|i| i.get(slot))
        .cloned()
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Default::default()));

    if let Some(obj) = decl.as_object_mut() {
        obj.insert("文件".to_string(), Value::String(file_name.to_string()));
        if let Some(p) = page.filter(|p| *p > 0) {
            obj.insert("页次".to_string(), Value::from(p));
        }
        if let Some(text) = note.map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("说明".to_string(), Value::String(text.to_string()));
        }
    }

    if !part.get("图").map(Value::is_object).unwrap_or(false) {
        part["图"] = Value::Object(Default::default());
    }
    if let Some(images) = part.get_mut("图").and_then(Value::as_object_mut) {
        images.insert(slot.to_string(), decl);
    }
}

/// 骨架字段补齐（新建分片时才有意义，已有数据不动）。
fn fill_part_skeleton(part: &mut Value, code: &str) {
    if part.get("编号").is_none() {
        part["编号"] = Value::String(code.to_string());
    }
    if part
        .get("产品名称")
        .and_then(Value::as_str)
        .unwrap_or("")
        .is_empty()
    {
        part["产品名称"] = Value::String(code.to_string());
    }
}

/// 把图拷到 `<名字>.importing`，返回临时路径；源文件就是目标文件时不拷。
///
/// 先拷后顶替，是为了让「图片拷一半就失败」不会留下一个被声明引用的坏文件。
fn stage_image(
    source: &Path,
    directory: &Path,
    file_name: &str,
) -> Result<Option<PathBuf>, String> {
    let final_path = directory.join(file_name);
    if source == final_path.as_path() {
        return Ok(None);
    }
    std::fs::create_dir_all(directory).map_err(|e| format!("图片目录建不出来：{e}"))?;
    let tmp = directory.join(format!("{file_name}.importing"));
    std::fs::copy(source, &tmp).map_err(|e| format!("图片拷不过来：{e}"))?;
    Ok(Some(tmp))
}

/// 写分片：先写 `.json.tmp` 再改名，避免写到一半被读到半截 JSON。
fn save_shard(shard: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = shard.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = shard.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{text}\n"))?;
    std::fs::rename(&tmp, shard)
}

/// 某个编号的图片目录（`images/<编号>/`，目录可能还不存在）。
pub fn image_dir_of(code: &str) -> PathBuf {
    paths::images_dir().join(normalize_code(code))
}

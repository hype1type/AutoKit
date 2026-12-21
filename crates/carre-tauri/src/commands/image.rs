//! 图片：读字节给 canvas、三个槽位的元信息、旋转持久化、挂图/摘图、回收站。
//!
//! 一条硬规则：**字节走二进制 IPC**（`tauri::ipc::Response`），不走 base64。
//! 扫描件动辄 2~3 MB，base64 要多花 33% 体积和一次编解码，滚图时会肉眼看出来。
//!
//! 另一条：**任何写盘动作之后都 `state.reload_specs()`**。core 的全局
//! `get_specs()` 是 `OnceLock`，不重读就会出现「文件已经挂上了、界面还是缺图」。

use std::io::Cursor;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_opener::OpenerExt;

use carre_core::specs::{self};
use carre_core::{imaging, standards};

use crate::error::{context, invalid, CmdResult};
use crate::state::AppState;

/// 一张图给前端的元信息（不含字节）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotInfo {
    /// 槽位名：标准件 / 技术条件 / 规格。
    pub slot: String,
    /// 真实文件路径（`None` = 这个槽位还没有图）。
    pub path: Option<String>,
    /// 图实际属于哪个编号（同组/同标准借用时不是自己）。
    pub owner: Option<String>,
    /// 文件大小（字节）。
    pub bytes: u64,
    /// 旋转角度（0/90/180/270），存在 core 的 `image_rotation.json` 里。
    pub rotation: u32,
    /// 图片声明的备注（「PDF 裁剪（1 块 · P504）」这类）。
    pub note: String,
    /// 声明里的页次。
    pub page: i64,
}

/// 一个编号的三个槽位。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotBundle {
    pub code: String,
    pub slots: Vec<SlotInfo>,
}

/// 把磁盘上的图读成前端能直接喂给 canvas 的字节。
///
/// WebView2 只认 PNG/JPEG/BMP/GIF/WebP。TIFF 这类（扫描仪常见）先在 Rust 侧
/// 解一次再编码成 PNG —— 前端拿到的永远是「浏览器认识的格式」。
#[tauri::command]
pub fn read_image(path: String) -> CmdResult<Response> {
    let file = std::path::PathBuf::from(&path);
    let bytes = std::fs::read(&file).map_err(|e| context(&format!("读取图片 {path} 失败"), e))?;
    let format = imaging::sniff(&bytes);
    let friendly = matches!(
        format,
        Some(image::ImageFormat::Png)
            | Some(image::ImageFormat::Jpeg)
            | Some(image::ImageFormat::Bmp)
            | Some(image::ImageFormat::Gif)
            | Some(image::ImageFormat::WebP)
    );
    if friendly {
        return Ok(Response::new(bytes));
    }
    let format_name = format.map(imaging::format_label).unwrap_or("未知格式");
    let decoded = imaging::decode(&bytes, Some(&file))
        .map_err(|e| context(&format!("解码 {format_name} 图片失败"), e))?;
    let mut out = Cursor::new(Vec::new());
    decoded
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| context("转 PNG 失败", e))?;
    crate::log_info!("{path} 是 {format_name}，已转 PNG 交给前端");
    Ok(Response::new(out.into_inner()))
}

/// 三个槽位的元信息（含「借用」来源与旋转角）。
#[tauri::command]
pub fn slot_images(state: State<'_, AppState>, code: String) -> SlotBundle {
    slots(&state, &code)
}

/// 知识工程块里「产品」按钮：按**零件编号**取它在标准件目录里挂的图。
///
/// 查的是**品种代号**（`Q32005` → `Q320`），不是编号（`P243` 那种组键）。
///
/// 图和规格分片都按品种放（`data/specs/images/Q320/`、`data/specs/parts/Q320.json`），
/// 拿组键或完整规格号去查会一张都找不到，用户看到的就是「按钮点了没反应」。
///
/// 品种用 `partcode::catalog_code_of` 算：它取「目录里查得到的最长前缀」，
/// 所以带变更代号的 `Q121B05` 能得到 `Q121B`（不是截前 4 位的 `Q121`）——
/// 图片目录里正是 `Q121B` 这种名字，截短了就落到别人的图上。
///
/// 三级兜底，逐级只在「上一级一张图都没有」时才走：
/// 1. 目录命中的品种（正常路径）；
/// 2. 目录里没有这个编号时的机械截取（`variety_of`）；
/// 3. 完整编号（少数编号是自己单独挂图）。
#[tauri::command]
pub fn part_images(state: State<'_, AppState>, code: String) -> SlotBundle {
    part_images_of(&state, &code)
}

/// `part_images` 的本体（命令壳子只负责取 `State`，逻辑留着好测）。
pub fn part_images_of(state: &AppState, code: &str) -> SlotBundle {
    let catalog = state.catalog();
    let mut candidates = vec![
        carre_core::partcode::catalog_code_of(&catalog, code),
        crate::commands::checks::variety_of(code),
        carre_core::normalize_code(code),
    ];
    // 三个候选常有两两相同（目录没命中时 1 和 3 都是完整编号），查过的就别查第二遍
    let mut seen = std::collections::BTreeSet::new();
    candidates.retain(|candidate| seen.insert(candidate.clone()));
    let mut first: Option<SlotBundle> = None;
    for candidate in &candidates {
        if candidate.trim().is_empty() {
            continue;
        }
        let bundle = slots(state, candidate);
        let hit = bundle.slots.iter().any(|slot| slot.path.is_some());
        if hit {
            return bundle;
        }
        if first.is_none() {
            first = Some(bundle);
        }
    }
    // 一张都没有：把第一次（品种）的结论交回去 —— 提示里写的就是品种代号，
    // 用户拿它去目录里搜才对得上。
    first.unwrap_or_else(|| slots(state, code))
}

pub fn slots(state: &AppState, code: &str) -> SlotBundle {
    let code = carre_core::normalize_code(code);
    let catalog = state.catalog();
    let book = state.specs();
    let sources = standards::sources_for(&catalog, &book, &code);

    let slots = specs::IMAGE_SLOTS
        .iter()
        .map(|slot| {
            // 每一栏要读的是**提供这一栏数据的那份分片**（组共用 / 借用时不是自己）。
            // 以前统一用 `effective_part`（那是「按表算的」），于是 Q121 借 Q120 的图时
            // 拿到的是 Q121 自己的分片 + Q120 的目录，拼出来的路径根本不存在 ——
            // 明明有图却显示空白。
            let owner = sources
                .slot_source(slot)
                .cloned()
                .unwrap_or_else(|| code.clone());
            let part = book.get(&owner);
            slot_info(&code, slot, part, &sources)
        })
        .collect();

    SlotBundle { code, slots }
}

/// 这一栏**实际该写进谁**的目录：组共用 / 借用时是来源编号，否则是自己。
///
/// 为什么必须重定向：显示读的是 `sources_for`（来源编号的文件），写入若还写自己，
/// 新图就会躺在一个没人读的目录里 —— 界面上看起来「挂图没反应」。
fn write_target(state: &AppState, code: &str, slot: &str) -> String {
    let catalog = state.catalog();
    let book = state.specs();
    let sources = standards::sources_for(&catalog, &book, code);
    sources
        .slot_source(slot)
        .cloned()
        .unwrap_or_else(|| code.to_string())
}

fn slot_info(
    code: &str,
    slot: &str,
    part: Option<&serde_json::Value>,
    sources: &standards::Sources,
) -> SlotInfo {
    // 解析图片路径要用**这一栏实际的来源编号**（组共用 / 同标准借用时不是自己）：
    // 以前传的是请求的编号，于是 Q121 借 Q120 的数据时，程序去 `images/Q121/` 里找
    // Q120 声明的那张图 —— 明明有图却显示空白（「同组共用一套图」就是这么坏的）。
    let owner = sources
        .slot_source(slot)
        .map(String::as_str)
        .unwrap_or(code);
    let path = part.and_then(|p| specs::part_image_path(p, slot, Some(owner)));
    let decl = part.and_then(|p| specs::part_image_decl(p, slot));
    SlotInfo {
        slot: slot.to_string(),
        bytes: path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0),
        rotation: path.as_deref().and_then(specs::rotation_of).unwrap_or(0),
        owner: Some(owner.to_string()),
        path: path.map(|p| p.display().to_string()),
        note: decl
            .map(|d| specs::text_of(d.get("说明")))
            .unwrap_or_default(),
        page: decl
            .and_then(|d| d.get("页次"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
    }
}

/// 挂图时的默认文件名（旧版「导入图片」对话框预填的就是它）。
#[tauri::command]
pub fn default_image_name(code: String, slot: String, source: String) -> String {
    check_slot(&slot).ok();
    specs::default_image_name(&code, &slot, std::path::Path::new(&source))
}

/// 读某个槽位当前的旋转角（重启后保持）。
#[tauri::command]
pub fn get_rotation(path: String) -> u32 {
    specs::rotation_of(std::path::Path::new(&path)).unwrap_or(0)
}

/// 写旋转角（90° 步进：0/90/180/270）。
#[tauri::command]
pub fn set_rotation(path: String, degrees: u32) -> CmdResult<u32> {
    let degrees = degrees % 360;
    if degrees % 90 != 0 {
        return Err(invalid("旋转角必须是 90 的整数倍"));
    }
    specs::set_rotation(std::path::Path::new(&path), degrees)?;
    Ok(degrees)
}

/// 把一张已经存在的文件挂到某个槽位（文件由前端 dialog 插件选出来）。
///
/// `file_name` / `page` / `note` 对应旧版「导入图片」对话框的三个字段：
/// 文件名留空就用 core 的默认名（`Q676-规格.png` 这种）。
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn attach_image_file(
    state: State<'_, AppState>,
    code: String,
    slot: String,
    path: String,
    file_name: Option<String>,
    page: Option<i64>,
    note: Option<String>,
) -> CmdResult<String> {
    attach_file(
        &state,
        &code,
        &slot,
        &path,
        file_name.as_deref(),
        page,
        note.as_deref(),
    )
}

pub fn attach_file(
    state: &AppState,
    code: &str,
    slot: &str,
    path: &str,
    file_name: Option<&str>,
    page: Option<i64>,
    note: Option<&str>,
) -> CmdResult<String> {
    let source = std::path::PathBuf::from(path);
    if !source.is_file() {
        return Err(invalid(&format!("文件不存在：{path}")));
    }
    check_slot(slot)?;
    // 组共用 / 借用：图要挂到「这一栏实际读的那个编号」上，否则挂完看不到
    let target = write_target(state, code, slot);
    // 改之前先备份、改之后落一条历史：Ctrl+Z 撤销图片操作的依据
    let pending = crate::commands::image_history::begin(&target, slot);
    let result = specs::attach_image(&target, slot, &source, file_name, page, note, None);
    let label = note.unwrap_or("").to_string();
    crate::commands::image_history::end(&target, slot, "挂图", &label, pending);
    state.reload_specs();
    let attached = result?;
    crate::log_info!("挂图：{target} · {slot} ← {}", source.display());
    Ok(attached.name)
}

/// 把一段内存里的图（剪贴板粘贴）存成临时文件再挂上去。
///
/// `data_base64` 是前端 `navigator.clipboard.read()` 拿到的 PNG 字节。
#[tauri::command]
pub fn attach_image_data(
    state: State<'_, AppState>,
    code: String,
    slot: String,
    data_base64: String,
    file_name: Option<String>,
) -> CmdResult<String> {
    attach_data(&state, &code, &slot, &data_base64, file_name.as_deref())
}

pub fn attach_data(
    state: &AppState,
    code: &str,
    slot: &str,
    data_base64: &str,
    file_name: Option<&str>,
) -> CmdResult<String> {
    use base64::Engine;
    check_slot(slot)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|e| invalid(&format!("图片数据解不开：{e}")))?;
    if bytes.is_empty() {
        return Err(invalid("图片数据是空的"));
    }
    // 临时文件必须带**真实**扩展名：core 挂图时按内容认格式，扩展名只影响文件名
    let ext = imaging::extension_of(&bytes).unwrap_or("png");
    let temp = std::env::temp_dir().join(format!(
        "carre-paste-{}-{}.{ext}",
        std::process::id(),
        chrono::Local::now().format("%H%M%S%3f")
    ));
    std::fs::write(&temp, &bytes).map_err(|e| context("写临时图片失败", e))?;
    let pending = crate::commands::image_history::begin(code, slot);
    let result = specs::attach_image(code, slot, &temp, file_name, None, None, None);
    crate::commands::image_history::end(code, slot, "粘贴挂图", "剪贴板", pending);
    let _ = std::fs::remove_file(&temp);
    let attached = result?;
    state.reload_specs();
    crate::log_info!("粘贴挂图：{code} · {slot} → {}", attached.name);
    Ok(attached.name)
}

fn check_slot(slot: &str) -> CmdResult<()> {
    if specs::IMAGE_SLOTS.contains(&slot) {
        Ok(())
    } else {
        Err(invalid(&format!("未知的图片槽位：{slot}")))
    }
}

/// 摘掉某个槽位的图（文件进回收站，不真删）。
#[tauri::command]
pub fn detach_image(
    state: State<'_, AppState>,
    code: String,
    slot: String,
) -> CmdResult<Option<String>> {
    detach(&state, &code, &slot)
}

pub fn detach(state: &AppState, code: &str, slot: &str) -> CmdResult<Option<String>> {
    check_slot(slot)?;
    // 组共用 / 借用：摘的是「这一栏实际读的那张图」，不是自己目录里那份
    let target = write_target(state, code, slot);
    let pending = crate::commands::image_history::begin(&target, slot);
    let moved = specs::detach_image(&target, slot);
    crate::commands::image_history::end(&target, slot, "移除", "摘图", pending);
    let moved = moved?;
    state.reload_specs();
    if let Some(path) = &moved {
        crate::log_info!("摘图：{target} · {slot} → {}", path.display());
    }
    Ok(moved.map(|p| p.display().to_string()))
}

/// 交换两个槽位的图（技术条件 ↔ 规格 挂反了的时候用）。
#[tauri::command]
pub fn swap_image_slots(
    state: State<'_, AppState>,
    code: String,
    a: String,
    b: String,
) -> CmdResult<bool> {
    swap_slots(&state, &code, &a, &b)
}

pub fn swap_slots(state: &AppState, code: &str, a: &str, b: &str) -> CmdResult<bool> {
    check_slot(a)?;
    check_slot(b)?;
    let swapped = specs::swap_slots(code, a, b)?;
    state.reload_specs();
    if swapped {
        crate::log_info!("交换槽位：{code} · {a} ↔ {b}");
    }
    Ok(swapped)
}

/// 裁剪框（显示坐标系里的像素矩形，左上角原点）。
#[derive(serde::Deserialize)]
pub struct CropRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// 从一张图里框选一块，存成该编号某个槽位的新图（挂上去）。
///
/// **在 Rust 侧裁**，因为要按用户看到的画面来：先把图按 `rotation` 转正，
/// 再按矩形裁 —— 这样「转 90° 之后框的那一块」和结果严格一致。前端只回传
/// 框选矩形与旋转角，不自己生成图片（省一次 PNG 编解码，也免得缩放画质下降）。
#[tauri::command]
pub fn crop_to_slot(
    state: State<'_, AppState>,
    code: String,
    slot: String,
    source: String,
    rect: CropRect,
    rotation: u32,
    note: Option<String>,
) -> CmdResult<String> {
    crop(
        &state,
        &code,
        &slot,
        &source,
        &rect,
        rotation,
        note.as_deref(),
    )
}

pub fn crop(
    state: &AppState,
    code: &str,
    slot: &str,
    source: &str,
    rect: &CropRect,
    rotation: u32,
    note: Option<&str>,
) -> CmdResult<String> {
    check_slot(slot)?;
    let from = std::path::PathBuf::from(source);
    if !from.is_file() {
        return Err(invalid(&format!("源图不存在：{source}")));
    }
    let mut img = imaging::load(&from)?;
    img = match rotation % 360 {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    let (iw, ih) = (img.width(), img.height());
    // 夹在画面内：鼠标划到窗外时矩形会越界，这里不能直接信前端
    let x = rect.x.round().clamp(0.0, iw as f64) as u32;
    let y = rect.y.round().clamp(0.0, ih as f64) as u32;
    let w = (rect.w.round().max(0.0) as u32).min(iw.saturating_sub(x));
    let h = (rect.h.round().max(0.0) as u32).min(ih.saturating_sub(y));
    if w < 4 || h < 4 {
        return Err(invalid("裁剪区域太小（至少 4×4 像素）"));
    }
    let cropped = img.crop_imm(x, y, w, h);

    let ext = imaging::actual_extension(&from).unwrap_or("png");
    let temp = std::env::temp_dir().join(format!(
        "carre-crop-{}-{}.{ext}",
        std::process::id(),
        chrono::Local::now().format("%H%M%S%3f")
    ));
    cropped
        .save_with_format(&temp, image::ImageFormat::Png)
        .map_err(|e| context("写裁剪结果失败", e))?;

    // 默认文件名 + 「-裁剪」，跟旧版一致（Q677-规格-裁剪.png）
    let base = specs::default_image_name(code, slot, &from);
    let name = crop_file_name(&base);
    let detail_note = note
        .map(|n| n.to_string())
        .unwrap_or_else(|| format!("裁剪（{w}×{h} · 来自 {}）", from.display()));
    let pending = crate::commands::image_history::begin(code, slot);
    let result = specs::attach_image(
        code,
        slot,
        &temp,
        Some(&name),
        None,
        Some(&detail_note),
        None,
    );
    crate::commands::image_history::end(code, slot, "裁剪", &detail_note, pending);
    let _ = std::fs::remove_file(&temp);
    let attached = result?;
    state.reload_specs();
    crate::log_info!("裁剪挂图：{code} · {slot} → {}", attached.name);
    Ok(attached.name)
}

/// 裁剪结果的文件名：`Q677-规格.jpg` → `Q677-规格-裁剪.png`。
///
/// 扩展名**必须**改成 png：裁剪结果是 PNG 编码的字节，名字要是还留着 `.jpg`，
/// 浏览器和别的看图软件就会当作损坏的 jpeg（core 的 imaging 文档里专门写过
/// 这个坑：「把文件存成它真正的格式」）。
pub fn crop_file_name(file_name: &str) -> String {
    let stem = match file_name.rsplit_once('.') {
        Some((stem, _ext)) => stem,
        None => file_name,
    };
    format!("{stem}-裁剪.png")
}

/// 多框裁剪里的一块：**自带源图**（技术条件和规格可能一起裁，各自从自己那张图上抠）。
#[derive(serde::Deserialize)]
pub struct SourcedCropRect {
    /// 源图绝对路径。
    pub source: String,
    /// 这张图在 core 里记的旋转角（0/90/180/270）。
    pub rotation: u32,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// 多框裁剪：几块**上下拼成一张**，挂到 `slot`。
///
/// 这是旧版 `tools/catalog/crop.rs` 的「生成并挂图」：一个槽位的多块拼成一张，
/// 文件名固定 `{code}-{slot}-裁剪.png` —— 重裁就是**换掉这一张**，不会越裁越多。
/// 一块可能来自技术条件那张图、另一块来自规格那张图（旧版允许两张图一起裁），
/// 所以每块自己带源图和旋转角，同源图只读一次。
/// 挂完把整组的这一槽位指过来（同组兄弟立刻读到同一张图）。
#[tauri::command]
pub fn crop_rects_to_slot(
    state: State<'_, AppState>,
    code: String,
    slot: String,
    rects: Vec<SourcedCropRect>,
) -> CmdResult<String> {
    crop_rects(&state, &code, &slot, &rects)
}

pub fn crop_rects(
    state: &AppState,
    code: &str,
    slot: &str,
    rects: &[SourcedCropRect],
) -> CmdResult<String> {
    check_slot(slot)?;
    if rects.is_empty() {
        return Err(invalid("还没有框任何区域"));
    }
    // 同一张源图只读一次（一页扫描件可能 5000×8800）
    let mut rasters: std::collections::BTreeMap<String, ::image::RgbaImage> =
        std::collections::BTreeMap::new();
    let mut pieces = Vec::with_capacity(rects.len());
    for rect in rects {
        if !rasters.contains_key(&rect.source) {
            let from = std::path::PathBuf::from(&rect.source);
            if !from.is_file() {
                return Err(invalid(&format!("源图不存在：{}", rect.source)));
            }
            // 按用户看到的画面裁：先转正，再按矩形抠
            let mut img = imaging::load(&from)?;
            img = match rect.rotation % 360 {
                90 => img.rotate90(),
                180 => img.rotate180(),
                270 => img.rotate270(),
                _ => img,
            };
            rasters.insert(rect.source.clone(), img.to_rgba8());
        }
        let raster = &rasters[&rect.source];
        let (iw, ih) = raster.dimensions();
        // 夹在画面内：鼠标划到窗外时矩形会越界，这里不能直接信前端
        let x = rect.x.round().clamp(0.0, iw as f64) as f32;
        let y = rect.y.round().clamp(0.0, ih as f64) as f32;
        let w = rect.w.round().max(0.0).min(iw as f64 - x as f64) as f32;
        let h = rect.h.round().max(0.0).min(ih as f64 - y as f64) as f32;
        if w < 4.0 || h < 4.0 {
            return Err(invalid("裁剪区域太小（至少 4×4 像素）"));
        }
        pieces.push(crate::stitch::piece(raster, x, y, w, h));
    }
    let merged = crate::stitch::stitch(pieces);
    let (mw, mh) = merged.dimensions();

    let temp = std::env::temp_dir().join(format!(
        "carre-crop-{}-{}.png",
        std::process::id(),
        chrono::Local::now().format("%H%M%S%3f")
    ));
    merged
        .save_with_format(&temp, image::ImageFormat::Png)
        .map_err(|e| context("写裁剪结果失败", e))?;

    // 固定文件名：重裁同一槽位就是覆盖上一张。
    // 组共用时同样写到「这一栏实际读的编号」上（否则新图躺在一个没人读的目录里）。
    let target = write_target(state, code, slot);
    let name = format!("{target}-{slot}-裁剪.png");
    let note = format!("裁剪合并（{} 块）", rects.len());
    let pending = crate::commands::image_history::begin(&target, slot);
    let result = specs::attach_image(&target, slot, &temp, Some(&name), None, Some(&note), None);
    let _ = std::fs::remove_file(&temp);
    crate::commands::image_history::end(&target, slot, "裁剪", &note, pending);
    let attached = result?;
    state.reload_specs();

    // 本来就是自己在提供这一栏：顺手把组共用指向自己，同组其它编号马上读同一张图
    if target == code {
        let mut catalog = (*state.catalog()).clone();
        catalog.set_group_share(code, slot);
        if let Err(err) = catalog.save_groups() {
            crate::log_warn!("组共用来源没写进 page_groups.json：{err}");
        }
        state.reload_catalog();
    }

    crate::log_info!(
        "多框裁剪挂图：{target} · {slot}（{} 块 → {mw}×{mh}）",
        rects.len()
    );
    Ok(attached.name)
}

/// 在资源管理器里打开这个编号的图片文件夹（旧版图片工具条的 `cat-folder`）。
///
/// 没有这个编号的目录时退到 `images/`（和旧版一样），返回打开的路径，界面上好说一句。
#[tauri::command]
pub fn open_image_folder<R: Runtime>(
    app: AppHandle<R>,
    code: String,
    slot: Option<String>,
) -> CmdResult<String> {
    let code = carre_core::normalize_code(&code);
    if code.is_empty() {
        return Err(invalid("先选一个编号"));
    }
    // 旧版是「打开这一栏的图片所在目录」；图片按编号分目录，所以槽位只用来兜底判断。
    let _ = slot;
    let dir = specs::image_dir_of(&code);
    let dir = if dir.is_dir() {
        dir
    } else {
        carre_core::paths::images_dir()
    };
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| context("打开图片文件夹失败", e))?;
    crate::log_info!("打开图片文件夹：{}", dir.display());
    Ok(dir.display().to_string())
}

/// 缩略图字节（列表里一眼看出是哪张图）。core 的 `thumb` 会缓存到磁盘。
#[tauri::command]
pub fn thumb_image(path: String) -> CmdResult<Response> {
    let source = std::path::PathBuf::from(&path);
    if let Some(thumb) = carre_core::thumb::ensure_thumb(&source) {
        if let Ok(bytes) = std::fs::read(&thumb) {
            return Ok(Response::new(bytes));
        }
    }
    // 缩略图生成失败（格式怪）就退回原图：前端只显示小图，能看就行
    read_image(path)
}

/// 图片回收站里的一条（文件还在 `.trash/`，只是已经从槽位摘下来了）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashRow {
    /// `.trash/` 里的文件名 —— 唯一标识，挂回/彻底删除都按它找。
    pub file: String,
    pub code: String,
    pub slot: String,
    pub time: String,
    /// 摘下来之前的原文件名。
    pub original: String,
    pub size_text: String,
    pub can_restore: bool,
    /// 文件路径（前端用 `thumb_image` 取缩略图字节）。
    pub path: String,
}

#[tauri::command]
pub fn image_trash() -> Vec<TrashRow> {
    specs::trash_items()
        .iter()
        .map(|item| TrashRow {
            file: item.file.clone(),
            code: item.code.clone(),
            slot: item.slot.clone(),
            time: item.time.clone(),
            original: item.original.clone(),
            size_text: item.size_text(),
            can_restore: item.can_restore(),
            path: item.path().display().to_string(),
        })
        .collect()
}

fn find_trash(file: &str) -> CmdResult<specs::TrashItem> {
    specs::trash_items()
        .into_iter()
        .find(|item| item.file == file)
        .ok_or_else(|| format!("回收站里没有这一条：{file}"))
}

#[tauri::command]
pub fn restore_trashed_image(state: State<'_, AppState>, file: String) -> CmdResult<String> {
    restore_trashed(&state, &file)
}

pub fn restore_trashed(state: &AppState, file: &str) -> CmdResult<String> {
    let item = find_trash(file)?;
    let restored = specs::restore_from_trash(&item)?;
    state.reload_specs();
    crate::log_info!("从回收站挂回：{file} → {restored}");
    Ok(restored)
}

#[tauri::command]
pub fn purge_trashed_image(state: State<'_, AppState>, file: String) -> CmdResult<()> {
    purge_trashed(&state, &file)
}

pub fn purge_trashed(state: &AppState, file: &str) -> CmdResult<()> {
    let item = find_trash(file)?;
    specs::purge_trash_item(&item)?;
    state.reload_specs();
    Ok(())
}

/// 把一张图写进系统剪贴板（CF_DIB），供粘贴到微信 / Word。
///
/// 优先在前端用 `navigator.clipboard.write` 写图片；这个 command 是兜底
/// （迁移文档 §2.3 的保留项），逻辑从旧版 `platform::clipboard_write_image` 移植。
#[tauri::command]
pub fn copy_image_to_clipboard(path: String) -> CmdResult<()> {
    crate::clipboard::write_image_file(std::path::Path::new(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_slot_is_rejected() {
        assert!(check_slot("图纸").is_err());
        assert!(check_slot("标准件").is_ok());
    }

    #[test]
    fn crop_name_is_always_png() {
        assert_eq!(crop_file_name("Q677-规格.png"), "Q677-规格-裁剪.png");
        // 源图是 jpg 也要存成 png 的名字：内容是 PNG 字节
        assert_eq!(crop_file_name("Q677-规格.jpg"), "Q677-规格-裁剪.png");
        assert_eq!(crop_file_name("无扩展名"), "无扩展名-裁剪.png");
    }

    #[test]
    fn rotation_must_be_a_quarter_turn_multiple() {
        let path = std::env::temp_dir().join("carre-rotation-test.png");
        assert!(set_rotation(path.display().to_string(), 45).is_err());
    }

    /// 「产品」按钮拿的是**零件编号**（`Q32005`），图挂在**品种**（`Q320`）下。
    ///
    /// 钉死两件事：
    /// * 不是 `P243` 那种组键（拿它查图一张都找不到，表现是「点了没反应」）；
    /// * 带变更代号的品种不能被截短（`Q121B05` → `Q121B`，不是 `Q121`）——
    ///   图片目录里就是 `Q121B` 这种名字，截短了会落到兄弟品种的图上。
    #[test]
    fn part_images_looks_up_the_variety() {
        let state = crate::test_support::state();
        assert_eq!(part_images_of(&state, "Q32005").code, "Q320");
        assert_eq!(part_images_of(&state, "Q121B05").code, "Q121B");

        let bundle = part_images_of(&state, "Q32005");
        assert_eq!(bundle.slots.len(), 3);
    }

    #[test]
    fn slot_images_always_reports_three_slots() {
        let state = crate::test_support::state();
        let bundle = slots(&state, "Q110");
        assert_eq!(bundle.slots.len(), 3);
        assert_eq!(bundle.slots[0].slot, "标准件");
        assert_eq!(bundle.code, "Q110");
    }
}

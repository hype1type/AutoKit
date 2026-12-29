//! 原理图版面（接插件 / 并接点 / 保险丝 / 搭铁的坐标）。
//!
//! 版面是**显示布局**，不是电气数据：坐标不参与网表、BOM、DRC，也不该和
//! 导线表 / 孔位表混在一个文件里。一条线束一份 `schematic-layout.json`，
//! 三种视图各存一份坐标（泳道里的「网络优先」是只读网络表，不保存坐标）：
//!
//! ```json
//! { "sheet": { ... }, "blocks": { ... }, "lanes": { ... } }
//! ```
//!
//! 老文件只有 `sheet` / `lanes` 时，`blocks` 自动读成空表，不报错。
//! 读不出来就当空（第一次打开用自动布局）；坐标非法（非有限数）直接丢弃，
//! 不让一份坏版面把整个回路图卡死。

#[cfg(test)]
#[path = "schematic_layout_tests.rs"]
mod tests;

use serde_json::{json, Map, Value};

use super::*;

fn layout_path(project: &str, harness_id: &str) -> PathBuf {
    project_dir(project)
        .join(harness_id)
        .join("schematic-layout.json")
}

fn clean_view(value: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(obj) = value.and_then(Value::as_object) else {
        return out;
    };
    for (key, raw) in obj {
        let Some(pos) = raw.as_object() else { continue };
        let (Some(x), Some(y)) = (
            pos.get("x").and_then(Value::as_f64),
            pos.get("y").and_then(Value::as_f64),
        ) else {
            continue;
        };
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        out.insert(
            key.clone(),
            json!({ "x": (x * 10.0).round() / 10.0, "y": (y * 10.0).round() / 10.0 }),
        );
    }
    out
}

/// 线束图版面（坐标 / 并接锚点 / 出线方向 / 出线口）与 A3 版面同库存放，
/// 读 A3 版面时原样带出，写 A3 版面时由 `db::save_layout` 保留旧值。
fn clean_harness_board(value: Option<&Value>) -> Option<Value> {
    value.filter(|item| item.is_object()).cloned()
}

pub(crate) fn normalize(value: &Value) -> Value {
    let mut doc = json!({
        "sheet": clean_view(value.get("sheet")),
        "blocks": clean_view(value.get("blocks")),
        "lanes": clean_view(value.get("lanes")),
    });
    if let Some(board) = clean_harness_board(value.get("harnessBoard")) {
        doc["harnessBoard"] = board;
    }
    doc
}

/// 读一条线束的原理图版面；没有文件 / 读坏了都给空版面。
pub fn load_schematic_layout(project: &str, harness_id: &str) -> Value {
    if let Some(doc) = db::load_layout(project, harness_id) {
        return normalize(&doc);
    }
    if db::harness_exists(project, harness_id) {
        return json!({ "sheet": {}, "blocks": {}, "lanes": {} });
    }
    let Ok(text) = std::fs::read_to_string(layout_path(project, harness_id)) else {
        return json!({ "sheet": {}, "blocks": {}, "lanes": {} });
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return json!({ "sheet": {}, "blocks": {}, "lanes": {} });
    };
    normalize(&doc)
}

/// 写一条线束的原理图版面。先确认线束归属当前项目，再原子写盘。
pub fn save_schematic_layout(
    project: &str,
    harness_id: &str,
    layout: &Value,
) -> Result<Value, String> {
    require_project(project)?;
    let _ = load_in(project, harness_id)?;
    return db::save_layout(project, harness_id, layout);
}


/// 读线束图版面（与 A3 版面同一条 `harness_layout` 记录里的 `harnessBoard` 字段）。
pub fn load_harness_board_layout(project: &str, harness_id: &str) -> Value {
    load_schematic_layout(project, harness_id)
        .get("harnessBoard")
        .cloned()
        .unwrap_or(Value::Null)
}

/// 写线束图版面；传 `null` / 非对象表示清空。A3 的三份视图坐标原样保留。
pub fn save_harness_board_layout(
    project: &str,
    harness_id: &str,
    layout: &Value,
) -> Result<Value, String> {
    require_project(project)?;
    let _ = load_in(project, harness_id)?;
    let mut doc = load_schematic_layout(project, harness_id);
    if layout.is_object() {
        doc["harnessBoard"] = layout.clone();
    } else if let Some(obj) = doc.as_object_mut() {
        obj.remove("harnessBoard");
    }
    let doc = normalize(&doc);
    // 直接覆盖整份文档：清空时就是真的把 harnessBoard 去掉，不能被 save_layout 的旧值合并又补回来。
    db::write_layout_doc(project, harness_id, &doc)?;
    Ok(doc.get("harnessBoard").cloned().unwrap_or(Value::Null))
}

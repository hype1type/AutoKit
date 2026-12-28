//! 把数据库里的项目 / 线束导出成旧目录结构快照。
//!
//! 用途只有两个：回收站里「删之前留一份」的快照，以及导入前的兼容导出。
//! 运行期读取一律走数据库，不读这些镜像文件。

use crate::harness::*;
use super::{load_harness_in, load_layout, load_pins_conn, load_wires_conn};

pub(crate) fn export_project_to_dir(project: &str, dir: &std::path::Path) -> Result<(), String> {
    let Some(row) = find_project(project) else {
        return Err(format!("项目 {project} 不在清单里"));
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let project_doc = serde_json::to_string_pretty(&row.to_json())
        .map_err(|e| format!("序列化项目失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join(".project.json"), project_doc.as_bytes())?;

    let devices = load_devices(project);
    let logical = load_logical_wires(project);
    let devices_doc = serde_json::json!({
        "器件": devices.iter().map(Device::to_json).collect::<Vec<_>>(),
        "逻辑导线": logical,
    });
    let devices_text = serde_json::to_string_pretty(&devices_doc)
        .map_err(|e| format!("序列化器件失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join("devices.json"), devices_text.as_bytes())?;

    let power = load_power(project);
    let power_doc = serde_json::json!({
        "保险丝": power.fuses.iter().map(Fuse::to_json).collect::<Vec<_>>(),
        "接地点": power.grounds.iter().map(GroundPoint::to_json).collect::<Vec<_>>(),
        "配电盒": power.boxes,
    });
    let power_text = serde_json::to_string_pretty(&power_doc)
        .map_err(|e| format!("序列化电源数据失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join("power.json"), power_text.as_bytes())?;

    let mut heads = load_index(project);
    heads.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let index_doc = serde_json::json!({
        "线束": heads.iter().map(HarnessHead::to_json).collect::<Vec<_>>(),
    });
    let index_text = serde_json::to_string_pretty(&index_doc)
        .map_err(|e| format!("序列化线束清单失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join("index.json"), index_text.as_bytes())?;

    for head in &heads {
        let harness_dir = dir.join(&head.id);
        export_harness_to_dir(project, &head.id, &harness_dir)?;
    }
    crate::schematic_editor::store::export_project_pages(project, &dir.join("schematic"))?;
    Ok(())
}

pub(crate) fn export_harness_to_dir(
    project: &str,
    harness_id: &str,
    dir: &std::path::Path,
) -> Result<(), String> {
    let harness = load_harness_in(project, harness_id)?;
    std::fs::create_dir_all(dir.join("pins")).map_err(|e| format!("线束目录建不出来：{e}"))?;
    let meta = serde_json::to_string_pretty(&harness.meta_json())
        .map_err(|e| format!("序列化线束失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join("meta.json"), meta.as_bytes())?;

    for connector in &harness.connectors {
        let pins = load_pins_conn_by_id(harness_id, &connector.id)?;
        if pins.configs.is_empty() {
            continue;
        }
        let text = serde_json::to_string_pretty(&pins.to_json())
            .map_err(|e| format!("序列化孔位失败：{e}"))?;
        let path = dir.join("pins").join(format!("{}.json", connector.id));
        crate::catalog::write_atomic(&path, text.as_bytes())?;
    }

    let wires = load_wires_conn_by_id(harness_id)?;
    write_wire_shards(&dir.join("wires"), &wires)?;

    if let Some(layout) = load_layout(project, harness_id) {
        let text = serde_json::to_string_pretty(&layout)
            .map_err(|e| format!("序列化原理图版面失败：{e}"))?;
        crate::catalog::write_atomic(&dir.join("schematic-layout.json"), text.as_bytes())?;
    }
    Ok(())
}

fn load_pins_conn_by_id(harness_id: &str, connector: &str) -> Result<PinSet, String> {
    crate::db::with_conn(|conn| load_pins_conn(conn, harness_id, connector))
}

fn load_wires_conn_by_id(harness_id: &str) -> Result<Vec<Wire>, String> {
    crate::db::with_conn(|conn| load_wires_conn(conn, harness_id))
}

fn write_wire_shards(dir: &std::path::Path, wires: &[Wire]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("导线目录建不出来：{e}"))?;
    // 覆盖导出时把旧分片挪进 .trash，不直接删；否则旧分片会被扫描读回旧导线。
    if let Ok(entries) = std::fs::read_dir(dir) {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
        let mut moved = false;
        let trash = dir.join(".trash");
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.starts_with("wires-") && name.ends_with(".json")) {
                continue;
            }
            if !moved {
                std::fs::create_dir_all(&trash)
                    .map_err(|e| format!("旧分片回收目录建不出来：{e}"))?;
                moved = true;
            }
            let target = trash.join(format!("{stamp}-{name}"));
            std::fs::rename(&path, &target)
                .map_err(|e| format!("旧分片挪进回收目录失败：{e}"))?;
        }
    }
    let chunks: Vec<&[Wire]> = if wires.is_empty() {
        Vec::new()
    } else {
        wires.chunks(WIRE_SHARD_ROWS).collect()
    };
    for (index, chunk) in chunks.iter().enumerate() {
        let doc = serde_json::json!({
            "导线": chunk.iter().map(Wire::to_json).collect::<Vec<_>>(),
        });
        let text =
            serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化导线失败：{e}"))?;
        let path = dir.join(format!("wires-{:04}.json", index + 1));
        crate::catalog::write_atomic(&path, text.as_bytes())?;
    }
    let index_doc = serde_json::json!({
        "总数": wires.len(),
        "分片行数": WIRE_SHARD_ROWS,
        "分片": (0..chunks.len())
            .map(|index| serde_json::json!({
                "文件": format!("wires-{:04}.json", index + 1),
                "行数": chunks[index].len(),
            }))
            .collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&index_doc)
        .map_err(|e| format!("序列化导线索引失败：{e}"))?;
    crate::catalog::write_atomic(&dir.join("index.json"), text.as_bytes())
}

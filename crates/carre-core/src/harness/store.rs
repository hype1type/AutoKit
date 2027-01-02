//! 项目 / 清单 / 器件 / 电源 / 线束的持久化入口。
//!
//! 运行期主数据统一走 SQLite（`carre/data/db/autokit.db`）；这里保留原有函数名，
//! 命令层与领域层不需要感知底层从文件切到了数据库。删除时的回收站快照仍然
//! 导出成旧目录结构，保证「删之前留一份」和旧版本恢复逻辑可用。

use std::path::PathBuf;

use super::*;

/// `carre/data/json/harness/`（快照 / 历史 / 回收站目录的根）。
pub fn harness_root() -> PathBuf {
    crate::paths::harness_dir()
}

/// 按 id 找线束目录（数据库模式下返回由项目 id 拼出的虚拟目录，供历史/回收站用）。
pub fn harness_dir(id: &str) -> Option<PathBuf> {
    if let Some(dir) = db::harness_dir(id) {
        return Some(dir);
    }
    for project in load_projects() {
        let dir = project_dir(&project.id).join(id);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    None
}

/// 在指定项目里打开一条线束。
pub fn load_in(project: &str, id: &str) -> Result<Harness, String> {
    match db::load_harness_in(project, id) {
        Ok(harness) => Ok(harness),
        Err(err) => {
            // 兼容尚未导入数据库、直接落文件的旧目录（只读兜底）。
            let dir = project_dir(project).join(id);
            if dir.is_dir() {
                Harness::load_at(&dir, id)
            } else {
                Err(err)
            }
        }
    }
}

/// 读清单（数据库按线束号 + id 排好序）。
pub fn load_index(project: &str) -> Vec<HarnessHead> {
    db::load_index(project)
}

/// 写清单（更新已存在线束的头信息；文件兼容行为由数据库取代）。
pub fn save_index(project: &str, heads: &mut [HarnessHead]) -> Result<(), String> {
    db::save_index(project, heads)
}

/// 建一条新线束。
pub fn create(project: &str, code: &str, name: &str) -> Result<Harness, String> {
    db::create_harness(project, code, name)
}

/// 建一条新线束，同时带上备注（MCP 受控写入一次成型，不先建后补）。
pub fn create_with_remark(
    project: &str,
    code: &str,
    name: &str,
    remark: &str,
) -> Result<Harness, String> {
    db::create_harness_with_remark(project, code, name, remark)
}

/// 存一条线束并刷新清单头（接插件数会变）。
pub fn save(project: &str, harness: &Harness) -> Result<HarnessHead, String> {
    require_project(project)?;
    if !harness.dir().starts_with(project_dir(project)) {
        return Err(format!(
            "线束 {} 不在项目 {} 里：这次保存被拒（多半是切项目时上一个保存还没回来）",
            harness.id, project
        ));
    }
    db::save_harness(project, harness)
}

/// 删一条线束：先在项目 `.trash/` 留一份完整快照，再从数据库删。
pub fn delete(project: &str, id: &str) -> Result<PathBuf, String> {
    require_project(project)?;
    if !db::harness_exists(project, id) {
        return Err(format!("项目 {project} 里没有线束 {id}"));
    }
    let dir = project_dir(project).join(id);
    let trash = project_dir(project).join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let target = trash.join(format!("{id}-{stamp}"));
    if dir.is_dir() {
        std::fs::rename(&dir, &target).map_err(|e| format!("线束挪进回收目录失败：{e}"))?;
    } else {
        std::fs::create_dir_all(&target).map_err(|e| format!("回收目录建不出来：{e}"))?;
    }
    db::export_harness_to_dir(project, id, &target)?;
    db::delete_harness_row(project, id)?;
    Ok(target)
}

/// 本项目的全部器件。
pub fn load_devices(project: &str) -> Vec<Device> {
    db::load_devices(project)
}

/// 读本项目 `devices.json` 里的「逻辑导线」。
pub fn load_logical_wires(project: &str) -> Vec<LogicalWire> {
    db::load_logical_wires(project)
}

pub fn save_devices(project: &str, devices: &mut [Device]) -> Result<(), String> {
    require_project(project)?;
    db::save_devices(project, devices)
}

/// 删一个器件，删前先把这条器件快照进记录回收站（可还原 / 彻底删）。
pub fn remove_device_to_trash(project: &str, id: &str) -> Result<bool, String> {
    let project = project.trim();
    let id = id.trim();
    // 先确认项目还在：旧实现靠 `save_devices` 里的 `require_project` 报错，
    // 现在没找到器件会提前返回 `Ok(false)`，不先校验就会把「项目不存在」吞掉。
    require_project(project)?;
    let mut all = load_devices(project);
    let Some(device) = all.iter().find(|item| item.id == id).cloned() else {
        return Ok(false);
    };
    let name = if device.tag.trim().is_empty() {
        device.id.clone()
    } else {
        device.tag.trim().to_string()
    };
    let shown = if device.name.trim().is_empty() {
        "未命名器件"
    } else {
        device.name.trim()
    };
    let note = format!("项目 {project} · {shown}");
    let payload = serde_json::json!({
        "project": project,
        "device": device,
    });
    let snapshot =
        crate::record_trash::push("device", &device.id, &name, &note, payload)?;
    all.retain(|item| item.id != id);
    if let Err(err) = save_devices(project, &mut all) {
        let _ = crate::record_trash::discard(&snapshot);
        return Err(err);
    }
    Ok(true)
}

/// 把一条回收站里的器件快照还原回项目（同 id / 同位号 / 电源绑定冲突都拒绝，不覆盖）。
///
/// 校验口径与界面保存（`commands/harness.rs::save_device`）一致：功能定义先归一化再查问题，
/// 再查位号重复与配电盒 / 保险丝 / 搭铁绑定。还原**不自动改号**，快照里是什么就是什么；
/// 占用时由调用方保留回收快照。
pub fn restore_device_from_trash(project: &str, mut device: Device) -> Result<String, String> {
    let project = project.trim();
    require_project(project)?;
    let mut functional = device.functional.clone();
    functional.normalize();
    device.functional = functional;
    let problems = device.functional.problems();
    if !problems.is_empty() {
        return Err(join_problems(&problems));
    }
    let all = load_devices(project);
    if all.iter().any(|item| item.id == device.id) {
        return Err(format!(
            "项目 {project} 里已经有器件「{}」，没有覆盖；快照仍留在回收站",
            device.id
        ));
    }
    if !device.tag.trim().is_empty() {
        if let Some(other) = all.iter().find(|item| item.tag == device.tag) {
            return Err(format!(
                "项目 {project} 里已经有位号「{}」的器件了（{}），没有覆盖；快照仍留在回收站",
                device.tag,
                if other.name.trim().is_empty() {
                    other.id.as_str()
                } else {
                    other.name.as_str()
                }
            ));
        }
    }
    let mut candidate = all.clone();
    candidate.push(device.clone());
    let power = load_power(project);
    let mut binding = box_binding_problems(&candidate, &power.boxes);
    binding.extend(fuse_binding_problems(&candidate, &power.fuses));
    binding.extend(ground_binding_problems(&candidate, &power.grounds));
    if !binding.is_empty() {
        return Err(join_problems(&binding));
    }
    save_devices(project, &mut candidate)?;
    Ok(if device.tag.trim().is_empty() {
        device.id
    } else {
        device.tag
    })
}

fn join_problems(problems: &[String]) -> String {
    let mut message = problems
        .iter()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    if problems.len() > 6 {
        message.push_str(&format!("\n…还有 {} 条", problems.len() - 6));
    }
    message
}

/// 写本项目逻辑导线，器件原样保留。
pub fn save_logical_wires(project: &str, wires: &mut [LogicalWire]) -> Result<(), String> {
    require_project(project)?;
    db::save_logical_wires(project, wires)
}

/// 器件与逻辑导线同事务保存（原理图绘制回写）。
pub fn save_devices_and_logical_wires(
    project: &str,
    devices: &mut [Device],
    wires: &mut [LogicalWire],
) -> Result<(), String> {
    require_project(project)?;
    db::save_devices_and_logical_wires(project, devices, wires)
}

/// 保险丝 + 接地点 + 配电盒。
pub fn load_power(project: &str) -> PowerSet {
    db::load_power(project)
}

/// 写电源数据（数据库事务整项目替换，按编号排序）。
pub fn save_power(project: &str, power: &mut PowerSet) -> Result<(), String> {
    require_project(project)?;
    db::save_power(project, power)
}
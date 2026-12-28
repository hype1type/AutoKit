//! 电源分配 / 接地（§21）：保险丝与接地点是全局的，链路与汇总都是现算的。
//!
//! 从 `harness.rs` 分出来的理由和线组一样：那个文件贴着 800 行，而这一块还会长
//! （以后加「同一条保险丝上混了几个线径」「接地线总截面」这类提示）。
//!
//! 两条不许松的规则：
//!
//! 1. **删保险丝 / 接地点前先看谁在用它**。直接用是「静默把别人的引用改掉」，
//!    拦着不给删只是让人多走一步 —— 所以这里挡保存，并把「谁在用」列出来；
//! 2. **还没挂孔不算错**（`notes`）。先有保险丝才有得挂，顺序挡起来就走不过去。

use tauri::State;

use carre_core::harness::{self, DistributionBox, Fuse, GroundPoint, PowerSet};

use crate::error::{invalid, CmdResult};
use crate::state::AppState;

use super::{bad, load_all, problems_message, BoxRow, FuseRow, GroundRow, PowerDocRow};

/// 汇总：每条保险丝挂谁、每个接地点压谁（本项目内跨线束）。
pub fn power_doc(project: &str) -> CmdResult<PowerDocRow> {
    let (list, unreadable) = load_all(project);
    let saved = harness::load_power(project.trim());
    let doc = harness::build_power_with_boxes(&list, &saved.fuses, &saved.grounds, &saved.boxes);
    Ok(PowerDocRow::of(
        &doc,
        &saved.fuses,
        &saved.boxes,
        unreadable,
    ))
}

/// 「谁还挂在这条保险丝上」：删之前的挡箭牌，也是删不成时的解释。
fn fuse_users(uses: &[harness::PinUse], old: &PowerSet, id: &str) -> Vec<String> {
    uses.iter()
        .filter(|item| {
            harness::find_fuse(&old.fuses, &item.fuse).map(|fuse| fuse.id == id) == Some(true)
        })
        .map(|item| format!("{}（{}）", item.title(), item.harness_code))
        .collect()
}

fn ground_users(uses: &[harness::PinUse], old: &PowerSet, id: &str) -> Vec<String> {
    uses.iter()
        .filter(|item| {
            harness::find_ground(&old.grounds, &item.ground).map(|ground| ground.id == id)
                == Some(true)
        })
        .map(|item| format!("{}（{}）", item.title(), item.harness_code))
        .collect()
}

/// 把一长串「谁在用」折成一句（一次列二十个反而看不清是哪个）。
fn users_line(users: &[String]) -> String {
    let head = users.iter().take(3).cloned().collect::<Vec<_>>().join("、");
    if users.len() > 3 {
        format!("{head} 等 {} 个孔", users.len())
    } else {
        head
    }
}

/// 存保险丝与接地点。
///
/// 顺序：**先补 id，再校验，最后才动盘** —— 反过来的话「新加那条没 id」会被当成
/// 错误报出来，人看到的是「你自己没填」，其实是后端还没分配（同 `save_wires`）。
pub fn save_power(
    project: &str,
    fuses: Vec<FuseRow>,
    grounds: Vec<GroundRow>,
) -> CmdResult<PowerDocRow> {
    save_power_with_boxes(project, fuses, grounds, Vec::new())
}

/// 带配电盒的保存入口（命令层用）。
pub fn save_power_with_boxes(
    project: &str,
    fuses: Vec<FuseRow>,
    grounds: Vec<GroundRow>,
    boxes: Vec<BoxRow>,
) -> CmdResult<PowerDocRow> {
    let mut fuses: Vec<Fuse> = fuses.into_iter().map(FuseRow::into_fuse).collect();
    let mut grounds: Vec<GroundPoint> = grounds.into_iter().map(GroundRow::into_ground).collect();
    let mut boxes: Vec<DistributionBox> = boxes.into_iter().map(BoxRow::into_box).collect();
    let mut box_ids: Vec<String> = boxes
        .iter()
        .map(|item| item.id.clone())
        .filter(|id| !id.is_empty())
        .collect();
    for item in boxes.iter_mut() {
        if item.id.is_empty() {
            let drafts: Vec<DistributionBox> = box_ids
                .iter()
                .map(|id| DistributionBox {
                    id: id.clone(),
                    ..Default::default()
                })
                .collect();
            item.id = harness::next_box_id(&drafts);
            box_ids.push(item.id.clone());
        }
    }

    let mut ids: Vec<String> = fuses
        .iter()
        .map(|fuse| fuse.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    for fuse in fuses.iter_mut() {
        if fuse.id.trim().is_empty() {
            fuse.id = harness::next_id(ids.iter().map(String::as_str), "f-");
            ids.push(fuse.id.clone());
        }
    }
    let mut ground_ids: Vec<String> = grounds
        .iter()
        .map(|ground| ground.id.clone())
        .filter(|id| !id.trim().is_empty())
        .collect();
    for ground in grounds.iter_mut() {
        if ground.id.trim().is_empty() {
            ground.id = harness::next_id(ground_ids.iter().map(String::as_str), "gp-");
            ground_ids.push(ground.id.clone());
        }
    }

    let problems = harness::power_problems_with_boxes(&fuses, &grounds, &boxes);
    if !problems.is_empty() {
        return Err(invalid(&problems_message(&problems)));
    }
    let devices = harness::load_devices(project.trim());
    let binding = harness::box_binding_problems(&devices, &boxes);
    if !binding.is_empty() {
        return Err(invalid(&problems_message(&binding)));
    }
    let upstream_ports = harness::upstream_port_problems(&fuses, &boxes, &devices);
    if !upstream_ports.is_empty() {
        return Err(invalid(&problems_message(&upstream_ports)));
    }

    // 删掉的保险丝 / 接地点上还挂着孔：挡，并说清楚是谁
    let old = harness::load_power(project.trim());
    let (list, unreadable) = load_all(project);
    let uses = harness::pin_uses(&list);

    let mut blockers = Vec::new();
    for gone in &old.fuses {
        if fuses.iter().any(|fuse| fuse.id == gone.id) {
            continue;
        }
        let bound: Vec<&str> = devices
            .iter()
            .filter(|device| {
                device.functional.kind.trim() == "fuse"
                    && device.functional.fuse_id.trim() == gone.id.trim()
            })
            .map(|device| {
                if device.tag.trim().is_empty() {
                    device.id.trim()
                } else {
                    device.tag.trim()
                }
            })
            .collect();
        if !bound.is_empty() {
            blockers.push(format!(
                "保险丝 {} 被器件 {} 绑定",
                harness::fuse_label(gone),
                bound.join("、")
            ));
        }
        let users = fuse_users(&uses, &old, &gone.id);
        if !users.is_empty() {
            blockers.push(format!(
                "保险丝 {} 上还挂着孔：{}",
                harness::fuse_label(gone),
                users_line(&users)
            ));
        }
    }
    for gone in &old.grounds {
        if grounds.iter().any(|ground| ground.id == gone.id) {
            continue;
        }
        let bound: Vec<&str> = devices
            .iter()
            .filter(|device| {
                device.functional.kind.trim() == "ground"
                    && device.functional.ground_id.trim() == gone.id.trim()
            })
            .map(|device| {
                if device.tag.trim().is_empty() {
                    device.id.trim()
                } else {
                    device.tag.trim()
                }
            })
            .collect();
        if !bound.is_empty() {
            blockers.push(format!(
                "接地点 {} 被器件 {} 绑定",
                harness::ground_label(gone),
                bound.join("、")
            ));
        }
        let users = ground_users(&uses, &old, &gone.id);
        if !users.is_empty() {
            blockers.push(format!(
                "接地点 {} 上还接着孔：{}",
                harness::ground_label(gone),
                users_line(&users)
            ));
        }
    }
    if !blockers.is_empty() {
        return Err(bad(format!(
            "{}\n先在器件页解绑绑定的保险丝 / 搭铁点，或在孔位表里把这几处改成别的保险丝 / 接地点，再删 —— 悄悄把别人的引用清掉，装车时才发现线没保险丝",
            blockers.join("\n")
        )));
    }

    let fuse_binding = harness::fuse_binding_problems(&devices, &fuses);
    if !fuse_binding.is_empty() {
        return Err(invalid(&problems_message(&fuse_binding)));
    }
    let ground_binding = harness::ground_binding_problems(&devices, &grounds);
    if !ground_binding.is_empty() {
        return Err(invalid(&problems_message(&ground_binding)));
    }

    let mut next = PowerSet {
        fuses,
        grounds,
        boxes,
    };
    harness::save_power(project.trim(), &mut next).map_err(|err| invalid(&err))?;
    let doc = harness::build_power_with_boxes(&list, &next.fuses, &next.grounds, &next.boxes);
    Ok(PowerDocRow::of(&doc, &next.fuses, &next.boxes, unreadable))
}

#[tauri::command]
pub fn harness_power(_state: State<'_, AppState>, project: String) -> CmdResult<PowerDocRow> {
    power_doc(&project)
}

#[tauri::command]
pub fn harness_save_power(
    _state: State<'_, AppState>,
    project: String,
    fuses: Vec<FuseRow>,
    grounds: Vec<GroundRow>,
    boxes: Option<Vec<BoxRow>>,
) -> CmdResult<PowerDocRow> {
    save_power_with_boxes(&project, fuses, grounds, boxes.unwrap_or_default())
}

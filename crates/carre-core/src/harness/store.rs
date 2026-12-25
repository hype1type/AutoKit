//! 目录读写：项目 / 清单 / 器件 / 电源 / 一条线束一个目录。
//!
//! ```text
//! carre/data/harness/
//! ├── projects.json        项目清单（唯一的全局文件，见 `project.rs`）
//! ├── .trash/              删掉的项目目录
//! └── p-0001/
//!     ├── index.json       本项目清单（列表页只读它）
//!     ├── devices.json     本项目器件
//!     ├── power.json       本项目保险丝 + 接地点
//!     ├── .trash/          本项目删掉的线束
//!     └── h-0001/
//!         ├── meta.json    头 + 接插件 + 节点 + 分支段
//!         └── pins/c-0001.json  一个接插件一份孔位定义（内含各配置）
//! ```
//!
//! **每个函数都要项目**（`project: &str`，值是 `p-0001`）。这不是啰嗦：
//! 项目之间一个文件都不共用，路径只能由「项目 + 名字」拼出来，漏传就串项目。
//! `Harness::load` 那种只有 id 的入口靠 [`harness_dir`] 扫项目目录，
//! 是给「手上只有引用」的地方（配对、反查）兜底的，命令层一律走
//! [`load_in`]（知道自己在哪个项目里，不用扫）。
//!
//! 所有落盘都走 `catalog::write_atomic`：直接 `fs::write` 在断电/崩溃时会留下
//! 半份文件（AGENTS §4.2）。

use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// `carre/data/harness/`（所有项目的父目录）。
pub fn harness_root() -> PathBuf {
    crate::paths::data_dir().join("harness")
}

fn index_path(project: &str) -> PathBuf {
    project_dir(project).join("index.json")
}

fn devices_path(project: &str) -> PathBuf {
    project_dir(project).join("devices.json")
}

fn power_path(project: &str) -> PathBuf {
    project_dir(project).join("power.json")
}

/// 按 id 找线束目录（扫项目）。
///
/// **只在手上只有 id 时用**（`Harness::load`、老测试）。知道项目的调用方应当走
/// [`load_in`]：多扫一遍项目目录没必要，而且扫到两个同名目录时它选了哪个是运气。
pub fn harness_dir(id: &str) -> Option<PathBuf> {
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
    let dir = project_dir(project).join(id);
    if !dir.is_dir() {
        return Err(format!("项目 {} 里没有线束 {id}", project));
    }
    Harness::load_at(&dir, id)
}

/// 读清单。**目录扫不到不报错，返回空**（新项目就是这个状态）。
pub fn load_index(project: &str) -> Vec<HarnessHead> {
    let Ok(text) = std::fs::read_to_string(index_path(project)) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    list_at(&doc, "线束")
        .iter()
        .filter_map(HarnessHead::from_json)
        .collect()
}

/// 写清单（按线束号排序，界面上下顺序就是它）。
pub fn save_index(project: &str, heads: &mut [HarnessHead]) -> Result<(), String> {
    heads.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "线束": heads.iter().map(HarnessHead::to_json).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化清单失败：{e}"))?;
    std::fs::create_dir_all(project_dir(project)).map_err(|e| format!("项目目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&index_path(project), text.as_bytes())
}

/// 建一条新线束：分配 id、建目录、写 meta，并把它加进本项目的清单。
///
/// **线束号允许重复**：同一项目里可以有多条同号线束（比如改款并行、不同配置
/// 套用同一代号），唯一身份是内置 id（`h-0001`）。列表 / 配对 / 项目归属全按
/// id 走，所以这里不再按线束号查重。
pub fn create(project: &str, code: &str, name: &str) -> Result<Harness, String> {
    require_project(project)?;
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err("线束号不能空".to_string());
    }
    let mut heads = load_index(project);
    // id 全局唯一：配对件存的是 `h-0002/c-0001`，按 id 找目录不能有两个结果
    let id = next_id(all_harness_ids().iter().map(String::as_str), "h-");
    let mut harness = Harness::new(&id, &code);
    harness.name = name.trim().to_string();
    harness.place_at(project_dir(project).join(&id));
    harness.save()?;
    heads.push(harness.head());
    save_index(project, &mut heads)?;
    Ok(harness)
}

/// 存一条线束：写 meta，顺带刷新清单里那一行（接插件数会变）。
///
/// **写之前核一遍目录归属**：切项目时上一个项目的保存请求可能还在飞，
/// 到了这里如果直接写，就会把 A 项目的线束塞进 B 项目 —— 而且不报错，
/// 只表现为「B 项目里多了一条我没画过的线束」。
pub fn save(project: &str, harness: &Harness) -> Result<HarnessHead, String> {
    require_project(project)?;
    if !harness.dir().starts_with(project_dir(project)) {
        return Err(format!(
            "线束 {} 不在项目 {} 里：这次保存被拒（多半是切项目时上一个保存还没回来）",
            harness.id, project
        ));
    }
    harness.save()?;
    let head = harness.head();
    let mut heads = load_index(project);
    match heads.iter_mut().find(|item| item.id == harness.id) {
        Some(slot) => *slot = head.clone(),
        None => heads.push(head.clone()),
    }
    save_index(project, &mut heads)?;
    Ok(head)
}

/// 删一条线束：**整个目录挪进本项目 `.trash/`**，不直接删（AGENTS §0 第三条）。
pub fn delete(project: &str, id: &str) -> Result<PathBuf, String> {
    require_project(project)?;
    let dir = project_dir(project).join(id);
    if !dir.is_dir() {
        return Err(format!("项目 {} 里没有线束 {id}", project));
    }
    let trash = project_dir(project).join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let target = trash.join(format!("{id}-{stamp}"));
    std::fs::rename(&dir, &target).map_err(|e| format!("线束挪进回收目录失败：{e}"))?;
    let mut heads = load_index(project);
    heads.retain(|head| head.id != id);
    save_index(project, &mut heads)?;
    Ok(target)
}

/// 本项目的全部器件。
pub fn load_devices(project: &str) -> Vec<Device> {
    let Ok(text) = std::fs::read_to_string(devices_path(project)) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    list_at(&doc, "器件")
        .iter()
        .filter_map(Device::from_json)
        .collect()
}

/// 读本项目 `devices.json` 里的「逻辑导线」；读不出来就当空。
pub fn load_logical_wires(project: &str) -> Vec<LogicalWire> {
    let Ok(text) = std::fs::read_to_string(devices_path(project)) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    list_at(&doc, "逻辑导线")
        .iter()
        .filter_map(|raw| serde_json::from_value::<LogicalWire>(raw.clone()).ok())
        .map(|mut item| {
            item.normalize();
            item
        })
        .filter(|item| !item.id.is_empty())
        .collect()
}

pub fn save_devices(project: &str, devices: &mut [Device]) -> Result<(), String> {
    require_project(project)?;
    devices.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.id.cmp(&b.id)));
    let wires = load_logical_wires(project);
    let doc = serde_json::json!({
        "器件": devices.iter().map(Device::to_json).collect::<Vec<_>>(),
        "逻辑导线": wires,
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化器件失败：{e}"))?;
    std::fs::create_dir_all(project_dir(project)).map_err(|e| format!("项目目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&devices_path(project), text.as_bytes())
}

/// 写本项目 `devices.json` 里的「逻辑导线」，器件原样保留。
pub fn save_logical_wires(project: &str, wires: &mut [LogicalWire]) -> Result<(), String> {
    require_project(project)?;
    let devices = load_devices(project);
    wires.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "器件": devices.iter().map(Device::to_json).collect::<Vec<_>>(),
        "逻辑导线": wires,
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化器件失败：{e}"))?;
    std::fs::create_dir_all(project_dir(project)).map_err(|e| format!("项目目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&devices_path(project), text.as_bytes())
}

/// 保险丝 + 接地点（本项目 `power.json`）。**读不出来就当空** —— 第一次用就是没有，
/// 和清单 / 器件同一个处理（读坏了报错会让人连界面都进不去）。
pub fn load_power(project: &str) -> PowerSet {
    let Ok(text) = std::fs::read_to_string(power_path(project)) else {
        return PowerSet::default();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        return PowerSet::default();
    };
    PowerSet {
        fuses: list_at(&doc, "保险丝")
            .iter()
            .filter_map(Fuse::from_json)
            .collect(),
        grounds: list_at(&doc, "接地点")
            .iter()
            .filter_map(GroundPoint::from_json)
            .collect(),
        boxes: list_at(&doc, "配电盒")
            .iter()
            .filter_map(|raw| serde_json::from_value::<DistributionBox>(raw.clone()).ok())
            .map(|mut item| {
                item.normalize();
                item
            })
            .filter(|item| !item.id.trim().is_empty())
            .collect(),
    }
}

/// 写 `power.json`。**按编号排序**：界面上从上到下就是盒子上的顺序。
///
/// 电源分配按项目分文件（不像器件那样还能争一争）：`F01` 天然项目内唯一，
/// 而且「这条保险丝上挂了谁」要跨本项目所有线束回答 —— 一锅炖会把两个项目的
/// 常电合并成一根，下游额定电流翻倍，`overload()` 要么假报警要么漏掉真过载。
pub fn save_power(project: &str, power: &mut PowerSet) -> Result<(), String> {
    require_project(project)?;
    power
        .fuses
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .grounds
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .boxes
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "保险丝": power.fuses.iter().map(Fuse::to_json).collect::<Vec<_>>(),
        "接地点": power.grounds.iter().map(GroundPoint::to_json).collect::<Vec<_>>(),
        "配电盒": power.boxes,
    });
    let text =
        serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化电源数据失败：{e}"))?;
    std::fs::create_dir_all(project_dir(project)).map_err(|e| format!("项目目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&power_path(project), text.as_bytes())
}

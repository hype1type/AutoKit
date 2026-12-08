//! 目录读写：清单 / 器件 / 一条线束一个目录。
//!
//! ```text
//! carre/data/harness/
//! ├── index.json          清单（列表页只读它）
//! ├── devices.json        器件（全局，跨线束）
//! ├── power.json          保险丝 + 接地点（全局，跨线束，§21）
//! ├── .trash/             删掉的线束目录（AGENTS §0 第三条：只能进回收站）
//! └── h-0001/
//!     ├── meta.json       头 + 接插件 + 节点 + 分支段
//!     └── pins/c-0001.json 一个接插件一份孔位定义（内含各配置）
//! ```
//!
//! 所有落盘都走 `catalog::write_atomic`：直接 `fs::write` 在断电/崩溃时会留下
//! 半份文件（AGENTS §4.2）。

use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// `carre/data/harness/`。
pub fn harness_root() -> PathBuf {
    crate::paths::data_dir().join("harness")
}

fn index_path() -> PathBuf {
    harness_root().join("index.json")
}

fn devices_path() -> PathBuf {
    harness_root().join("devices.json")
}

fn power_path() -> PathBuf {
    harness_root().join("power.json")
}

/// 读清单。**目录扫不到不报错，返回空**（第一次用就是没有）。
pub fn load_index() -> Vec<HarnessHead> {
    let Ok(text) = std::fs::read_to_string(index_path()) else {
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
pub fn save_index(heads: &mut [HarnessHead]) -> Result<(), String> {
    heads.sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "线束": heads.iter().map(HarnessHead::to_json).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化清单失败：{e}"))?;
    std::fs::create_dir_all(harness_root()).map_err(|e| format!("线束目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&index_path(), text.as_bytes())
}

/// 建一条新线束：分配 id、建目录、写 meta，并把它加进清单。
pub fn create(code: &str, name: &str) -> Result<Harness, String> {
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err("线束号不能空".to_string());
    }
    let mut heads = load_index();
    if heads.iter().any(|head| head.code.eq_ignore_ascii_case(&code)) {
        return Err(format!("线束号 {code} 已经有一条线束了"));
    }
    let id = next_id(heads.iter().map(|head| head.id.as_str()), "h-");
    let mut harness = Harness::new(&id, &code);
    harness.name = name.trim().to_string();
    harness.save()?;
    heads.push(harness.head());
    save_index(&mut heads)?;
    Ok(harness)
}

/// 存一条线束：写 meta，顺带刷新清单里那一行（接插件数会变）。
pub fn save(harness: &Harness) -> Result<HarnessHead, String> {
    harness.save()?;
    let head = harness.head();
    let mut heads = load_index();
    match heads.iter_mut().find(|item| item.id == harness.id) {
        Some(slot) => *slot = head.clone(),
        None => heads.push(head.clone()),
    }
    save_index(&mut heads)?;
    Ok(head)
}

/// 删一条线束：**整个目录挪进 `harness/.trash/`**，不直接删（AGENTS §0 第三条）。
pub fn delete(id: &str) -> Result<PathBuf, String> {
    let dir = harness_root().join(id);
    if !dir.is_dir() {
        return Err(format!("没有线束 {id}"));
    }
    let trash = harness_root().join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let target = trash.join(format!("{id}-{stamp}"));
    std::fs::rename(&dir, &target).map_err(|e| format!("线束挪进回收目录失败：{e}"))?;
    let mut heads = load_index();
    heads.retain(|head| head.id != id);
    save_index(&mut heads)?;
    Ok(target)
}

/// 全部器件。
pub fn load_devices() -> Vec<Device> {
    let Ok(text) = std::fs::read_to_string(devices_path()) else {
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

pub fn save_devices(devices: &mut [Device]) -> Result<(), String> {
    devices.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "器件": devices.iter().map(Device::to_json).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化器件失败：{e}"))?;
    std::fs::create_dir_all(harness_root()).map_err(|e| format!("线束目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&devices_path(), text.as_bytes())
}

/// 保险丝 + 接地点（`power.json`）。**读不出来就当空** —— 第一次用就是没有，
/// 和清单 / 器件同一个处理（读坏了报错会让人连界面都进不去）。
pub fn load_power() -> PowerSet {
    let Ok(text) = std::fs::read_to_string(power_path()) else {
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
    }
}

/// 写 `power.json`。**按编号排序**：界面上从上到下就是盒子上的顺序。
pub fn save_power(power: &mut PowerSet) -> Result<(), String> {
    power
        .fuses
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    power
        .grounds
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
    let doc = serde_json::json!({
        "保险丝": power.fuses.iter().map(Fuse::to_json).collect::<Vec<_>>(),
        "接地点": power.grounds.iter().map(GroundPoint::to_json).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化电源数据失败：{e}"))?;
    std::fs::create_dir_all(harness_root()).map_err(|e| format!("线束目录建不出来：{e}"))?;
    crate::catalog::write_atomic(&power_path(), text.as_bytes())
}

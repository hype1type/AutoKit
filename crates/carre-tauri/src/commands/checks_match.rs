//! 「用哪个参数去对规格行」——**按编号**记住。
//!
//! 为什么需要：知识工程读回来的是模板作者起的属性名（`D` / `d` / `规格` / `公称直径`…），
//! 各品种不一样；`carre_core::check::MATCH_GUESS` 只能按 `D` → `d` → `da` 猜，
//! 猜不中就变成「找不到对应规格行」，用户还得手工核对。
//!
//! 为什么是「一个编号一个指定」而不是「一个零件一个指定」：
//! * 校核是**按编号**进目录的（`Q32005.CATPart` → `Q320`），同一个编号下的零件是同一份
//!   图纸的若干件，属性名必然一致，按零件存会让用户对二十个零件点二十次；
//! * 换一个编号就是换一张表（同页共用的表也可能换一套属性名），按编号存正好一格；
//! * 存在**校核文件之外**（`checks/_meta/match.json`）：校核文件是按「页」共用的，
//!   同页的 `Q320` / `Q321` 属性名可以不同，写进校核文件就没法各自指定了。
//!
//! 存储格式故意简单：`{"Q320": "D", "Q321": "规格"}`，坏了就整份当空（不外抛）。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::commands::checks::checks_dir;

/// `carre/data/checks/_meta/match.json`
///
/// 放在 `_meta/` 子目录里：`check_list` 只扫 `checks/*.json`，这份配置不会
/// 被当成一份校核文件列出来（`_history/` 也是同样道理）。
fn store_path() -> PathBuf {
    checks_dir().join("_meta").join("match.json")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    /// 编号 → 参数名
    #[serde(default)]
    items: BTreeMap<String, String>,
}

/// 读-改-写整份文件的互斥锁。
///
/// 一次指定就是「读全表 → 改一格 → 写回」，两个窗口/两个按钮同时写会**互相覆盖**
/// （后写的把先写的那条丢了）。锁只在进程内，够用：这个文件只有一个进程在写。
static LOCK: Mutex<()> = Mutex::new(());

/// 编号统一成大写去空白（目录里的编号就是大写，手输的小写也要能对上）。
fn key_of(code: &str) -> String {
    code.trim().to_uppercase()
}

fn load() -> Store {
    let Ok(text) = std::fs::read_to_string(store_path()) else {
        return Store::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save(store: &Store) -> Result<(), String> {
    let path = store_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let mut text = serde_json::to_string_pretty(store).map_err(|e| format!("序列化失败：{e}"))?;
    text.push('\n');
    carre_core::catalog::write_atomic(&path, text.as_bytes())
}

/// 这个编号指定了哪个参数（没指定返回空串）。
pub fn designated(code: &str) -> String {
    let key = key_of(code);
    if key.is_empty() {
        return String::new();
    }
    load().items.get(&key).cloned().unwrap_or_default()
}

/// 指定 / 清除（`param` 传空串就是清除）。返回存进去的值。
pub fn set_designated(code: &str, param: &str) -> Result<String, String> {
    let key = key_of(code);
    if key.is_empty() {
        return Err("编号不能为空".to_string());
    }
    let param = param.trim().to_string();
    let _guard = LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut store = load();
    if param.is_empty() {
        store.items.remove(&key);
    } else {
        store.items.insert(key, param.clone());
    }
    save(&store)?;
    Ok(param)
}

/// 命令：查这个编号指定的匹配参数（没指定返回空串）。
#[tauri::command]
pub fn check_match_param(code: String) -> String {
    designated(&code)
}

/// 命令：指定这个编号的匹配参数（空串 = 取消指定，回到自动猜）。
#[tauri::command]
pub fn check_set_match_param(code: String, param: String) -> Result<String, String> {
    let saved = set_designated(&code, &param)?;
    crate::log_info!(
        "校核匹配参数：{} → {}",
        key_of(&code),
        if saved.is_empty() {
            "（自动猜）"
        } else {
            &saved
        }
    );
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_and_clears_per_code() {
        let _ = crate::test_support::home();
        assert_eq!(set_designated("Q32005", "规格").unwrap(), "规格");
        // 大小写 / 空白都要能对上
        assert_eq!(designated(" q32005 "), "规格");
        // 同页另一个编号互不影响
        assert_eq!(designated("Q32105"), "");

        assert_eq!(set_designated("Q32005", "").unwrap(), "");
        assert_eq!(designated("Q32005"), "");
    }

    #[test]
    fn empty_code_is_rejected() {
        let _ = crate::test_support::home();
        assert!(set_designated("  ", "D").is_err());
        assert_eq!(designated(""), "");
    }
}

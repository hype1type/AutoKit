//! 设置面板的「后悔药」：备份 / 恢复 `config.json`。
//!
//! 设置里每一项都是「改完立刻写盘」，好处是所见即所得，坏处是手滑点一下
//! 「恢复默认」就再也回不去。所以每次**打开**面板前先拷一份
//! `config.bak.json`；面板里的「撤销本次改动」就拿它盖回去。
//!
//! 这里只做文件搬运，不碰界面状态 —— 那样才好在测试里跑，
//! 也不用为了验证「备份有没有写对」去启动窗口。

use std::path::{Path, PathBuf};

pub const CONFIG_NAME: &str = "config.json";
pub const BACKUP_NAME: &str = "config.bak.json";

pub fn backup_path(root: &Path) -> PathBuf {
    root.join(BACKUP_NAME)
}

/// 把 `config.json` 复制一份成 `config.bak.json`。
///
/// 源文件不存在（第一次运行、还没写过配置）时静默跳过：
/// 没有可备份的东西，也就不该报错。
pub fn backup(root: &Path) -> std::io::Result<()> {
    let src = root.join(CONFIG_NAME);
    if !src.is_file() {
        return Ok(());
    }
    let _ = std::fs::copy(&src, backup_path(root))?;
    Ok(())
}

/// 用备份覆盖 `config.json`。
///
/// 返回 `Ok(false)` 表示没有备份可恢复（本次还没打开过设置面板）。
pub fn restore(root: &Path) -> std::io::Result<bool> {
    let bak = backup_path(root);
    if !bak.is_file() {
        return Ok(false);
    }
    let _ = std::fs::copy(&bak, root.join(CONFIG_NAME))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "carre-settings-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn backup_copies_config_and_restore_puts_it_back() {
        let root = temp_root("roundtrip");
        let config = root.join(CONFIG_NAME);
        std::fs::write(&config, r#"{"ui":{"catalog_split":0.4}}"#).unwrap();

        backup(&root).unwrap();
        assert!(backup_path(&root).is_file());

        // 模拟用户把设置改坏了
        std::fs::write(&config, r#"{"ui":{"catalog_split":0.9}}"#).unwrap();
        assert!(restore(&root).unwrap());
        assert_eq!(
            std::fs::read_to_string(&config).unwrap(),
            r#"{"ui":{"catalog_split":0.4}}"#
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn restore_without_backup_reports_nothing_to_do() {
        let root = temp_root("nobackup");
        std::fs::write(root.join(CONFIG_NAME), "{}").unwrap();
        // 没备份：不该凭空造一个，也不该当成错误
        assert!(!restore(&root).unwrap());
        assert!(!backup_path(&root).is_file());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn backup_without_config_is_a_noop() {
        let root = temp_root("noconfig");
        backup(&root).unwrap();
        assert!(!backup_path(&root).is_file());
        std::fs::remove_dir_all(&root).ok();
    }
}

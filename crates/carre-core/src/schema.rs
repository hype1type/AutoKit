//! 文件格式版本的护栏。
//!
//! 为什么必须校验：serde 反序列化**会把不认识的字段默默丢掉**。一份更新版 CarRe
//! 存出来的文件（多几个字段、或多一种块类型），用旧程序读进来、再保存一次，那些
//! 字段就永久消失了 —— 全程没有任何提示，用户只会觉得"我填的东西自己没了"。
//!
//! 所以规则很简单：**比本机新的文件，在读的时候就拒掉**，并说清楚原因。
//! 读不进来就不会被写回去，数据最多是"打不开"，不会是"打不开还被我改坏了"。
//!
//! 版本号写在文件头的 `格式版本` 字段（`default` 取下面的常量，缺省即当前版本，
//! 所以老文件没有这个字段也能读）。

/// 模板文件（`data/templates/*.json`）的当前格式版本。
///
/// 什么时候加一：模板结构发生**不兼容**变化，且旧程序读进来会丢东西
/// （常见是新增了会被保存回去的字段、或改了某个字段的含义）。
/// 只加一种块类型**不用**加版本：旧程序把它当「认不出的类型」原样保留。
pub const TEMPLATE_VERSION: u32 = 1;

/// 页面文件（`data/pages/*.json`）的当前格式版本。
pub const PAGE_VERSION: u32 = 1;

/// 读到的版本号能不能被这个程序打开。
///
/// `file` 只用于报错文案（`模板「零件数据」` / `页面「制图标准」`）。
pub fn check(file: &str, found: u32, current: u32) -> Result<(), String> {
    if found > current {
        return Err(format!(
            "{file} 是更新版汽车工具箱（AutoKit）存的（格式版本 {found}，本机只认到 {current}）。\
             用旧版打开再保存会丢掉新字段，所以先升级程序，再来打开这个文件。"
        ));
    }
    Ok(())
}

/// 老版本文件读进来之后要不要迁移。
///
/// 现在没有需要迁移的结构，所以恒返回 `false`。真到了要迁移那天，**在这里**按
/// `found` 分档改字段，别把 if 堆进 `load_*_from` —— 那两个函数的职责只是
/// 「读字节 + 反序列化 + 校验版本」。
pub fn needs_migration(found: u32, current: u32) -> bool {
    found < current
}

/// 写盘前的反向检查：磁盘上那份是不是更新版。
///
/// 读的时候已经拦过一道，这里为什么还要拦：内存里这份不一定来自这个文件
/// （可能是备份恢复、可能是另一个入口构造的）。覆盖一个"比自己新"的文件，
/// 等于替用户删掉他新版里填的东西 —— 宁可让他看到一句报错。
///
/// 文件不存在、读不出来、解析不了都不拦：那些情况下我们才是能修好它的一方。
pub fn refuse_downgrade(path: &std::path::Path, current: u32) -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(());
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
    else {
        return Ok(());
    };
    let Some(found) = value.get("格式版本").and_then(|v| v.as_u64()) else {
        return Ok(());
    };
    let found = found as u32;
    if found > current {
        return Err(format!(
            "磁盘上这份是更新版汽车工具箱（AutoKit）存的（格式版本 {found}，本机只认到 {current}），\
             不能覆盖。先升级程序。"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同版本能读；老版本能读（将来交给迁移）；新版本必须拒。
    #[test]
    fn only_newer_files_are_rejected() {
        assert!(check("模板「A」", 1, 1).is_ok());
        assert!(check("模板「A」", 0, 1).is_ok(), "没有版本号的老文件要能读");
        let err = check("模板「A」", 2, 1).expect_err("比本机新的文件必须拒掉");
        // 文案要能指导操作：说清楚「为什么」和「怎么办」
        assert!(err.contains("更新版"), "{err}");
        assert!(err.contains("格式版本 2"), "{err}");
        assert!(err.contains("升级程序"), "{err}");
    }

    #[test]
    fn migration_flag_follows_direction() {
        assert!(!needs_migration(1, 1));
        assert!(needs_migration(0, 1));
        assert!(!needs_migration(3, 1), "更新的文件不迁移，是直接拒");
    }

    /// 覆盖前要看一眼磁盘：比自己新的文件不能写回去。
    #[test]
    fn downgrade_over_a_newer_file_is_refused() {
        let dir = std::env::temp_dir().join("carre-test-schema-downgrade");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let newer = dir.join("newer.json");
        std::fs::write(&newer, r#"{"格式版本": 9, "未来字段": 1}"#).unwrap();
        assert!(
            refuse_downgrade(&newer, 1).is_err(),
            "磁盘上是 9，不许用 1 覆盖"
        );

        let same = dir.join("same.json");
        std::fs::write(&same, r#"{"格式版本": 1}"#).unwrap();
        assert!(refuse_downgrade(&same, 1).is_ok());

        // 文件不存在 / 内容坏了 / 没写版本：都放行（我们才是能修好它的一方）
        assert!(refuse_downgrade(&dir.join("不存在.json"), 1).is_ok());
        let broken = dir.join("broken.json");
        std::fs::write(&broken, "{ 这不是 json").unwrap();
        assert!(refuse_downgrade(&broken, 1).is_ok());
        let no_version = dir.join("no-version.json");
        std::fs::write(&no_version, r#"{"名称": "老文件"}"#).unwrap();
        assert!(refuse_downgrade(&no_version, 1).is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

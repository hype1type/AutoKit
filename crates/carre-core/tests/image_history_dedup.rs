//! 历史备份按内容去重 + 按体积回收。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量。

use carre_core::history;
use carre_core::specs;

fn temp_home(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-dedup-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for code in ["Q1", "Q2"] {
        std::fs::create_dir_all(dir.join("carre/data/library/specs/images").join(code)).unwrap();
        std::fs::create_dir_all(dir.join("carre/data/library/specs/parts")).unwrap();
        std::fs::write(
            dir.join("carre/data/library/specs/parts")
                .join(format!("{code}.json")),
            format!(
                r#"{{
  "部件": {{
    "{code}": {{
      "编号": "{code}",
      "图": {{ "规格": {{ "文件": "{code}-规格.png" }} }}
    }}
  }}
}}
"#
            ),
        )
        .unwrap();
        // 两份**逐字节相同**的图（同页扫描件被复制了几份的真实情况）
        std::fs::write(
            dir.join("carre/data/library/specs/images")
                .join(code)
                .join(format!("{code}-规格.png")),
            b"SAME-CONTENT",
        )
        .unwrap();
    }
    dir
}

fn backup_files(home: &std::path::Path) -> Vec<String> {
    let dir = home.join("carre/data/library/specs/_history/files");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| !name.ends_with(".thumb.png"))
        .collect()
}

#[test]
fn identical_images_share_one_backup() {
    let home = temp_home("content");
    std::env::set_var("CARRE_HOME", &home);

    // 两个编号各移除一次：内容一模一样，备份应该只留一份
    let pending = history::begin("Q1", "规格");
    specs::detach_image("Q1", "规格").unwrap();
    let first = history::end("Q1", "规格", "移除", "", pending).expect("应有记录");

    let pending = history::begin("Q2", "规格");
    specs::detach_image("Q2", "规格").unwrap();
    let second = history::end("Q2", "规格", "移除", "", pending).expect("应有记录");

    assert!(first.backup.is_some() && second.backup.is_some());
    assert_eq!(
        first.backup, second.backup,
        "内容相同的两张图应当共用同一份备份"
    );
    assert_eq!(backup_files(&home).len(), 1, "备份目录里不该有第二份拷贝");

    // 回滚第一个编号：文件要从那份共用备份里复原出来
    history::rollback(1).expect("回滚应成功"); // index 1 = Q1 那条（最新在前）
    assert!(
        home.join("carre/data/library/specs/images/Q1/Q1-规格.png")
            .is_file(),
        "回滚要从共用备份把图写回去"
    );

    let _ = std::fs::remove_dir_all(&home);
}

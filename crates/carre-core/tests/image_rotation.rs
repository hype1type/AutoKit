//! 旋转角度按**图片文件**记录：转正一次，下次打开还是那个方向。
//!
//! 单独一个测试文件 = 单独一个进程：`CARRE_HOME` 是进程级环境变量，
//! `paths::base_dir()` 还带 `OnceLock` 缓存，多个场景挤在同一个进程里会互相污染。

use carre_core::specs::{load_rotations, rotation_key, rotation_of, set_rotation};

fn temp_home(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-rot-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre").join("data").join("library").join("specs").join("images")).unwrap();
    dir
}

#[test]
fn rotation_is_remembered_per_image_file() {
    let home = temp_home("basic");
    std::env::set_var("CARRE_HOME", &home);
    let image = home
        .join("carre")
        .join("data")
        .join("library")
        .join("specs")
        .join("images")
        .join("Q126-规格.png");
    std::fs::write(&image, b"\x89PNG\r\n\x1a\nfake").unwrap();

    // 没记录过：调用方自己决定默认值
    assert_eq!(rotation_of(&image), None);

    set_rotation(&image, 90).unwrap();
    assert_eq!(rotation_of(&image), Some(90));
    // 键是相对 specs 的路径：数据目录整体搬家也不会失配
    assert_eq!(rotation_key(&image), "images/Q126-规格.png");
    assert!(load_rotations().contains_key("images/Q126-规格.png"));

    // 再转一次覆盖，不是叠加
    set_rotation(&image, 180).unwrap();
    assert_eq!(rotation_of(&image), Some(180));

    // 转回正放：**0 也要记**（这是一个明确的选择，不能被默认 90° 盖回去）
    set_rotation(&image, 0).unwrap();
    assert_eq!(rotation_of(&image), Some(0));
    assert_eq!(load_rotations().len(), 1);

    // 只支持 90° 的整数倍
    assert!(set_rotation(&image, 45).is_err());
    // 360 等价于 0
    set_rotation(&image, 360).unwrap();
    assert_eq!(rotation_of(&image), Some(0));

    // 记录是按文件区分的：另一张图还是「没记录」
    let other = image.with_file_name("Q126-技术条件.png");
    std::fs::write(&other, b"\x89PNG\r\n\x1a\nfake").unwrap();
    assert_eq!(rotation_of(&other), None);
    set_rotation(&other, 270).unwrap();
    assert_eq!(rotation_of(&other), Some(270));
    assert_eq!(rotation_of(&image), Some(0), "互不影响");

    let _ = std::fs::remove_dir_all(&home);
}

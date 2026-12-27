//! 清空「工具页回收站」时，`media/.trash/` 里删不掉的东西**必须报出来**。
//!
//! 以前这里是 `let _ = std::fs::remove_*`：图片还占着几百兆、文件被别的程序
//! 占着，界面照样弹「已清空」——用户下次再点一次还是清不掉，也不知道为什么。
//!
//! 触发条件很好造：以「只共享读」的方式开着文件句柄，删除就会拒绝访问。
//!
//! `CARRE_HOME` + `paths::base_dir()` 是**进程级**的，所以整个文件只留一个用例。

use std::path::PathBuf;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre/data/json/pages")).unwrap();
    std::fs::create_dir_all(dir.join("carre/data/json/templates")).unwrap();
    dir
}

#[cfg(windows)]
#[test]
fn locked_files_in_the_media_trash_are_reported_not_swallowed() {
    use std::os::windows::fs::OpenOptionsExt;

    let home = temp_home("trash-purge-locked");
    std::env::set_var("CARRE_HOME", &home);
    let media_trash = home.join("carre/data/json/pages/media/.trash");

    // 一份「删页时整目录挪进来」的图片目录，里面有一张被占用的图
    let folder = media_trash.join("甲页-20261031-120000.000");
    std::fs::create_dir_all(&folder).unwrap();
    let locked = folder.join("a.png");
    std::fs::write(&locked, vec![b'x'; 4096]).unwrap();
    // 只共享读 → 别人删不掉它
    let handle = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&locked)
        .unwrap();

    let err = carre_core::page::purge_all().expect_err("删不掉还报成功，等于骗用户");
    assert!(err.contains("删不掉"), "{err}");
    assert!(
        err.contains("a.png") || err.contains("甲页"),
        "报错要指出是哪一项：{err}"
    );
    assert!(locked.exists(), "被占用的文件本来就不该消失");

    // 占用解除之后能清干净
    drop(handle);
    let (count, _) = carre_core::page::purge_all().expect("占用解除后应当清得掉");
    assert_eq!(count, 0, "这一栏只有图片，页面 json 一份也没有");
    assert!(!folder.exists(), "目录该跟着没了");
}

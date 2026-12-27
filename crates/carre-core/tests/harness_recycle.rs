//! 线束 / 项目的回收站：删进去要列得出来、还原得回去、彻底删要真删掉。
//!
//! 整份文件只留一个用例：`CARRE_HOME` + `paths::base_dir()` 的 `OnceLock`
//! 是**进程级**的，多个用例并行跑会互相抢同一个数据目录。

use std::path::PathBuf;

use carre_core::harness;

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre/data/json/harness")).unwrap();
    dir
}

fn read_id(dir: PathBuf) -> String {
    let text = std::fs::read_to_string(dir.join("meta.json")).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    doc["id"].as_str().unwrap_or_default().to_string()
}

#[test]
fn harness_and_project_trash_round_trip() {
    let home = temp_home("harness-recycle");
    std::env::set_var("CARRE_HOME", &home);

    // ---------- 1. 建项目 + 两条线束 ----------
    let p1 = harness::create_project("P01", "甲方车型", "").unwrap();
    let a = harness::create(&p1.id, "HX-0101", "甲线束").unwrap();
    let b = harness::create(&p1.id, "HX-0102", "乙线束").unwrap();
    assert_eq!(harness::list().len(), 0, "刚建的东西不该在回收站里");

    // ---------- 2. 删一条线束：进回收站、清单里去掉 ----------
    harness::delete(&p1.id, &b.id).unwrap();
    assert_eq!(harness::load_index(&p1.id).len(), 1);
    let items = harness::list();
    assert_eq!(items.len(), 1);
    let gone = &items[0];
    assert_eq!(gone.kind, harness::KIND_HARNESS);
    assert_eq!(gone.project, p1.id);
    assert_eq!(gone.id, b.id);
    assert_eq!(gone.code, "HX-0102", "回收站要认得出是哪条线束");
    assert_eq!(gone.name, "乙线束");
    assert_eq!(gone.time.len(), 16, "时间要能显示成「2026-12-14 19:50」");
    assert!(gone.bytes > 0, "要能看出它占多少地方");
    let snapshot = gone.dir.clone();

    // ---------- 3. 撞号：删完再建一条，新线束会把老 id 捡走 ----------
    let c = harness::create(&p1.id, "HX-0103", "丙线束").unwrap();
    assert_eq!(c.id, b.id, "按「现有最大值 + 1」发号，老 id 会被捡回");
    let back = harness::restore(harness::KIND_HARNESS, &p1.id, &snapshot).unwrap();
    assert_ne!(back, b.id, "目标 id 已被占，必须另给一个号");
    assert_eq!(
        read_id(home.join("carre/data/json/harness").join(&p1.id).join(&back)),
        back,
        "换号之后 meta.json 里的 id 也要跟着改，否则目录一个号、文件一个号"
    );
    let heads = harness::load_index(&p1.id);
    assert_eq!(heads.len(), 3, "还原要把清单那一行补回来");
    assert!(heads
        .iter()
        .any(|head| head.id == back && head.code == "HX-0102"));

    // ---------- 4. 彻底删：目录真的没了 ----------
    harness::delete(&p1.id, &c.id).unwrap();
    let one = harness::list();
    assert_eq!(one.len(), 1);
    harness::purge(harness::KIND_HARNESS, &p1.id, &one[0].dir).unwrap();
    assert!(harness::list().is_empty());
    // 重复删是成功（用户要的结果已经达成）
    harness::purge(harness::KIND_HARNESS, &p1.id, &one[0].dir).unwrap();

    // ---------- 5. 清空一栏（空项目号 = 所有项目一起清） ----------
    harness::delete(&p1.id, &a.id).unwrap();
    assert_eq!(harness::list().len(), 1);
    let (count, bytes) = harness::empty(harness::KIND_HARNESS, "").unwrap();
    assert_eq!(count, 1);
    assert!(bytes > 0);
    assert!(harness::list().is_empty());

    // ---------- 6. 删项目：代号与名称跟着快照走 ----------
    harness::delete_project(&p1.id).unwrap();
    let projects = harness::list();
    assert_eq!(projects.len(), 1);
    let dead = &projects[0];
    assert_eq!(dead.kind, harness::KIND_PROJECT);
    assert_eq!(dead.code, "P01", "项目清单那一行已经删了，只能靠快照记住");
    assert_eq!(dead.name, "甲方车型");
    assert_eq!(dead.harnesses, 1, "第 3 步还原回来的 HX-0102 还在里面");

    // ---------- 7. 项目撞号：新项目拿走 p-0001，还原要另给号 ----------
    let p2 = harness::create_project("P02", "乙方车型", "").unwrap();
    assert_eq!(p2.id, p1.id, "项目号也是「现有最大值 + 1」，会捡回老号");
    let project_back = harness::restore(harness::KIND_PROJECT, "", &dead.dir).unwrap();
    assert_ne!(project_back, p1.id);
    let all = harness::load_projects();
    assert_eq!(all.len(), 2);
    let restored = all.iter().find(|item| item.id == project_back).unwrap();
    assert_eq!(restored.code, "P01", "代号不能被目录名顶掉");
    assert_eq!(restored.name, "甲方车型");
    // `.project.json` 只是还原用的，不该留在项目目录里
    assert!(!home
        .join("carre/data/json/harness")
        .join(&project_back)
        .join(".project.json")
        .exists());

    // ---------- 8. 路径穿越不许钻出去 ----------
    assert!(harness::purge(harness::KIND_PROJECT, "", "../..").is_err());
}

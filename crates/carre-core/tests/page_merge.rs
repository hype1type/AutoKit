//! 导入合并：并进当前页、内容相同的条目跳过（同一个文件导两次不会翻倍）。
//!
//! 单独一个进程：`CARRE_HOME` + `paths::base_dir()` 的 `OnceLock` 是进程级的。

use serde_json::json;

use carre_core::export;
use carre_core::{Entry, Page};

fn entry(title: &str, name: &str, size: serde_json::Value) -> Entry {
    let mut entry = Entry::new(title);
    entry.set("名称", json!(name));
    entry.set("规格", size);
    entry
}

#[test]
fn merge_appends_new_and_filters_old() {
    let mut page = Page::new("检验记录", "");
    page.add(entry("第一条", "六角螺栓", json!("M10")));
    page.add(entry("第二条", "六角螺母", json!(10)));

    // 导进来三条：两条跟现有的一样（其中一条数字存成了 10.0），一条是新的
    let incoming = vec![
        entry("第一条", "六角螺栓", json!("M10")),
        // 同一个值，但存过的 JSON 会变成浮点：按内容比不能当成新的
        entry("第二条", "六角螺母", json!(10.0)),
        entry("第三条", "平垫圈", json!("M10")),
    ];
    let report = export::merge_into_page(&mut page, &incoming);
    assert_eq!(report.added, 1, "只该加进来一条");
    assert_eq!(report.skipped, 2, "另两条内容已经在了");
    assert_eq!(page.entries.len(), 3);
    assert_eq!(page.entries[2].title, "第三条");

    // 新条目的 id 不能跟已有的撞（列表靠 id 定位）
    let ids: std::collections::HashSet<&str> = page.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids.len(), 3);

    // 同一个文件再导一次：一条都不加
    let again = export::merge_into_page(&mut page, &incoming);
    assert_eq!(again.added, 0);
    assert_eq!(again.skipped, 3);
    assert_eq!(page.entries.len(), 3);

    // 同一个 id：哪怕内容变了也跳过（那条本机可能更新，不该被旧文件顶掉）
    let mut same_id = entry("第一条", "六角螺栓", json!("M10"));
    same_id.id = page.entries[0].id.clone();
    same_id.set("名称", json!("改过的名字"));
    let report = export::merge_into_page(&mut page, &[same_id]);
    assert_eq!(report.added, 0, "同 id 不新增");
    assert_eq!(report.skipped, 1);

    // 改了一个字就是新数据（导入是补新数据，不是覆盖现状）
    let changed = vec![entry("第二条", "六角螺母", json!("M12"))];
    let report = export::merge_into_page(&mut page, &changed);
    assert_eq!(report.added, 1);
    assert_eq!(page.entries.len(), 4);
    // 老的那条没被改掉
    assert_eq!(
        carre_core::block::as_text(page.entries[1].value("规格")),
        "10"
    );
}

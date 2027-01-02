//! 三类代号册的回收站入口：端子 / 线束 / 接插件各有一份 `.trash/`，
//! 回收站的「代号册」一栏把三份合在一起列，按 `kind` 分派还原 / 彻底删除。

use crate::{connector_code, harness_code, terminal};

#[derive(Clone, Debug)]
pub struct Item {
    /// `terminal` / `harness` / `connector`
    pub kind: &'static str,
    pub kind_label: &'static str,
    pub item: crate::trash::FileItem,
}

fn label_of(kind: &str) -> &'static str {
    match kind {
        "terminal" => "端子代号册",
        "harness" => "线束代号册",
        "connector" => "接插件代号册",
        _ => "代号册",
    }
}

/// 列出三类代号册回收目录里的全部快照（按删除时间倒序）。
pub fn list() -> Vec<Item> {
    let mut out = Vec::new();
    let mut push_all = |kind: &'static str, items: Vec<crate::trash::FileItem>| {
        for item in items {
            out.push(Item {
                kind,
                kind_label: label_of(kind),
                item,
            });
        }
    };
    push_all("terminal", terminal::Store::app().trash_list());
    push_all("harness", harness_code::Store::app().trash_list());
    push_all("connector", connector_code::Store::app().trash_list());
    out.sort_by(|a, b| b.item.time.cmp(&a.item.time).then_with(|| a.item.name.cmp(&b.item.name)));
    out
}

fn find(kind: &str, path: &str) -> Result<crate::trash::FileItem, String> {
    let items = match kind {
        "terminal" => terminal::Store::app().trash_list(),
        "harness" => harness_code::Store::app().trash_list(),
        "connector" => connector_code::Store::app().trash_list(),
        other => return Err(format!("不认识的代号册类型：{other}")),
    };
    items
        .into_iter()
        .find(|item| item.path.display().to_string() == path)
        .ok_or_else(|| "代号册回收目录里没有这一条".to_string())
}

/// 还原一册（按原 id 写回，同 id 已存在时拒绝）。
pub fn restore(kind: &str, path: &str) -> Result<String, String> {
    let item = find(kind, path)?;
    match kind {
        "terminal" => terminal::Store::app().restore_trash(&item),
        "harness" => harness_code::Store::app().restore_trash(&item),
        "connector" => connector_code::Store::app().restore_trash(&item),
        other => Err(format!("不认识的代号册类型：{other}")),
    }
}

/// 彻底删除一册快照。
pub fn purge(kind: &str, path: &str) -> Result<(), String> {
    let item = find(kind, path)?;
    crate::trash::purge(&item)
}

/// 清空三类代号册回收目录，返回（份数, 字节）。
pub fn empty() -> Result<(usize, u64), String> {
    let mut count = 0usize;
    let mut bytes = 0u64;
    let mut failed: Vec<String> = Vec::new();
    for dir in [
        terminal::Store::app().trash_dir(),
        harness_code::Store::app().trash_dir(),
        connector_code::Store::app().trash_dir(),
    ] {
        match crate::trash::purge_dir(&dir) {
            Ok((c, b)) => {
                count += c;
                bytes += b;
            }
            Err(err) => failed.push(err),
        }
    }
    if failed.is_empty() {
        Ok((count, bytes))
    } else {
        Err(failed.join("；"))
    }
}

//! 并发写盘：`page::update` / `template::update` 必须把「读 → 改 → 写」整段锁住。
//!
//! 为什么单独成一个文件：要独占一个数据根（`CARRE_HOME` 是进程级环境变量），
//! 而 cargo 把同一个测试文件里的用例放在**同一个进程里并行**跑，两个用例各设一次
//! `CARRE_HOME` 会互相踩。所以整份文件只有一个 `#[test]`，里面分三段。
//!
//! 这里要复现的场景：Tauri 的非 async command 跑在线程池里，两个写命令可以真并发。
//! 每个写命令都是「读整页 → 改一条 → 写整页」，不锁的话后写的那个把先写的整份覆盖掉，
//! 用户看到的是"刚填的东西自己变回去了"，全程没有任何报错。

use std::path::PathBuf;
use std::thread;

use carre_core::{page, template};

fn temp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carre-concurrent-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("carre").join("data").join("json").join("pages")).unwrap();
    std::fs::create_dir_all(dir.join("carre").join("data").join("json").join("templates")).unwrap();
    dir
}

/// 8 线程一起往同一页加条目 —— 一条都不许丢。
const THREADS: usize = 8;

#[test]
fn concurrent_writes_keep_every_change() {
    let home = temp_home("main");
    std::env::set_var("CARRE_HOME", &home);

    // ------------------------------------------------------------------
    // 1) 页面：8 线程各加 25 条，最后必须正好 200 条
    //
    // 不锁的版本这里会少很多条（每次撞车丢一批），而且日志里一句错都没有。
    // ------------------------------------------------------------------
    const PAGE_NAME: &str = "并发页";
    const PER_THREAD: usize = 25;
    page::save_page(&page::Page::new(PAGE_NAME, "")).expect("建页失败");

    let mut handles = Vec::new();
    for t in 0..THREADS {
        handles.push(thread::spawn(move || {
            for i in 0..PER_THREAD {
                let title = format!("T{t}-{i}");
                page::update(PAGE_NAME, |p| {
                    p.upsert(page::Entry::new(&title));
                    Ok(())
                })
                .unwrap_or_else(|e| panic!("第 {t} 个线程加第 {i} 条失败：{e}"));
            }
        }));
    }
    for handle in handles {
        handle.join().expect("线程炸了");
    }

    let saved = page::load_page(PAGE_NAME).expect("读回失败");
    assert_eq!(
        saved.entries.len(),
        THREADS * PER_THREAD,
        "有写入被覆盖了：期望 {} 条，实际 {} 条",
        THREADS * PER_THREAD,
        saved.entries.len()
    );
    // id 也得互不相同（并发下 `fresh_id` 撞了会表现为"加了一条却少了一条"）
    let mut ids: Vec<&str> = saved.entries.iter().map(|e| e.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), saved.entries.len(), "条目 id 重复了");

    // ------------------------------------------------------------------
    // 2) 模板：8 线程各往后追加一个字符
    //
    // 这一段比条数更狠：`note` 是同一个字符串，覆盖一次就永久少一个字符。
    // ------------------------------------------------------------------
    const TPL_NAME: &str = "并发模板";
    template::save_template(&template::Template::blank(TPL_NAME)).expect("建模板失败");

    let mut handles = Vec::new();
    for _ in 0..THREADS {
        handles.push(thread::spawn(move || {
            template::update(TPL_NAME, |t| {
                t.note.push('x');
                Ok(())
            })
            .expect("模板 update 失败");
        }));
    }
    for handle in handles {
        handle.join().expect("线程炸了");
    }
    let tpl = template::load_template(TPL_NAME).expect("读回失败");
    assert_eq!(
        tpl.note.len(),
        THREADS,
        "有追加被覆盖了：期望 {THREADS} 个字符，实际 {}",
        tpl.note.len()
    );

    // ------------------------------------------------------------------
    // 3) 兜底：完全不用 `update` 地并发 `save_page` 也不能报错
    //
    // 这一条守的是临时文件名的唯一性。以前 `write_atomic` 固定写 `xxx.json.tmp`，
    // 两个写同时进行时，一个 rename 完之后另一个 rename 找不到文件 → 保存直接失败。
    // 数据会丢（这是不用 `update` 的代价），但**不许因此报错丢掉整次操作**。
    // ------------------------------------------------------------------
    let mut handles = Vec::new();
    for t in 0..THREADS {
        handles.push(thread::spawn(move || {
            for i in 0..10 {
                let mut p = page::load_page(PAGE_NAME).expect("读失败");
                if let Some(first) = p.entries.first_mut() {
                    first.title = format!("raw-{t}-{i}");
                }
                page::save_page(&p)
                    .unwrap_or_else(|e| panic!("第 {t} 个线程裸写第 {i} 次失败：{e}"));
            }
        }));
    }
    for handle in handles {
        handle.join().expect("线程炸了");
    }
    // 裸写**会**丢条目（最后写的人拿的是一份旧快照，整份覆盖），这是不用 `update` 的代价。
    // 这里只守两件不该发生的事：文件被写坏（解析失败）、保存直接报错。
    let final_page = page::load_page(PAGE_NAME).expect("并发裸写之后文件坏了");
    assert!(
        !final_page.entries.is_empty(),
        "被踩成空页了，说明临时文件互相干扰"
    );
}

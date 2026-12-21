//! 数据页 / 模板的端到端往返测试：新建 → 改块与表 → 存 → 重读 → 一致。
//!
//! 阶段 4 的验收标准是「能增删改条目、编辑表格、保存后重开数据一致」。
//! 这里用临时的 CARRE_HOME（独立进程），所以不会碰真实的 `carre/data/`。

use std::path::PathBuf;

use carre_tauri_lib::commands::{page_io, pages};
use carre_tauri_lib::state::AppState;

/// 这个文件里的用例共用**同一个**临时数据目录。
///
/// 为什么必须共用：`paths::base_dir()` 是 `OnceLock`，进程里第一次解析就定死了；
/// 两个用例各设一个 `CARRE_HOME` 只会互相踩（谁先跑谁决定整个进程用哪个目录）。
/// 再加一把锁串行执行，避免并行线程同时建/删同一批文件。
static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn shared_home() -> PathBuf {
    HOME.get_or_init(|| {
        let base = temp_home("shared");
        std::env::set_var("CARRE_HOME", &base);
        base
    })
    .clone()
}

fn temp_home(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("carre-page-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("carre").join("data")).unwrap();
    std::fs::create_dir_all(base.join("carre").join("data").join("templates")).unwrap();
    std::fs::create_dir_all(base.join("carre").join("pages")).unwrap();
    base
}

#[test]
fn page_and_template_round_trip() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // 首次调用会把进程的 CARRE_HOME 指向临时目录，后面所有读写都落在那里
    shared_home();
    let _state = AppState::new();

    // 1) 建模板：一个文字块 + 一张 3 列的表
    let template = pages::new_template("测试模板".to_string(), Some("blank".to_string()))
        .expect("新建模板失败");
    let mut template = template;
    template.blocks.push(carre_core::block::BlockDef::new(
        "名称",
        carre_core::block::BlockKind::Text,
    ));
    let mut table = carre_core::template::TableDef {
        key: "尺寸".to_string(),
        key_column: "规格".to_string(),
        ..Default::default()
    };
    table
        .columns
        .push(carre_core::template::ColumnDef::new("规格"));
    table
        .columns
        .push(carre_core::template::ColumnDef::new("直径"));
    template.table = Some(table);
    pages::save_template(template.clone()).expect("保存模板失败");

    // 2) 建页面并挂上模板
    pages::create_page(
        "测试页".to_string(),
        "测试模板".to_string(),
        Some("测".to_string()),
        None,
    )
    .expect("新建页面失败");

    // 3) 加一条条目，改块、改表，存盘
    let mut entry = pages::new_entry(Some("第一条".to_string()));
    entry.set("名称", serde_json::json!("螺母"));
    entry.table = Some(serde_json::json!({
        "行": [
            { "规格": "M8", "直径": "8" },
            { "规格": "M10", "直径": "10" }
        ]
    }));
    let payload = pages::save_entry("测试页".to_string(), entry.clone()).expect("保存条目失败");
    assert_eq!(payload.page.entries.len(), 1);

    // 4) 重读：块值、表、列、列宽都要还在
    let reloaded = pages::load_payload("测试页").expect("重读页面失败");
    let saved = &reloaded.page.entries[0];
    assert_eq!(saved.title, "第一条");
    assert_eq!(
        saved.value("名称").and_then(|v| v.as_str()),
        Some("螺母"),
        "块的值丢了"
    );
    let rows = saved
        .table
        .as_ref()
        .and_then(|t| t.get("行"))
        .and_then(|r| r.as_array())
        .expect("表行丢了");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].get("直径").and_then(|v| v.as_str()), Some("10"));

    // 生效列来自模板，宽度由 core 的排版规则给出
    assert_eq!(reloaded.columns[&saved.id].len(), 2);
    let widths = &reloaded.widths[&saved.id];
    assert_eq!(widths.len(), 2);
    assert!(widths.iter().all(|w| *w > 0.0), "列宽不该是 0");

    // 5) 再改一次（模拟编辑器里改单元格），确认是 upsert 而不是新增
    let mut edited = saved.clone();
    edited.set("名称", serde_json::json!("螺栓"));
    if let Some(list) = edited
        .table
        .as_mut()
        .and_then(|t| t.get_mut("行"))
        .and_then(|r| r.as_array_mut())
    {
        list[0]["直径"] = serde_json::json!("8.5");
    }
    let payload = pages::save_entry("测试页".to_string(), edited).expect("更新条目失败");
    assert_eq!(
        payload.page.entries.len(),
        1,
        "同 id 保存应该覆盖，不是新增"
    );
    assert_eq!(
        payload.page.entries[0]
            .table
            .as_ref()
            .and_then(|t| t.get("行"))
            .and_then(|r| r.as_array())
            .and_then(|r| r[0].get("直径"))
            .and_then(|v| v.as_str()),
        Some("8.5")
    );

    // 6) 删除条目 → 进回收站 → 还原回来
    let entry_id = payload.page.entries[0].id.clone();
    let after = pages::remove_entry("测试页".to_string(), entry_id).expect("删除条目失败");
    assert_eq!(after.page.entries.len(), 0);
    let trash = page_io::entry_trash();
    assert_eq!(trash.len(), 1, "删掉的条目应该在回收站里");
    let restored = page_io::restore_entry(trash[0].file.clone()).expect("还原条目失败");
    assert!(restored.contains("第一条") || restored.contains("测试页") || !restored.is_empty());
    assert_eq!(
        pages::load_payload("测试页").unwrap().page.entries.len(),
        1,
        "还原之后应该回到页面上"
    );

    // 7) 导出内容非空
    let markdown = page_io::export_page_markdown("测试页".to_string()).expect("导出 Markdown 失败");
    assert!(markdown.contains("测试页") || markdown.contains("螺栓"));
    let json = page_io::export_page_json("测试页".to_string()).expect("导出 JSON 失败");
    assert!(json.contains("carre-page"));

    // 8) 坏输入要报错，不 panic
    assert!(pages::load_payload("没有这一页").is_err());
    assert!(pages::get_template("没有这个模板".to_string()).is_err());
}

/// 新建工具页（旧版向导的等价路径）：页面 + 随页锁定的模板一次建好。
#[test]
fn create_tool_page_locks_its_template() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _base = shared_home();
    let _state = AppState::new();

    // 向导里就是这么拼 blocks 的：键 = 显示名（重名加序号）
    let mut blocks = vec![
        carre_core::block::BlockDef::new("名称", carre_core::block::BlockKind::Text),
        carre_core::block::BlockDef::new("备注", carre_core::block::BlockKind::LongText),
    ];
    blocks[0].required = true;
    blocks[0].label = "名称".to_string();
    blocks[1].label = "备注".to_string();
    // 带一张「列不固定」的空表
    let table = carre_core::template::TableDef {
        key: "尺寸".to_string(),
        open_columns: true,
        ..Default::default()
    };

    let name = pages::create_tool_page(
        "检验记录".to_string(),
        Some("向导建的页".to_string()),
        blocks,
        Some(table),
    )
    .expect("建工具页失败");
    assert_eq!(name, "检验记录");

    // 页面列得出来、模板跟着建好并且是锁定的
    let metas = carre_core::page::list_pages();
    let meta = metas
        .iter()
        .find(|meta| meta.name == "检验记录")
        .expect("新建的页应该出现在列表里");
    assert_eq!(meta.template, "检验记录");
    let template = carre_core::template::load_template(&meta.template).expect("模板应该建出来了");
    assert!(template.locked, "工具页的模板必须是锁定的");
    assert_eq!(template.blocks.len(), 2);
    assert!(template
        .table
        .as_ref()
        .map(|t| t.open_columns)
        .unwrap_or(false));

    // 新页能直接加条目
    let payload = pages::load_payload("检验记录").expect("新页应该能读出来");
    assert_eq!(payload.page.entries.len(), 0);
    assert!(payload.problems.iter().all(|p| !p.error), "不该有校验错误");

    // 重名要报错而不是盖掉
    assert!(pages::create_tool_page("检验记录".to_string(), None, vec![], None).is_err());
}

/// 模板上勾了「必填」就真的挡保存 —— 但只挡**已存在的条目**，
/// 新建出来的空壳必须放行（`add_entry` 是先存空条目再进编辑态的，拦了就没法建条目）。
#[test]
fn required_field_blocks_saving_an_existing_entry() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _base = shared_home();
    let _state = AppState::new();

    let mut name = carre_core::block::BlockDef::new("名称", carre_core::block::BlockKind::Text);
    name.required = true;
    name.label = "零件名称".to_string();
    pages::create_tool_page("必填测试".to_string(), None, vec![name], None).expect("建页失败");

    // 1) 新条目：空着也能存（否则新建不了条目）
    let mut entry = pages::new_entry(Some("新条目".to_string()));
    pages::save_entry("必填测试".to_string(), entry.clone()).expect("新条目应该能存");

    // 2) 已经在页里了：缺必填就不让存，错误里要带显示名（不是键）
    entry.set("名称", serde_json::json!(""));
    let err = match pages::save_entry("必填测试".to_string(), entry.clone()) {
        Ok(_) => panic!("缺必填不该存进去"),
        Err(err) => err,
    };
    assert!(err.contains("必填项还没填"), "{err}");
    assert!(err.contains("零件名称"), "错误里要写显示名：{err}");

    // 3) 填上就过
    entry.set("名称", serde_json::json!("挡圈"));
    let payload = pages::save_entry("必填测试".to_string(), entry).expect("填了必填就该能存");
    assert_eq!(payload.page.entries.len(), 1);
}

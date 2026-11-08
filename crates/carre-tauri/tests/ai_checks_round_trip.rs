//! AI 识别 → 落盘 → 读回 → 校核 的端到端用例。
//!
//! **不联网**：`ai::recognize_with` 接受任意 `Vision`，这里注入一个假模型。
//! 真正要验证的是链路本身 —— 草稿能落盘、`find_for` 能读回来、`verify` 能判出
//! `ok` / `bad`、覆盖要先确认、`识别` 留痕不会丢。
//!
//! 与其它集成测试一样，用**临时的 `CARRE_HOME`**：`paths::base_dir()` 是进程级
//! `OnceLock`，所以这套用例必须独占一个进程（`cargo test --test ai_checks_round_trip`）。

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use carre_core::check::AiTrace;
use carre_tauri_lib::ai::{self, Prepared, Retry, Vision};
use carre_tauri_lib::commands::checks;
use carre_tauri_lib::state::AppState;

/// 造一个只够用的数据根：一条目录（Q66601）+ 空的规格分片目录。
fn temp_home(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("carre-ai-checks-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("carre").join("data");
    std::fs::create_dir_all(data.join("specs").join("parts")).unwrap();
    std::fs::create_dir_all(base.join("carre").join("config")).unwrap();
    std::fs::write(
        data.join("standard_parts.json"),
        r#"{"_meta":{"名称":"测试目录"},"条目":[{"代号":"Q66601","采用标准":"QC/T 666","产品名称":"测试螺栓","备注":"","页次":600}]}"#,
    )
    .unwrap();
    base
}

/// 假模型：按顺序吐准备好的回复，记下被调用几次。
struct FakeVision {
    replies: Vec<String>,
    calls: Cell<usize>,
}

impl FakeVision {
    fn new(replies: &[&str]) -> Self {
        Self {
            replies: replies.iter().map(|text| text.to_string()).collect(),
            calls: Cell::new(0),
        }
    }

    fn calls(&self) -> usize {
        self.calls.get()
    }
}

impl Vision for FakeVision {
    fn model(&self) -> String {
        "fake-vl".to_string()
    }

    fn ask(
        &self,
        _images: &[String],
        _note: &str,
        _retry: Option<Retry<'_>>,
    ) -> Result<String, String> {
        let index = self.calls.get();
        self.calls.set(index + 1);
        Ok(self.replies[index.min(self.replies.len() - 1)].clone())
    }
}

fn prepared() -> Prepared {
    Prepared {
        images: vec![vec![0xFF, 0xD8, 0xFF, 0x00]],
        warnings: vec!["这张表被切成 2 片（相邻重叠 120px）".to_string()],
        width: 1200,
        height: 2600,
    }
}

const TABLE: &str = r#"{"meta":{"standard":"QC/T 666","part_name":"测试螺栓"},
  "columns":[{"key":"d","label":"螺纹规格","kind":"key","unit":"mm"},
             {"key":"s","label":"对边宽度","kind":"range","unit":"mm"}],
  "rows":[{"d":"6","s":{"min":9.64,"max":10.0}},{"d":"8","s":{"min":12.57,"max":13.0}}]}"#;

#[test]
fn ai_draft_is_saved_read_back_and_verified() {
    let base = temp_home("round-trip");
    std::env::set_var("CARRE_HOME", &base);
    let state = AppState::new();

    // 1) 模型第一次返回废话、第二次返回表：链路要能自己重试成功
    let vision = FakeVision::new(&["我先说明一下这张图的排版……", TABLE]);
    let mut recognized = ai::recognize_with(&vision, &prepared(), "表格在下半部分").unwrap();
    assert_eq!(vision.calls(), 2, "脏输出应该自动回灌一次");
    assert_eq!(recognized.file.rows.len(), 2);
    assert_eq!(recognized.images, 1);
    assert!(
        recognized.file.key_column().is_some(),
        "识别出来的表必须有主键列，否则存不进、校核也没法定位行"
    );

    // 2) 命令层补留痕（`check_ai_recognize` 做的就是这一步）
    recognized.file.meta.ai = Some(AiTrace {
        model: recognized.model.clone(),
        prompt_version: carre_core::check::CHECK_PROMPT_VERSION.to_string(),
        at: "2026-11-08 11:00".to_string(),
        images: recognized.images,
    });

    // 3) 落盘：第一次不覆盖；重复保存要报「确认覆盖」
    let row = checks::save_check_file(&state, "Q66601", recognized.file, false).unwrap();
    assert!(row.ok);
    assert!(row.file.ends_with(".json"), "{}", row.file);
    assert_eq!(row.rows, 2);

    let draft_again = ai::recognize_with(&vision, &prepared(), "").unwrap().file;
    let err = checks::save_check_file(&state, "Q66601", draft_again, false).unwrap_err();
    assert!(err.starts_with(checks::OVERWRITE_FLAG), "{err}");

    // 4) 读回：`find_for` 必须找得到（这条以前栽在 group_of / key_of 口径不一致上）
    let (path, file) = checks::find_for(&state, "Q66601").expect("保存后必须能查到");
    assert!(path.is_file());
    assert_eq!(file.rows.len(), 2);
    assert!(file.meta.ai.is_some(), "识别留痕要落盘");
    assert_eq!(file.meta.ai.as_ref().unwrap().images, 1);

    // 5) 校核：命中 6 那一行，s 在范围内 → ok；超范围 → bad
    let ok_params = BTreeMap::from([
        ("d".to_string(), "6mm".to_string()),
        ("s".to_string(), "9.8".to_string()),
    ]);
    let result = checks::verify(&state, "Q66601", ok_params);
    assert!(result.found);
    assert_eq!(result.row, "6");
    let verdict = result
        .verified
        .iter()
        .find(|item| item.name == "s")
        .expect("s 应该被校核");
    assert_eq!(verdict.status, "ok", "{:?}", verdict);

    let bad_params = BTreeMap::from([
        ("d".to_string(), "6mm".to_string()),
        ("s".to_string(), "9.0".to_string()),
    ]);
    let result = checks::verify(&state, "Q66601", bad_params);
    let verdict = result
        .verified
        .iter()
        .find(|item| item.name == "s")
        .expect("s 应该被校核");
    assert_eq!(verdict.status, "bad", "{:?}", verdict);

    // 6) 覆盖保存要留历史（AI 改坏了能找回上一版）
    checks::save_check_file(&state, "Q66601", file, true).unwrap();
    let history = checks::checks_dir().join("_history");
    assert!(
        std::fs::read_dir(&history).map(|mut dir| dir.next().is_some()).unwrap_or(false),
        "覆盖前应该留一份历史"
    );
}

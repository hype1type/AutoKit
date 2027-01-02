//! CarRe 核心逻辑（不含界面）。
//!
//! 分层与依赖方向（下层不依赖上层）：
//!
//! ```text
//! constants ← catalog ← parser ← report
//!     ↑                   ↑
//!     ├── storage ────────┤
//!     ├── specs ──────────┘
//!     └── tabular
//! standards（catalog + specs 的只读组合视图）
//! ```
//!
//! 本 crate 无任何 UI 依赖，可被命令行、测试与 gpui 界面共同调用。

// 体积门禁：与 carre-app 一致（阈值在 rust/clippy.toml）。
#![deny(clippy::too_many_lines, clippy::too_many_arguments)]
pub mod attach;
pub mod audit;
pub mod backup;
pub mod block;
pub mod block_group;
pub mod bom;
pub mod catalog;
pub mod catalog_edit;
mod code_book_db;
pub mod codebook_trash;
pub mod check;
pub mod connector;
pub mod connector_code;
pub mod constants;
pub mod db;
pub mod connector_library;
pub mod enhance;
pub mod entry_history;
pub mod export;
mod export_group;
pub mod find;
pub mod harness;
pub mod harness3d;
pub mod harness_code;
pub mod history;
pub mod imaging;
pub mod layout;
pub mod license;
pub mod media;
pub mod page;
pub mod parser;
pub mod record_trash;
pub mod partcode;
pub mod paths;
pub mod pdf;
pub mod pdf_reader;
pub mod platform;
pub mod report;
pub mod reset;
pub mod schema;
pub mod schematic_editor;
pub mod specs;
pub mod standards;
pub mod storage;
mod store;
pub mod symbol_library;
pub mod symbol_library_builtins;
pub mod sync;
pub mod tabular;
pub mod template;
pub mod terminal;
pub mod thread;
pub mod thumb;
pub mod trash;

pub use block::{BlockDef, BlockKind, BlockWidth};
pub use catalog::{get_catalog, Catalog, CatalogEntry};
pub use check::{CheckColumn, CheckFile, CheckMeta};
pub use page::{now_text, Entry, Orphan, Page, PageMeta};
pub use parser::{normalize_code, parse_code, ParseResult};
pub use report::{
    build_record, build_summary, format_records, DupSource, DuplicateInfo, Kind, Record,
};
pub use specs::{attach_to, get_specs, SpecBook, SpecView};
pub use storage::{AppConfig, ConfigManager, HistoryManager, MarkManager, UiState};
pub use template::{ColumnDef, Level, Problem, Starter, TableDef, Template, TemplateMeta};

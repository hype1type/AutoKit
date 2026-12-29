//! 端子代号册的 SQLite 后端（与文件后端共用 `Store` 的对外行为）。

use rusqlite::Connection;

use super::*;
use crate::code_book_db::{self, StoredBook, StoredEntry, KIND_TERMINAL};

fn to_stored(book: &CodeBook) -> (StoredBook, Vec<StoredEntry>) {
    let stored = StoredBook {
        id: book.id.clone(),
        version: book.version,
        name: book.name.clone(),
        source: book.source.clone(),
        note: book.note.clone(),
    };
    let entries = book
        .entries
        .iter()
        .map(|entry| StoredEntry {
            code: entry.code.clone(),
            name: entry.name.clone(),
            group: entry.group.clone(),
            kind: entry.kind.clone(),
            dir: entry.dir.clone(),
            wire: entry.wire,
            note: entry.note.clone(),
            aliases: entry.aliases.clone(),
        })
        .collect();
    (stored, entries)
}

fn from_stored(book: StoredBook, entries: Vec<StoredEntry>) -> CodeBook {
    CodeBook {
        version: book.version,
        id: book.id,
        name: book.name,
        source: book.source,
        note: book.note,
        entries: entries
            .into_iter()
            .map(|entry| CodeEntry {
                code: entry.code,
                name: entry.name,
                aliases: entry.aliases,
                group: entry.group,
                kind: entry.kind,
                dir: entry.dir,
                wire: entry.wire,
                note: entry.note,
            })
            .collect(),
    }
}

pub(super) fn ensure_seeded(store: &Store) -> Result<(), String> {
    if code_book_db::count(KIND_TERMINAL)? > 0 {
        return Ok(());
    }
    for text in [SEED_DIN, SEED_YX] {
        let book: CodeBook =
            serde_json::from_str(text).map_err(|e| format!("内置端子代号表格式不对：{e}"))?;
        store.save(&book)?;
    }
    Ok(())
}

pub(super) fn list_books(store: &Store) -> Result<Vec<BookSummary>, String> {
    ensure_seeded(store)?;
    let current = store.current_id();
    let mut out: Vec<BookSummary> = code_book_db::list(KIND_TERMINAL)?
        .into_iter()
        .map(|meta| {
            let shown = if meta.name.trim().is_empty() {
                meta.id.clone()
            } else {
                meta.name
            };
            BookSummary {
                current: meta.id == current,
                id: meta.id,
                name: shown,
                source: meta.source,
                count: meta.count,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub(super) fn list_books_readonly(store: &Store) -> Result<Vec<BookSummary>, String> {
    let current = store.current_id_readonly();
    let mut out: Vec<BookSummary> = code_book_db::list(KIND_TERMINAL)?
        .into_iter()
        .map(|meta| {
            let shown = if meta.name.trim().is_empty() {
                meta.id.clone()
            } else {
                meta.name
            };
            BookSummary {
                current: meta.id == current,
                id: meta.id,
                name: shown,
                source: meta.source,
                count: meta.count,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub(super) fn load_book(store: &Store, id: &str) -> Result<CodeBook, String> {
    ensure_seeded(store)?;
    let id = sanitize_id(id);
    if id.is_empty() {
        return Err("没给代号表 id".to_string());
    }
    let Some((book, entries)) = code_book_db::load(KIND_TERMINAL, &id)? else {
        return Err(format!("找不到代号表「{id}」"));
    };
    if book.version > BOOK_VERSION {
        return Err(format!(
            "这册代号表是更新版本（{}）存的，当前程序只认到 {BOOK_VERSION}；先升级程序再打开",
            book.version
        ));
    }
    Ok(from_stored(book, entries))
}

pub(super) fn load_book_readonly(_store: &Store, id: &str) -> Result<CodeBook, String> {
    let id = sanitize_id(id);
    if id.is_empty() {
        return Err("没给代号表 id".to_string());
    }
    let Some((book, entries)) = code_book_db::load(KIND_TERMINAL, &id)? else {
        return Err(format!("找不到代号表「{id}」"));
    };
    if book.version > BOOK_VERSION {
        return Err(format!(
            "这册代号表是更新版本（{}）存的，当前程序只认到 {BOOK_VERSION}；先升级程序再打开",
            book.version
        ));
    }
    Ok(from_stored(book, entries))
}

pub(super) fn save_book(book: &CodeBook) -> Result<(), String> {
    let (stored, entries) = to_stored(book);
    code_book_db::save(KIND_TERMINAL, &stored, &entries)
}

pub(super) fn delete_book(store: &Store, id: &str) -> Result<PathBuf, String> {
    let Some((book, entries)) = code_book_db::load(KIND_TERMINAL, id)? else {
        return Err(format!("找不到代号表「{id}」"));
    };
    let snapshot = from_stored(book, entries);
    let dir = store.trash_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("回收目录建不出来：{e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let target = dir.join(format!("{id}-{stamp}.json"));
    let text =
        serde_json::to_string_pretty(&snapshot).map_err(|e| format!("序列化失败：{e}"))?;
    crate::catalog::write_atomic(&target, text.as_bytes())?;
    if !code_book_db::delete(KIND_TERMINAL, id)? {
        return Err(format!("找不到代号表「{id}」"));
    }
    Ok(target)
}

/// 首次升级时把旧目录里的 JSON 册子导进数据库（目录有内容就跳过）。
pub(crate) fn import_legacy(conn: &mut Connection, dir: &Path) -> Result<usize, String> {
    if code_book_db::count_conn(conn, KIND_TERMINAL)? > 0 {
        return Ok(0);
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return Ok(0);
    };
    let mut paths: Vec<PathBuf> = read
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| crate::db::db_err("开始导入端子代号册事务失败", e))?;
    let mut count = 0usize;
    for path in paths {
        let Ok(book) = load_file(&path) else {
            continue;
        };
        let (stored, entries) = to_stored(&book);
        code_book_db::save_no_tx(&tx, KIND_TERMINAL, &stored, &entries)?;
        count += 1;
    }
    tx.commit()
        .map_err(|e| crate::db::db_err("提交端子代号册导入失败", e))?;
    Ok(count)
}
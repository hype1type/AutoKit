//! 导线表的分片存储与历史快照。
//!
//! ```text
//! h-0001/wires/
//! ├── index.json          总数 + 分片清单（给人看、给以后的「不读全量」留位）
//! ├── wires-0001.json     ≤ 500 根
//! ├── wires-0002.json
//! ├── .history/           保存前的整份快照（留最近 10 份）
//! └── .trash/             多余分片 / 过期快照（挪进来，不真删 —— AGENTS §0 第三条）
//! ```
//!
//! **为什么分片**（§7.2）：一条线束上千根导线是常态。全表一个文件时，改一行
//! 也要重写整个文件，写坏就是全部丢；分片之后一次只动一片（≤500 行）。
//!
//! **读的时候永远扫目录，不信 index.json**。索引和图省一次目录列举，
//! 但它和分片是两次写，中间崩溃就会指错片 —— 那时候丢的是数据。
//! 扫目录的代价是几次 `read_dir`，换「索引坏了也不丢数据」，值。
//!
//! 历史快照**整份存，不存 diff**：分片总共才几百 KB，完整快照简单、
//! 回放不会对不上。它解决的是「存完才发现改错了」——界面上那层撤销
//! （`useWireTable`）只活在当前会话里，关掉就没了。

use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// 每片最多多少行（§7.3）。
pub const WIRE_SHARD_ROWS: usize = 500;

/// 历史快照保留份数。
pub const WIRE_HISTORY_KEEP: usize = 10;

fn shard_name(index: usize) -> String {
    format!("wires-{index:04}.json")
}

/// 是不是分片文件名（`wires-0001.json`）—— 别把 index.json / 别的文件读进来。
fn is_shard(name: &str) -> bool {
    name.starts_with("wires-")
        && name.ends_with(".json")
        && name.len() == "wires-0001.json".len()
        && name["wires-".len()..name.len() - ".json".len()]
            .chars()
            .all(|c| c.is_ascii_digit())
}

impl Harness {
    fn wires_dir(&self) -> PathBuf {
        self.dir().join("wires")
    }

    fn history_dir(&self) -> PathBuf {
        self.wires_dir().join(".history")
    }

    fn wires_trash(&self) -> PathBuf {
        self.wires_dir().join(".trash")
    }

    /// 读全表：数据库模式直接查表；文件模式（测试 / 导入）按分片序号拼起来。
    pub fn load_wires(&self) -> Vec<Wire> {
        if self.db_backed {
            return db::load_wires_by_id(&self.id).unwrap_or_default();
        }
        let Ok(entries) = std::fs::read_dir(self.wires_dir()) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(is_shard)
            })
            .collect();
        files.sort();

        let mut out = Vec::new();
        for path in files {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(doc) = serde_json::from_str::<Value>(&text) else {
                // 一片坏了不该让整条线束打不开：跳过它，其余照读
                continue;
            };
            out.extend(list_at(&doc, "导线").iter().filter_map(Wire::from_json));
        }
        out
    }

    /// 存全表。
    ///
    /// 返回 `true` 表示真的写了盘；`false` = 内容和盘上一样，什么都没动
    /// （避免「点一下保存就多一份历史快照」）。
    pub fn save_wires(&self, wires: &[Wire]) -> Result<bool, String> {
        let before = self.load_wires();
        if before == wires {
            return Ok(false);
        }

        if self.db_backed {
            // 历史快照仍写在线束目录下；主数据写 SQLite。
            if !before.is_empty() {
                self.snapshot_wires(&before)?;
            }
            db::save_wires(&self.id, wires)?;
            return Ok(true);
        }

        let dir = self.wires_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("导线目录建不出来：{e}"))?;

        // 先留快照，再覆盖 —— 顺序不能反，写坏了就没得回了
        if !before.is_empty() {
            self.snapshot_wires(&before)?;
        }

        let chunks: Vec<&[Wire]> = if wires.is_empty() {
            Vec::new()
        } else {
            wires.chunks(WIRE_SHARD_ROWS).collect()
        };
        for (index, chunk) in chunks.iter().enumerate() {
            let doc = serde_json::json!({
                "导线": chunk.iter().map(Wire::to_json).collect::<Vec<_>>(),
            });
            let text =
                serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化导线失败：{e}"))?;
            crate::catalog::write_atomic(&dir.join(shard_name(index + 1)), text.as_bytes())?;
        }

        // 行数变少之后多出来的分片：**挪进 .trash**，不 remove_file
        self.move_surplus_shards(chunks.len())?;

        let index = serde_json::json!({
            "总数": wires.len(),
            "分片行数": WIRE_SHARD_ROWS,
            "分片": (0..chunks.len())
                .map(|index| serde_json::json!({
                    "文件": shard_name(index + 1),
                    "行数": chunks[index].len(),
                }))
                .collect::<Vec<_>>(),
        });
        let text =
            serde_json::to_string_pretty(&index).map_err(|e| format!("序列化导线索引失败：{e}"))?;
        crate::catalog::write_atomic(&dir.join("index.json"), text.as_bytes())?;
        Ok(true)
    }

    /// 把序号大于 `keep` 的分片挪进 `.trash/`。
    fn move_surplus_shards(&self, keep: usize) -> Result<(), String> {
        let Ok(entries) = std::fs::read_dir(self.wires_dir()) else {
            return Ok(());
        };
        let mut surplus: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                    return false;
                };
                if !is_shard(name) {
                    return false;
                }
                let digits = &name["wires-".len()..name.len() - ".json".len()];
                digits.parse::<usize>().is_ok_and(|index| index > keep)
            })
            .collect();
        surplus.sort();
        for path in surplus {
            self.trash_file(&path)?;
        }
        Ok(())
    }

    /// 挪一个文件进 `wires/.trash/`（加时间戳，避免撞名）。
    fn trash_file(&self, path: &std::path::Path) -> Result<(), String> {
        let trash = self.wires_trash();
        std::fs::create_dir_all(&trash).map_err(|e| format!("导线回收目录建不出来：{e}"))?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file.json");
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
        let target = trash.join(format!("{stamp}-{name}"));
        std::fs::rename(path, &target).map_err(|e| format!("挪进导线回收目录失败：{e}"))
    }

    /// 存一份历史快照，并只留最近 [`WIRE_HISTORY_KEEP`] 份。
    fn snapshot_wires(&self, wires: &[Wire]) -> Result<(), String> {
        let dir = self.history_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("导线历史目录建不出来：{e}"))?;
        let now = chrono::Local::now();
        let base = now.format("%Y%m%d-%H%M%S%.3f").to_string();
        // 同一毫秒内连续保存会撞名，必须加后缀；否则后一份会覆盖前一份，历史份数变少。
        let mut stamp = base.clone();
        let mut suffix = 2;
        while dir.join(format!("{stamp}.json")).exists() {
            // 用 `_` 而不是 `-`：文件按名字排序时 `_` 排在 `.` 后面，同一毫秒的
            // 后续快照才会被认为更新，不会把最新一份排到中间。
            stamp = format!("{base}_{suffix:02}");
            suffix += 1;
        }
        let doc = serde_json::json!({
            "时间": now.format("%Y-%m-%d %H:%M:%S").to_string(),
            "线束": self.id,
            "导线": wires.iter().map(Wire::to_json).collect::<Vec<_>>(),
        });
        let text =
            serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化导线快照失败：{e}"))?;
        crate::catalog::write_atomic(&dir.join(format!("{stamp}.json")), text.as_bytes())?;
        self.prune_history()
    }

    /// 只留最近若干份快照；多出来的挪进 `.trash/`（不真删）。
    fn prune_history(&self) -> Result<(), String> {
        let Ok(entries) = std::fs::read_dir(self.history_dir()) else {
            return Ok(());
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        files.sort();
        if files.len() <= WIRE_HISTORY_KEEP {
            return Ok(());
        }
        let cut = files.len() - WIRE_HISTORY_KEEP;
        for path in files.into_iter().take(cut) {
            self.trash_file(&path)?;
        }
        Ok(())
    }

    /// 历史快照清单，**新的在前**（界面直接照着排）。
    pub fn wire_history(&self) -> Vec<WireSnapshot> {
        let Ok(entries) = std::fs::read_dir(self.history_dir()) else {
            return Vec::new();
        };
        let mut out: Vec<WireSnapshot> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| {
                let stamp = path.file_stem()?.to_str()?.to_string();
                let text = std::fs::read_to_string(&path).ok()?;
                let doc = serde_json::from_str::<Value>(&text).ok()?;
                Some(WireSnapshot {
                    at: text_at(&doc, "时间"),
                    stamp,
                    wires: list_at(&doc, "导线")
                        .iter()
                        .filter_map(Wire::from_json)
                        .collect(),
                })
            })
            .collect();
        out.sort_by(|a, b| b.stamp.cmp(&a.stamp));
        out
    }

    /// 取一份快照的内容。找不到就报错（界面传的是清单里的时间戳，不该找不到）。
    pub fn snapshot(&self, stamp: &str) -> Result<Vec<Wire>, String> {
        let path = self.history_dir().join(format!("{stamp}.json"));
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("找不到这份历史（{stamp}）：{e}"))?;
        let doc = serde_json::from_str::<Value>(&text)
            .map_err(|e| format!("历史文件坏了（{stamp}）：{e}"))?;
        Ok(list_at(&doc, "导线")
            .iter()
            .filter_map(Wire::from_json)
            .collect())
    }
}

//! 整束版本快照：把「一条线束」的 meta + 孔位 + 导线整份存下来。
//!
//! ```text
//! h-0001/.history/
//! ├── 20261216-142031.125.json   一次保存前的完整状态
//! ├── 20261216-143842.011.json
//! └── .trash/                    超过保留份数的旧快照（挪进来，不真删）
//! ```
//!
//! **和导线级历史（`wires/.history/`）不是一回事**：那个只回答「导线表改错了」，
//! 整束快照还要接住接插件、孔位、走向、线组、并接点 —— 删一个接插件再存导线，
//! 只恢复导线是救不回来的。整束快照存在线束目录下，和线束一起进回收站。
//!
//! 快照**整份存，不存 diff**（和导线历史同一个理由）：一条线束通常几十 KB 到
//! 几百 KB，回放不会对不上；对比是读两份快照现算，不靠历史文件里预先算好的差异。

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

use super::*;

/// 整束历史保留份数。比导线历史（10）多一倍：整束快照覆盖的是全部数据，
/// 一次大改往往连着几次保存，翻旧版本时更容易需要再往前看一点。
pub const HARNESS_HISTORY_KEEP: usize = 20;

const SNAPSHOT_FORMAT: u32 = 1;

/// 一份整束快照（内存表示）。`stamp` 为空表示「当前内容」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessVersion {
    pub stamp: String,
    pub at: String,
    pub meta: Harness,
    pub pins: Vec<PinSet>,
    pub wires: Vec<Wire>,
}

/// 版本清单里的一行 / 对比两端的摘要。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessVersionInfo {
    pub stamp: String,
    pub at: String,
    pub code: String,
    pub name: String,
    pub connectors: usize,
    pub pins: usize,
    pub wires: usize,
    pub nodes: usize,
    pub segments: usize,
}

impl HarnessVersionInfo {
    pub fn of(version: &HarnessVersion) -> Self {
        let pins: usize = version
            .pins
            .iter()
            .flat_map(|set| set.configs.values())
            .map(Vec::len)
            .sum();
        Self {
            stamp: version.stamp.clone(),
            at: version.at.clone(),
            code: version.meta.code.clone(),
            name: version.meta.name.clone(),
            connectors: version.meta.connectors.len(),
            pins,
            wires: version.wires.len(),
            nodes: version.meta.nodes.len(),
            segments: version.meta.segments.len(),
        }
    }
}

/// 历史弹窗打开时要的全部：当前摘要 + 历史清单（新的在前）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessHistory {
    pub current: HarnessVersionInfo,
    pub entries: Vec<HarnessVersionInfo>,
}

impl Harness {
    fn version_dir(&self) -> PathBuf {
        self.dir().join(".history")
    }

    fn version_trash(&self) -> PathBuf {
        self.version_dir().join(".trash")
    }

    /// 当前内容的稳定指纹（FNV-1a 64 位）：给 MCP 变更计划判断「预览后数据有没有被改过」，
    /// 也用于撤销前确认当前状态正是某次变更写完后的样子。包含 meta + 孔位 + 导线。
    pub fn content_fingerprint(&self) -> String {
        fingerprint_version(&self.current_version())
    }

    /// 用内存中的孔位 / 导线计算指纹，口径与 [`Self::content_fingerprint`] 完全一致。
    ///
    /// MCP 的受控写入要在「不落盘」的预览阶段算写入后的指纹：把改完的 meta + 孔位 +
    /// 导线交给这里，提交时再和磁盘重读后的指纹比对。
    pub fn fingerprint_with(&self, pins: &[PinSet], wires: &[Wire]) -> String {
        let mut meta = self.clone();
        meta.path = None;
        let pins: Vec<PinSet> = pins
            .iter()
            .filter(|set| !set.configs.is_empty())
            .cloned()
            .collect();
        let version = HarnessVersion {
            stamp: String::new(),
            at: String::new(),
            meta,
            pins,
            wires: wires.to_vec(),
        };
        fingerprint_version(&version)
    }

    /// 当前磁盘状态（不落盘，只读出来做快照或对比）。
    pub fn current_version(&self) -> HarnessVersion {
        let pins: Vec<PinSet> = self
            .connectors
            .iter()
            .map(|connector| self.load_pins(&connector.id))
            .filter(|set| !set.configs.is_empty())
            .collect();
        let mut meta = self.clone();
        // 快照内容不依赖目录：对比两个不同目录里的数据时 path 不该参与。
        meta.path = None;
        HarnessVersion {
            stamp: String::new(),
            at: String::new(),
            meta,
            pins,
            wires: self.load_wires(),
        }
    }

    /// 只在内容确实变了的时候写一份「改之前」的快照，返回时间戳。
    ///
    /// 判断「和最近一份快照相同」是为了让「点开看一眼再点保存」不制造一串
    /// 一模一样的版本；真正改过才留痕。
    pub fn snapshot_before_change(&self) -> Result<Option<String>, String> {
        self.snapshot_before_change_keep(&[])
    }

    /// 写快照并淘汰旧版本；`keep` 里的 stamp 这轮不淘汰（恢复时别把正要恢复的那份裁掉）。
    fn snapshot_before_change_keep(&self, keep: &[&str]) -> Result<Option<String>, String> {
        let current = self.current_version();
        let latest = self.latest_version()?;
        if latest
            .as_ref()
            .is_some_and(|version| content_value(version) == content_value(&current))
        {
            return Ok(None);
        }

        let dir = self.version_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("版本历史目录建不出来：{e}"))?;
        let now = chrono::Local::now();
        let base = now.format("%Y%m%d-%H%M%S%.3f").to_string();
        let mut stamp = base.clone();
        let mut suffix = 2;
        while dir.join(format!("{stamp}.json")).exists() {
            stamp = format!("{base}-{suffix}");
            suffix += 1;
        }
        let mut stored = current;
        stored.stamp = stamp.clone();
        stored.at = now.format("%Y-%m-%d %H:%M:%S").to_string();
        let doc = version_doc(&stored);
        let text =
            serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化整束快照失败：{e}"))?;
        crate::catalog::write_atomic(&dir.join(format!("{stamp}.json")), text.as_bytes())?;
        self.prune_versions(keep)?;
        Ok(Some(stamp))
    }

    fn version_files(&self) -> Vec<(String, PathBuf)> {
        let Ok(entries) = std::fs::read_dir(self.version_dir()) else {
            return Vec::new();
        };
        let mut files: Vec<(String, PathBuf)> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| {
                let stem = path.file_stem()?.to_str()?.to_string();
                Some((stem, path))
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        files
    }

    fn read_version_file(
        &self,
        stamp: &str,
        path: &std::path::Path,
    ) -> Result<HarnessVersion, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("读不到整束快照 {stamp}：{e}"))?;
        let doc: Value =
            serde_json::from_str(&text).map_err(|e| format!("整束快照 {stamp} 坏了：{e}"))?;
        let content = doc
            .get("内容")
            .ok_or_else(|| format!("整束快照 {stamp} 缺少「内容」"))?;
        let meta_value = content
            .get("meta")
            .ok_or_else(|| format!("整束快照 {stamp} 缺少 meta"))?;
        let meta = Harness::from_meta_json(meta_value, None, &self.id)?;
        let pins = list_at(content, "孔位")
            .iter()
            .map(PinSet::from_json)
            .filter(|set| !set.configs.is_empty())
            .collect();
        let wires = list_at(content, "导线")
            .iter()
            .filter_map(Wire::from_json)
            .collect();
        Ok(HarnessVersion {
            stamp: stamp.to_string(),
            at: text_at(&doc, "时间"),
            meta,
            pins,
            wires,
        })
    }

    fn latest_version(&self) -> Result<Option<HarnessVersion>, String> {
        let Some((stamp, path)) = self.version_files().last().cloned() else {
            return Ok(None);
        };
        self.read_version_file(&stamp, &path).map(Some)
    }

    /// 全部历史快照（旧的在前，内部用）。坏文件跳过，不让一份坏快照挡住整页。
    fn all_versions(&self) -> Vec<HarnessVersion> {
        self.version_files()
            .into_iter()
            .filter_map(|(stamp, path)| self.read_version_file(&stamp, &path).ok())
            .collect()
    }

    /// 历史弹窗要的清单：当前摘要 + 新到旧的历史快照摘要。
    pub fn harness_history(&self) -> HarnessHistory {
        let current = HarnessVersionInfo::of(&self.current_version());
        let mut entries: Vec<HarnessVersionInfo> = self
            .all_versions()
            .iter()
            .map(HarnessVersionInfo::of)
            .collect();
        entries.sort_by(|a, b| b.stamp.cmp(&a.stamp));
        HarnessHistory { current, entries }
    }

    /// 只留最近 [`HARNESS_HISTORY_KEEP`] 份；多出来的挪进 `.history/.trash/`。
    /// `keep` 里的 stamp 跳过（恢复时保留目标版本，改淘汰次旧的）。
    fn prune_versions(&self, keep: &[&str]) -> Result<(), String> {
        let files = self.version_files();
        let mut remove = files.len().saturating_sub(HARNESS_HISTORY_KEEP);
        if remove == 0 {
            return Ok(());
        }
        let trash = self.version_trash();
        std::fs::create_dir_all(&trash).map_err(|e| format!("版本回收目录建不出来：{e}"))?;
        for (stamp, path) in files {
            if remove == 0 {
                break;
            }
            if keep.contains(&stamp.as_str()) {
                continue;
            }
            let target = trash.join(format!("{stamp}.json"));
            std::fs::rename(&path, &target)
                .map_err(|e| format!("旧版本挪进版本回收目录失败：{e}"))?;
            remove -= 1;
        }
        Ok(())
    }

    /// 取一份历史快照；stamp 只允许文件名安全字符（界面传的是清单里的值，这里仍挡一道）。
    pub fn harness_version(&self, stamp: &str) -> Result<HarnessVersion, String> {
        let stamp = stamp.trim();
        if stamp.is_empty()
            || !stamp
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')
        {
            return Err(format!("版本号不合法：{stamp}"));
        }
        let path = self.version_dir().join(format!("{stamp}.json"));
        if !path.is_file() {
            return Err(format!("找不到这份整束历史版本（{stamp}）"));
        }
        self.read_version_file(stamp, &path)
    }

    /// 恢复到一份整束快照。**恢复前先把当前状态存成新快照**，恢复错了还能回去。
    ///
    /// 返回恢复后的线束（带目录），调用方用它刷新项目清单与界面。
    pub fn restore_harness_version(&self, stamp: &str) -> Result<Harness, String> {
        let target = self.harness_version(stamp)?;
        // 恢复前留当前快照；如果目标正好是最旧那份，别在淘汰时把它裁掉。
        self.snapshot_before_change_keep(&[stamp.trim()])?;

        let db_mode = self.db_backed;
        let mut next = target.meta;
        next.id = self.id.clone();
        next.db_backed = db_mode;
        next.place_at(self.dir());
        next.save()?;
        if db_mode {
            db::clear_pins(&self.id)?;
        }
        for set in &target.pins {
            next.save_pins(set)?;
        }
        if !db_mode {
            self.move_stale_pins(&target.pins, stamp)?;
        }
        next.save_wires(&target.wires)?;
        Ok(next)
    }

    /// 恢复后快照里没有的接插件孔位文件：挪进 `pins/.trash/`，不直接删。
    fn move_stale_pins(&self, keep: &[PinSet], stamp: &str) -> Result<(), String> {
        let dir = self.dir().join("pins");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Ok(());
        };
        let alive: Vec<&str> = keep.iter().map(|set| set.connector.as_str()).collect();
        let trash = dir.join(".trash");
        let mut moved_to_trash = false;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if alive.contains(&stem) {
                continue;
            }
            if !moved_to_trash {
                std::fs::create_dir_all(&trash)
                    .map_err(|e| format!("孔位回收目录建不出来：{e}"))?;
                moved_to_trash = true;
            }
            let target = trash.join(format!("{stamp}-{stem}.json"));
            std::fs::rename(&path, &target)
                .map_err(|e| format!("旧孔位文件挪进回收目录失败：{e}"))?;
        }
        Ok(())
    }
}

fn fingerprint_version(version: &HarnessVersion) -> String {
    let value = content_value(version);
    let bytes = serde_json::to_vec(&value).unwrap_or_default();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// 快照落盘文件的内容：`内容` 就是整束数据本体，和界面/时间无关的字段放在外面。
fn version_doc(version: &HarnessVersion) -> Value {
    serde_json::json!({
        "格式": SNAPSHOT_FORMAT,
        "时间": version.at,
        "线束": version.meta.id,
        "内容": content_value(version),
    })
}

/// 只含数据本体的规范 JSON，用来判断「现在和最近一份快照是不是同一个状态」。
fn content_value(version: &HarnessVersion) -> Value {
    serde_json::json!({
        "meta": version.meta.meta_json(),
        "孔位": version.pins.iter().map(PinSet::to_json).collect::<Vec<_>>(),
        "导线": version.wires.iter().map(Wire::to_json).collect::<Vec<_>>(),
    })
}

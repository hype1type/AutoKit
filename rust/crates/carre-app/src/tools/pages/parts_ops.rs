//! `CarreApp` 里「parts_ops」这一块（从 pages.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 点进「标准件」块的搜索框：记下是哪个块，按当前词算候选。
    pub fn page_parts_focus(&mut self, index: usize, cx: &mut Context<Self>) {
        self.page_tool.parts_index = Some(index);
        self.page_parts_refresh(cx);
        cx.notify();
    }

    /// 按搜索词重算候选：**前缀优先**（输 Q3 先出 Q3xx），其次名称命中，最多 30 条。
    pub fn page_parts_refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.page_tool.parts_search.text.trim().to_uppercase();
        let mut hits: Vec<String> = Vec::new();
        if !query.is_empty() {
            let mut by_name: Vec<String> = Vec::new();
            for (code, entry) in self.catalog.entries.iter() {
                if code.starts_with(&query) {
                    hits.push(code.clone());
                } else if entry.name.to_uppercase().contains(&query) {
                    by_name.push(code.clone());
                }
                if hits.len() >= 30 {
                    break;
                }
            }
            for code in by_name {
                if hits.len() >= 30 {
                    break;
                }
                if !hits.contains(&code) {
                    hits.push(code);
                }
            }
        }
        self.page_tool.parts_hits = hits;
        cx.notify();
    }

    /// 右边正在看哪一件（型号）。螺纹区的件名 / 公称直径跟着换（用户改过就不动）。
    pub fn page_parts_pick(&mut self, model: &str, cx: &mut Context<Self>) {
        self.page_tool.parts_pick = Some(model.trim().to_string());
        self.page_thread_sync_noun(model);
        self.page_thread_sync_dia(model);
        cx.notify();
    }

    /// 把一个型号（或一整行 `型号<Tab>名称`）加进这个块。
    ///
    /// 名称留空就用目录里的产品名称 —— 存的时候不带名字，目录改了跟着变；
    /// 螺纹生成的名字才会真的写进这一行。
    pub fn page_parts_add(&mut self, index: usize, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let (model, name) = parts::split_part_line(text);
        let model = carre_core::parser::normalize_code(&model);
        if model.is_empty() {
            return;
        }
        let line = parts::join_part_line(&model, &name);
        let mut added = false;
        if let Some(draft) = self.page_tool.draft.as_mut() {
            if let Some(editor) = draft.blocks.get_mut(index) {
                let exists = editor
                    .text
                    .lines()
                    .any(|seen| parts::split_part_line(seen).0.eq_ignore_ascii_case(&model));
                if !exists {
                    let current = editor.text.trim_end().to_string();
                    let joined = if current.is_empty() {
                        line.clone()
                    } else {
                        format!("{current}\n{line}")
                    };
                    editor.set_text(&joined);
                    added = true;
                } else {
                    // 已经在列表里：把名字更新掉（螺纹改名后重新加一次就能覆盖）
                    let mut lines: Vec<String> = editor
                        .text
                        .lines()
                        .map(|seen| seen.trim().to_string())
                        .filter(|seen| !seen.is_empty())
                        .collect();
                    for seen in lines.iter_mut() {
                        if parts::split_part_line(seen).0.eq_ignore_ascii_case(&model) {
                            *seen = line.clone();
                        }
                    }
                    editor.set_text(&lines.join("\n"));
                    added = true;
                }
            }
        }
        let count = self.parts_line_count(index);
        self.page_tool.parts_pick = Some(model.clone());
        self.page_thread_sync_noun(&model);
        self.page_thread_sync_dia(&model);
        self.page_tool.parts_search.clear();
        self.page_tool.parts_hits.clear();
        self.set_status(if added {
            format!("已加入 {model}（这一条共 {count} 个）")
        } else {
            format!("{model} 加不进去：这一条现在没有草稿")
        });
        cx.notify();
    }

    /// 块里有几行（状态栏用）。
    pub(crate) fn parts_line_count(&self, index: usize) -> usize {
        self.page_tool
            .draft
            .as_ref()
            .and_then(|draft| draft.blocks.get(index))
            .map(|editor| editor.text.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0)
    }

    /// 从块里去掉一个型号（按型号比，不管它带不带名字）。
    pub fn page_parts_remove(&mut self, index: usize, model: &str, cx: &mut Context<Self>) {
        let model = model.trim();
        if let Some(draft) = self.page_tool.draft.as_mut() {
            if let Some(editor) = draft.blocks.get_mut(index) {
                let kept: Vec<String> = editor
                    .text
                    .lines()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .filter(|line| !parts::split_part_line(line).0.eq_ignore_ascii_case(model))
                    .collect();
                editor.set_text(&kept.join("\n"));
            }
        }
        if self
            .page_tool
            .parts_pick
            .as_deref()
            .map(|pick| pick.eq_ignore_ascii_case(model))
            .unwrap_or(false)
        {
            self.page_tool.parts_pick = None;
        }
        self.set_status(format!("已移出 {model}"));
        cx.notify();
    }

    /// 「粘贴选型…」：把剪贴板里的选型文本按行解析，批量加进来。
    ///
    /// 选型夹复制出来是 `型号<Tab>名称`（或 `型号 名称`），粘进来一次能加一批；
    /// 已经在列表里的按型号去重。
    pub fn page_parts_paste(&mut self, index: usize, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        let parsed = parts::parse_parts_text(&text);
        if parsed.is_empty() {
            self.set_status("剪贴板里没认出标准件型号（要有字母开头的编号，如 Q3241016TF61）");
            cx.notify();
            return;
        }
        let before = self.parts_line_count(index);
        for (model, name) in &parsed {
            let line = parts::join_part_line(model, name);
            self.page_parts_add(index, &line, cx);
        }
        let after = self.parts_line_count(index);
        let added = after.saturating_sub(before);
        if let Some((last, _)) = parsed.last() {
            self.page_tool.parts_pick = Some(last.clone());
        }
        self.set_status(format!(
            "粘贴解析：认出 {} 条，新加 {} 条{}",
            parsed.len(),
            added,
            if parsed.len() > added {
                format!("（{} 条已经在列表里）", parsed.len() - added)
            } else {
                String::new()
            }
        ));
        cx.notify();
    }

    /// 把螺纹生成的名称写到某一行上（型号不变，只换名字）。
    pub fn page_parts_apply_name(&mut self, model: &str, name: &str, cx: &mut Context<Self>) {
        let model = model.trim();
        let name = name.trim();
        if name.is_empty() {
            self.set_status("螺纹名称是空的：输一个公称直径");
            cx.notify();
            return;
        }
        let mut done = false;
        if let Some(draft) = self.page_tool.draft.as_mut() {
            for editor in draft.blocks.iter_mut() {
                let mut lines: Vec<String> = editor
                    .text
                    .lines()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .collect();
                let hit = lines
                    .iter()
                    .position(|line| parts::split_part_line(line).0.eq_ignore_ascii_case(model));
                if let Some(at) = hit {
                    lines[at] = parts::join_part_line(model, name);
                    editor.set_text(&lines.join("\n"));
                    done = true;
                    break;
                }
            }
        }
        if done {
            self.set_status(format!("{model} 的名称改成「{name}」（记得保存）"));
        } else {
            self.set_status(format!("列表里没有 {model}，先把它加进来"));
        }
        cx.notify();
    }

    /// 螺纹区点一个螺距。
    pub fn page_thread_set_pitch(&mut self, pitch: &str, cx: &mut Context<Self>) {
        self.page_tool.thread_pitch = pitch.trim().to_string();
        cx.notify();
    }

    /// 进编辑态时，把螺纹区按「这一条最后一个标准件」填好。
    pub fn page_thread_seed(&mut self, template: &carre_core::template::Template, entry: &Entry) {
        let mut last: Option<String> = None;
        for block in template.blocks.iter() {
            if block.kind != carre_core::block::BlockKind::Parts {
                continue;
            }
            for line in carre_core::block::as_texts(entry.value(&block.key)) {
                for line in line.lines() {
                    let (model, _) = parts::split_part_line(line);
                    if !model.is_empty() {
                        last = Some(model);
                    }
                }
            }
        }
        if let Some(model) = last {
            self.page_tool.parts_pick = Some(model.clone());
            // 先清掉「上次自动填过的件名」，否则同步会被当成「用户改过」
            self.page_tool.thread_noun.clear();
            self.page_tool.thread_last_name.clear();
            // 直径同理：换条目就当没填过，按这一条的最后一个件重新解析
            self.page_tool.thread_dia_model.clear();
            self.page_tool.thread_dia_auto.clear();
            self.page_thread_sync_noun(&model);
            self.page_thread_sync_dia(&model);
        }
    }

    /// 换了一件（点列表里另一行）时，螺纹区的件名跟着换成它的产品名称。
    ///
    /// 只换「没被手工改过」的那种情况：件名还等于上一件的名称时才跟着变，
    /// 否则会把用户刚打的字冲掉。
    pub fn page_thread_sync_noun(&mut self, model: &str) {
        let code = parts::catalog_code_of(&self.catalog, model);
        let Some(entry) = self.catalog.get(&code) else {
            return;
        };
        let current = self.page_tool.thread_noun.text.trim().to_string();
        if current.is_empty() || current == self.page_tool.thread_last_name {
            self.page_tool.thread_noun.set_text(&entry.name);
            self.page_tool.thread_last_name = entry.name.clone();
        }
    }

    /// 换了一件时，公称直径按型号重新解析（`Q3240510…` → `M5`）。
    ///
    /// 手动填写的唯一用途是**纠错**：只要这一格还是「上次自动填的那个值」，
    /// 换件就跟着换；用户改过（值 ≠ 自动值）就保留，直到换到另一个件为止。
    ///
    /// 返回值给渲染用：`Some(true)` = 当前值是人改过的（纠错），`Some(false)`
    /// = 还是解析值，`None` = 这个型号看不出直径（格子留给用户自己填）。
    pub fn page_thread_sync_dia(&mut self, model: &str) -> Option<bool> {
        let auto = parts::auto_diameter(&self.catalog, model.trim());
        apply_auto_dia(&mut self.page_tool, model, auto)
    }
}

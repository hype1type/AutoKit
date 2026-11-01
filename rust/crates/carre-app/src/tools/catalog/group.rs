//! `CarreApp` 上属于「group」这一块的方法（从 catalog.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆四千行。

use super::*;

impl CarreApp {
    pub fn toggle_group_mode(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.group_mode = !self.catalog_tool.group_mode;
        if !self.catalog_tool.group_mode {
            self.catalog_tool.group_pick.clear();
            self.set_status("已退出分组");
        } else {
            self.set_status("分组：点编号勾选，再「并成一组」/「各自独立」；完成后再点一次退出");
        }
        cx.notify();
    }

    pub fn toggle_group_pick(&mut self, code: String, cx: &mut Context<Self>) {
        if !self.catalog_tool.group_pick.remove(&code) {
            self.catalog_tool.group_pick.insert(code);
        }
        cx.notify();
    }

    /// 把勾中的编号并成同一个组（可以跨页、跨标准）。
    pub fn merge_picked_group(&mut self, cx: &mut Context<Self>) {
        let picked: Vec<String> = self.catalog_tool.group_pick.iter().cloned().collect();
        if picked.len() < 2 {
            self.set_status("至少要勾 2 个编号才能并组");
            cx.notify();
            return;
        }
        let key = self.catalog.merge_into_new_group(&picked);
        self.after_group_change(format!("已并成一组 {key}（{} 个编号）", picked.len()), cx);
    }

    /// 勾中的编号各自单独一组（把一组拆开）。
    pub fn split_picked_group(&mut self, cx: &mut Context<Self>) {
        let picked: Vec<String> = self.catalog_tool.group_pick.iter().cloned().collect();
        if picked.is_empty() {
            self.set_status("先勾几个编号");
            cx.notify();
            return;
        }
        self.catalog.split_into_singletons(&picked);
        self.after_group_change(format!("已拆开 {} 个编号，各自一组", picked.len()), cx);
    }

    /// 恢复自动（按页次）分组，并删掉这些编号的手动覆盖。
    pub fn reset_picked_group(&mut self, cx: &mut Context<Self>) {
        let picked: Vec<String> = self.catalog_tool.group_pick.iter().cloned().collect();
        if picked.is_empty() {
            self.set_status("先勾几个编号");
            cx.notify();
            return;
        }
        self.catalog.clear_group_override(&picked);
        self.after_group_change(format!("已恢复自动分组（{} 个编号）", picked.len()), cx);
    }

    /// 把当前编号指定成「整组共用」的来源（三张图 + 表），再点一次取消。
    ///
    /// 这是「借用」的可控开关：挂图 / 裁图时会自动指过来，这里能反悔。
    /// 指定之后组里其它编号读的就是这一份，自己存的副本不再压在上面。
    pub fn share_group_with_active(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.catalog_tool.active_code.clone() else {
            self.set_status("先选一个编号");
            cx.notify();
            return;
        };
        let shares = self.catalog.shares_of(&code);
        let already_mine = !shares.is_empty() && shares.values().all(|src| src == &code);
        let note = if already_mine {
            self.catalog.clear_group_share(&code, None);
            "已取消：组内各自用自己那份（挂图仍会自动指定）".to_string()
        } else {
            for purpose in [SLOT_PART, SLOT_TECH, SLOT_SPEC, standards::SHARE_TABLE] {
                self.catalog.set_group_share(&code, purpose);
            }
            format!("整组从现在起都用 {code} 的图与表")
        };
        match self.catalog.save_groups() {
            Ok(()) => self.set_status(format!("{note}（已写入 page_groups.json）")),
            Err(err) => self.set_status(format!("{note}；但写文件失败：{err}")),
        }
        self.catalog_tool.coverage_cache = None;
        self.rebuild_row_items();
        self.catalog_select(&code, cx);
        cx.notify();
    }

    /// 分组改完：落盘 + 刷新借用关系。
    pub(crate) fn after_group_change(&mut self, note: String, cx: &mut Context<Self>) {
        match self.catalog.save_groups() {
            Ok(()) => self.set_status(format!("{note}，已写入 carre/data/page_groups.json")),
            Err(err) => self.set_status(format!("{note}；但写文件失败：{err}")),
        }
        self.catalog_tool.group_pick.clear();
        self.catalog_tool.coverage_cache = None;
        let active = self.catalog_tool.active_code.clone();
        if let Some(code) = active {
            self.catalog_select(&code, cx);
        }
        cx.notify();
    }

    /// 组内去重：把「内容完全一样」的多余副本挪进回收站，让组员真的去借共用那份。
    ///
    /// 同页扫描件在导入时被按编号各复制了一份（Q126 / Q127 / Q127B 三张 421006 字节
    /// 一模一样的「规格」图），看起来「借用了，可数据文件夹还在」。这里只清
    /// **逐字节相同**的副本 —— 内容不同的（同一页的不同区域）一张都不动。
    pub fn plan_group_dedupe(&mut self, code: &str, cx: &mut Context<Self>) {
        let members = standards::group_members_of(&self.catalog, code);
        let mut items: Vec<DedupeItem> = Vec::new();
        for slot in [SLOT_PART, SLOT_TECH, SLOT_SPEC] {
            // 这一槽位组里用谁那一份：有显式指定就听指定的，
            // 否则按组内顺序（短编号在前）取第一个真的挂了这张图的。
            let own_of = |this: &Self, member: &String| {
                this.specs
                    .get(member)
                    .and_then(|part| part_image_path(part, slot, Some(member)))
            };
            // 这一槽位先留谁：有显式共用就留它那一份，否则按组内顺序留第一个真挂了的。
            let explicit = self
                .catalog
                .group_share(code, slot)
                .filter(|src| members.contains(src))
                .cloned();
            let first_kept = explicit
                .filter(|src| own_of(self, src).is_some())
                .or_else(|| {
                    members
                        .iter()
                        .find(|member| own_of(self, member).is_some())
                        .cloned()
                });
            let Some(first_kept) = first_kept else {
                continue; // 这一槽位组里一张图都没有
            };
            // 「留着的那几份」：内容互不相同，才各自留一份。
            // 后来者只要和其中**任何一份**逐字节相同，就是多余副本 —— 这样
            // 「共用那份已经被裁剪换掉了」的情况下，组员之间互为副本的也能清掉。
            let mut kept: Vec<(String, std::path::PathBuf)> = Vec::new();
            if let Some(path) = own_of(self, &first_kept) {
                kept.push((first_kept.clone(), path));
            }
            for member in &members {
                if member == &first_kept {
                    continue;
                }
                let Some(own) = own_of(self, member) else {
                    continue; // 本来就没挂：已经在借了
                };
                let dup = kept.iter().position(|(_, path)| {
                    path == &own || carre_core::specs::same_file_content(&own, path)
                });
                match dup {
                    Some(idx) => items.push(DedupeItem {
                        code: member.clone(),
                        slot: slot.to_string(),
                        name: own
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default(),
                        source: kept[idx].0.clone(),
                    }),
                    // 内容不同：可能是同一页的不同区域，绝不碰，它自己也是「留着的」一份
                    None => kept.push((member.clone(), own)),
                }
            }
        }
        if items.is_empty() {
            self.set_status(
                "这一组没有内容完全相同的重复图（各自的图都不一样，保留；内容不同的图不会被动）",
            );
            cx.notify();
            return;
        }
        let count = items.len();
        self.catalog_tool.dedupe = Some(DedupePlan {
            group: self.catalog.group_key(code),
            items,
        });
        self.set_status(format!(
            "可以清掉 {count} 张内容完全相同的副本（会移入回收站）"
        ));
        cx.notify();
    }

    pub fn cancel_dedupe(&mut self, cx: &mut Context<Self>) {
        self.catalog_tool.dedupe = None;
        self.set_status("已取消去重");
        cx.notify();
    }

    /// 确认去重：逐张「移除」（摘声明 + 挪进 `.trash/`），之后组员借用共用那份。
    pub fn confirm_dedupe(&mut self, cx: &mut Context<Self>) {
        let Some(plan) = self.catalog_tool.dedupe.take() else {
            return;
        };
        let mut moved = 0usize;
        let mut failed: Vec<String> = Vec::new();
        for item in &plan.items {
            // 去重也是「移除」：一张一条历史，清错了能单独捞回来
            let hist = carre_core::history::begin(&item.code, &item.slot);
            match carre_core::specs::detach_image(&item.code, &item.slot) {
                Ok(Some(_)) => {
                    carre_core::history::end(&item.code, &item.slot, "去重", "组内重复副本", hist);
                    moved += 1;
                    // 清掉副本之后，这一槽位整组都读共用那份（免得又回到「自己优先」看不出效果）。
                    // 但**已经显式指定过共用的槽位不动**：那是用户的选择，不能被去重结果盖掉
                    // （比如规格已经指定用 Q126 裁好的那张，就不能改成刚留下的 Q127 原图）。
                    if self.catalog.group_share(&item.code, &item.slot).is_none() {
                        self.catalog.set_group_share(&item.source, &item.slot);
                    }
                }
                Ok(None) => {
                    carre_core::history::end(&item.code, &item.slot, "去重", "", hist);
                }
                Err(err) => {
                    carre_core::history::end(&item.code, &item.slot, "去重", "", hist);
                    failed.push(format!("{} · {}：{err}", item.code, item.slot));
                }
            }
        }
        if moved > 0 {
            if let Err(err) = self.catalog.save_groups() {
                failed.push(format!("共用来源没写进 page_groups.json：{err}"));
            }
        }
        self.reload_specs();
        self.rebuild_row_items();
        self.catalog_tool.coverage_cache = None;
        self.catalog_tool.left.clear();
        self.catalog_tool.right.clear();
        let active = self.catalog_tool.active_code.clone();
        if let Some(code) = active {
            self.catalog_select(&code, cx);
        }
        let report = if failed.is_empty() {
            format!("已把 {moved} 张重复图移入回收站，组员现在借用共用那份")
        } else {
            format!("清理了 {moved} 张；失败：{}", failed.join("；"))
        };
        self.set_status(report);
        cx.notify();
    }
}

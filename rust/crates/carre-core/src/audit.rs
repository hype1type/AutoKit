//! 数据体检：把「看着挂着、其实用不上」的坑一次性列出来。
//!
//! 三类问题都是**静默失效**的 —— 界面上不会报错，只是图没了 / 用错了：
//!
//! 1. `组共用` 指向一个已经不存在的编号（目录条目被删掉）；
//! 2. `组共用` 指向的编号已经不在这一组了（并组 / 拆组之后留下的旧记录）——
//!    `group_share()` 会直接当没指定，整组悄悄退回「自己优先」；
//! 3. 声明了某个槽位的图，但文件本身找不到了（被手工删掉 / 改名）。
//!
//! 体检只读，不改数据；能修的地方给出 `Fix`，由界面确认后再动手。

use std::collections::{BTreeSet, HashSet};

use crate::catalog::Catalog;
use crate::specs::{part_image_decl, part_image_path, SpecBook, IMAGE_SLOTS};

/// 能自动修的动作（界面确认后调用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    /// 取消某个组的某个用途的共用指定（之后按「自己 → 同组 → 同标准」走）
    ClearShare { code: String, purpose: String },
    /// 摘掉某个槽位的声明（文件本来就不在了）
    DetachMissing { code: String, slot: String },
}

impl Fix {
    /// 按钮上显示的字。
    pub fn label(&self) -> &'static str {
        match self {
            Fix::ClearShare { .. } => "取消这条共用",
            Fix::DetachMissing { .. } => "摘掉这条声明",
        }
    }
}

/// 一条体检结果。
#[derive(Clone, Debug)]
pub struct Issue {
    /// 涉及的主要编号（点条目可以跳过去看）
    pub code: String,
    /// 一句话说什么事
    pub title: String,
    /// 为什么是问题 / 修了会怎样
    pub detail: String,
    pub fix: Option<Fix>,
}

/// 全量体检。321 个编号跑一遍是毫秒级，点按钮时现算即可。
pub fn audit(catalog: &Catalog, book: &SpecBook) -> Vec<Issue> {
    let mut issues = Vec::new();
    audit_shares(catalog, book, &mut issues);
    audit_missing_files(catalog, book, &mut issues);
    issues
}

/// 1 + 2：组共用指向的编号不对（没了 / 不在组里 / 自己没图）。
fn audit_shares(catalog: &Catalog, book: &SpecBook, issues: &mut Vec<Issue>) {
    let mut seen_groups: BTreeSet<String> = BTreeSet::new();
    for code in catalog.codes() {
        let group = catalog.group_key(code);
        if !seen_groups.insert(group.clone()) {
            continue; // 一个组看一遍就够（共用记录是按组存的）
        }
        for (purpose, target) in catalog.shares_of(code) {
            let target_key = target.trim().to_uppercase();
            if target_key.is_empty() {
                continue;
            }
            if catalog.get(&target_key).is_none() {
                issues.push(Issue {
                    code: code.clone(),
                    title: format!(
                        "{group} 组的「{purpose}」借自 {target_key}，但这个编号已经不在目录里"
                    ),
                    detail:
                        "整组都会借不到这一份（退回同组 / 同标准），界面上只是图变少了，不会报错"
                            .into(),
                    fix: Some(Fix::ClearShare {
                        code: code.clone(),
                        purpose: purpose.clone(),
                    }),
                });
                continue;
            }
            if catalog.group_key(&target_key) != group {
                issues.push(Issue {
                    code: code.clone(),
                    title: format!(
                        "{group} 组的「{purpose}」还记着 {target_key}，但它已经不在这一组了"
                    ),
                    detail: format!(
                        "{target_key} 现在归 {} 组。这条记录会被静默忽略 —— 取消它，整组改按「自己 → 同组 → 同标准」找图",
                        catalog.group_key(&target_key)
                    ),
                    fix: Some(Fix::ClearShare {
                        code: code.clone(),
                        purpose: purpose.clone(),
                    }),
                });
                continue;
            }
            // 图片槽位：共用来源自己得真有这张图，否则整组都会显示成缺图
            if IMAGE_SLOTS.contains(&purpose.as_str()) {
                let part = book.get(&target_key);
                let declared = part.and_then(|p| part_image_decl(p, &purpose)).is_some();
                let resolvable = part
                    .and_then(|p| part_image_path(p, &purpose, Some(&target_key)))
                    .is_some();
                if !declared || !resolvable {
                    issues.push(Issue {
                        code: code.clone(),
                        title: format!(
                            "{group} 组的「{purpose}」借自 {target_key}，可它自己没有这张图"
                        ),
                        detail: if declared {
                            format!("{target_key} 记了这张图，但文件找不到；整组都会缺这一张")
                        } else {
                            format!("{target_key} 没挂过「{purpose}」。取消共用后整组会去找同组 / 同标准的那份")
                        },
                        fix: Some(Fix::ClearShare {
                            code: code.clone(),
                            purpose: purpose.clone(),
                        }),
                    });
                }
            }
        }
    }
}

/// 3：声明了图片、文件却不见了（按「实际用谁的那份」去重，同一个坏文件只报一次）。
fn audit_missing_files(catalog: &Catalog, book: &SpecBook, issues: &mut Vec<Issue>) {
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for code in book.codes() {
        let sources = crate::standards::sources_for(catalog, book, code);
        for slot in IMAGE_SLOTS {
            let Some(source) = sources.slot_source(slot).cloned() else {
                continue;
            };
            if !seen.insert((source.clone(), slot.to_string())) {
                continue;
            }
            let Some(part) = book.get(&source) else {
                continue;
            };
            if part_image_decl(part, slot).is_none() {
                continue;
            }
            if part_image_path(part, slot, Some(&source)).is_some() {
                continue;
            }
            let name = crate::specs::part_image_name(part, slot).unwrap_or_default();
            issues.push(Issue {
                code: source.clone(),
                title: format!("{source} 的「{slot}」记着 {name}，文件却找不到"),
                detail: "多半是被手工删掉 / 改名了。摘下这条声明后，会改用同组 / 同标准的图（如果那张在）；不摘就一直显示缺图".into(),
                fix: Some(Fix::DetachMissing {
                    code: source.clone(),
                    slot: slot.to_string(),
                }),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::CatalogEntry;

    fn entry(code: &str, page: i64) -> CatalogEntry {
        CatalogEntry {
            code: code.to_string(),
            name: code.to_string(),
            standard: String::new(),
            remark: String::new(),
            page,
        }
    }

    /// 组共用指向已经拆走的编号：必须被体检出来。
    #[test]
    fn share_pointing_outside_the_group_is_reported() {
        let mut catalog = Catalog::empty();
        for (code, page) in [("Q1", 1), ("Q2", 1), ("Q3", 2)] {
            catalog.entries.insert(code.to_string(), entry(code, page));
        }
        // 先让 Q2 当共用来源，再把 Q2 拆出去单独成组
        catalog.set_group_share("Q2", "规格");
        catalog.split_into_singletons(&["Q2".to_string()]);

        let book = SpecBook::default();
        let issues = audit(&catalog, &book);
        assert!(
            issues
                .iter()
                .any(|issue| issue.title.contains("已经不在这一组")),
            "拆组之后应当报出来：{issues:?}"
        );
    }

    /// 共用指向一个已经不在目录里的编号。
    #[test]
    fn share_pointing_to_a_gone_code_is_reported() {
        let mut catalog = Catalog::empty();
        catalog.entries.insert("Q1".to_string(), entry("Q1", 1));
        catalog.groups.share.insert(
            catalog.group_key("Q1"),
            [("规格".to_string(), "Q9".to_string())]
                .into_iter()
                .collect(),
        );
        let issues = audit(&catalog, &SpecBook::default());
        assert!(
            issues
                .iter()
                .any(|issue| issue.title.contains("不在目录里")),
            "指向不存在的编号应当报出来：{issues:?}"
        );
    }
}

//! 搜索词的解析：**空格 = 且，中文逗号 = 或**（这一轮加的）。
//!
//! 例：
//! - `Q1 螺柱`            → 同时含「Q1」和「螺柱」（旧的「空格分隔多个词」就是这个）
//! - `Q120，Q121`         → 含「Q120」**或**「Q121」
//! - `Q1 螺柱，Q2 螺钉`   → （含 Q1 且含 螺柱）**或**（含 Q2 且含 螺钉）
//!
//! 为什么放在 command 层自己解析而不是改 core：core 是冻结的迁移基线（文档 §1），
//! 而且 core 的 `catalog.search` / `find::Index::query` 都是「空格 = 且」；
//! 这里把**每组**当成一次普通的 AND 查询交给 core，再按顺序合并去重 —— 复用它的
//! 排序与字段优先级，又不动它。
//!
//! 前端也有一份等价实现（`ui/src/ui/query.ts`，给「纯界面内过滤」的几个框用）；
//! 两边的规则必须一致，改动时两边一起改（各自都有测试钉着）。

/// 逗号的分隔符：中文逗号为主，顺手也认半角逗号和顿号（用户手滑敲成什么都别出错）。
const OR_SEPARATORS: [char; 3] = ['，', ',', '、'];

/// 解析好的查询：外层是「或」，内层是「且」。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// 每个元素是一组必须**同时**出现的词（已转小写）；组与组之间是「或」。
    groups: Vec<Vec<String>>,
}

impl Query {
    /// 没有有效词（空输入、只有分隔符）。
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// 每一组拼回 core 认识的「空格分隔」形式。
    pub fn group_terms(&self) -> Vec<String> {
        self.groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter(|term| !term.starts_with('-'))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    /// 一段文本是否命中：`^词` 是**全局排除**，其余按「或组 × 且词」。
    pub fn matches(&self, haystack: &str) -> bool {
        let hay = haystack.to_lowercase();
        // 1) 全局排除：任何组里出现 `-词`（`^词` 编码后的样子），一律不命中。
        //    以前把「只含排除词的一段」当成一个或组，那一组几乎匹配一切，
        //    于是 `螺纹，螺母，^双头` 里的排除形同虚设。
        for term in self.groups.iter().flatten() {
            if let Some(bad) = term.strip_prefix('-') {
                if !bad.is_empty() && hay.contains(bad) {
                    return false;
                }
            }
        }
        // 2) 正向词：任意一组全命中即算命中；没有正向词时（只写了 `^词`）就算命中。
        let any_positive = self
            .groups
            .iter()
            .flatten()
            .any(|term| !term.starts_with('-'));
        if !any_positive {
            return true;
        }
        self.groups.iter().any(|group| {
            let words: Vec<&String> = group.iter().filter(|term| !term.starts_with('-')).collect();
            !words.is_empty() && words.iter().all(|term| hay.contains(term.as_str()))
        })
    }
}

/// 把用户敲的一串解析成[`Query`]。
pub fn parse(input: &str) -> Query {
    let mut groups: Vec<Vec<String>> = Vec::new();
    for part in input.split(OR_SEPARATORS) {
        let terms: Vec<String> = part
            .split_whitespace()
            .map(|term| term.to_lowercase())
            .filter(|term| !term.is_empty())
            .map(|term| match term.strip_prefix('^') {
                // `^词` = 排除；单独一个 `^` 当普通字符
                Some(rest) if !rest.is_empty() => format!("-{rest}"),
                _ => term,
            })
            .collect();
        if !terms.is_empty() {
            groups.push(terms);
        }
    }
    Query { groups }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_mean_and() {
        let query = parse("Q1 螺柱");
        assert_eq!(query.group_terms(), vec!["q1 螺柱".to_string()]);
        assert!(query.matches("Q120 焊接螺柱"));
        assert!(!query.matches("Q120 双头螺栓"), "缺「螺柱」不算命中");
        assert!(!query.matches("Q210 焊接螺柱"), "缺「Q1」不算命中");
    }

    #[test]
    fn chinese_comma_means_or() {
        let query = parse("Q120，Q121");
        assert_eq!(
            query.group_terms(),
            vec!["q120".to_string(), "q121".to_string()]
        );
        assert!(query.matches("Q120 双头螺栓"));
        assert!(query.matches("Q121 双头螺栓"));
        assert!(!query.matches("Q122 双头螺栓"));
    }

    #[test]
    fn and_binds_tighter_than_or() {
        let query = parse("Q1 螺柱，Q2 螺钉");
        assert_eq!(
            query.group_terms(),
            vec!["q1 螺柱".to_string(), "q2 螺钉".to_string()]
        );
        assert!(query.matches("Q120 焊接螺柱"));
        assert!(query.matches("Q210 螺钉"));
        assert!(!query.matches("Q120 螺钉"), "第一组缺「螺柱」、第二组缺「Q2」");
    }

    #[test]
    fn half_width_comma_and_dunhao_also_work() {
        assert_eq!(parse("a,b").group_terms(), vec!["a", "b"]);
        assert_eq!(parse("a、b").group_terms(), vec!["a", "b"]);
    }

    #[test]
    fn blank_input_matches_everything() {
        for text in ["", "   ", "，", " , ，"] {
            let query = parse(text);
            assert!(query.is_empty(), "「{text}」应该没有有效词");
            assert!(query.matches("随便什么"), "空查询不筛东西");
        }
    }

    #[test]
    fn case_is_ignored() {
        let query = parse("q676b");
        assert!(query.matches("Q676B 六角螺栓"));
    }

    #[test]
    fn extra_spaces_around_commas_are_dropped() {
        let query = parse("  Q1   螺柱 ，  Q2  ");
        assert_eq!(
            query.group_terms(),
            vec!["q1 螺柱".to_string(), "q2".to_string()]
        );
    }
}

#[cfg(test)]
mod exclude_tests {
    use super::*;

    #[test]
    fn caret_means_exclude() {
        let query = parse("^锈 螺栓");
        assert!(query.matches("六角螺栓"));
        assert!(!query.matches("六角螺栓 防锈"));
    }

    #[test]
    fn only_exclusion_means_without_it() {
        let query = parse("^锈");
        assert!(query.matches("六角螺栓"));
        assert!(!query.matches("防锈螺栓"));
    }

    #[test]
    fn core_only_gets_positive_terms() {
        let query = parse("^锈 螺栓");
        assert_eq!(query.group_terms(), vec!["螺栓".to_string()]);
    }
}
#[cfg(test)]
mod global_exclude_tests {
    use super::*;

    #[test]
    fn trailing_caret_group_excludes_from_all() {
        // 用户的实际写法：两个正向（或）+ 一个排除
        let query = parse("螺纹，螺母，^双头");
        assert!(query.matches("内六角螺母"));
        assert!(!query.matches("双头螺柱 螺纹"));
    }

    #[test]
    fn caret_inside_group_still_works() {
        let query = parse("螺栓 ^锈");
        assert!(query.matches("六角螺栓"));
        assert!(!query.matches("六角螺栓 防锈"));
    }
}
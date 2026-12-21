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
        self.groups.iter().map(|group| group.join(" ")).collect()
    }

    /// 一段文本是否命中：**任意一组**里的词全都出现。
    pub fn matches(&self, haystack: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        let hay = haystack.to_lowercase();
        self.groups
            .iter()
            .any(|group| group.iter().all(|term| hay.contains(term.as_str())))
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
        assert!(
            !query.matches("Q120 螺钉"),
            "第一组缺「螺柱」、第二组缺「Q2」"
        );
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

    /// 与前端共用的一份基准用例（`testdata/query_cases.json`）。
    ///
    /// 这两份实现本来靠「记得同时改」维持一致，而没人会在改前端时想起来跑 Rust 测试。
    /// 共用用例之后，任何一侧跑偏都会在自己那一侧变红。
    #[derive(serde::Deserialize)]
    struct Case {
        input: String,
        /// 外层「或」内层「且」，词已转小写。
        groups: Vec<Vec<String>>,
        #[serde(default)]
        hit: Vec<String>,
        #[serde(default)]
        miss: Vec<String>,
    }

    fn shared_cases() -> Vec<Case> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/query_cases.json"
        );
        let text = std::fs::read_to_string(path).expect("读不到 testdata/query_cases.json");
        #[derive(serde::Deserialize)]
        struct File {
            cases: Vec<Case>,
        }
        serde_json::from_str::<File>(&text)
            .expect("query_cases.json 格式不对")
            .cases
    }

    #[test]
    fn shared_cases_with_frontend() {
        let cases = shared_cases();
        assert!(!cases.is_empty(), "基准用例不能是空的");
        for case in cases {
            let query = parse(&case.input);
            let got: Vec<Vec<String>> = query
                .group_terms()
                .iter()
                .map(|group| group.split(' ').map(str::to_string).collect())
                .collect();
            assert_eq!(got, case.groups, "解析结果不一致：{:?}", case.input);

            for text in &case.hit {
                assert!(query.matches(text), "「{}」应该命中：{text}", case.input);
            }
            for text in &case.miss {
                assert!(!query.matches(text), "「{}」不该命中：{text}", case.input);
            }
        }
    }
}

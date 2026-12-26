//! 目录条目编辑历史：实现已迁到 `carre_core::catalog_edit`（直接读写数据库）。
//!
//! 这里保留模块名与公开导出，命令层和原有调用方不用改路径。

pub use carre_core::catalog_edit::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(name: &str, standard: &str, remark: &str, page: i64) -> EntrySnapshot {
        EntrySnapshot {
            name: name.to_string(),
            standard: standard.to_string(),
            remark: remark.to_string(),
            page,
        }
    }

    #[test]
    fn diff_only_reports_the_fields_that_changed() {
        let before = snap("焊接螺柱", "QC/T 857", "老备注", 24);
        let after = snap("焊接螺柱", "QC/T 857", "新备注", 25);
        let changes = diff(&before, &after);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].field, "备注");
        assert_eq!(changes[0].from, "老备注");
        assert_eq!(changes[0].to, "新备注");
        assert_eq!(changes[1].field, "页次");
        assert_eq!(changes[1].from, "24");
        assert_eq!(changes[1].to, "25");
    }

    #[test]
    fn diff_is_empty_when_nothing_changed() {
        let before = snap("a", "b", "c", 1);
        assert!(diff(&before, &before.clone()).is_empty());
    }

    #[test]
    fn a_cleared_remark_counts_as_a_change() {
        let before = snap("焊接螺柱", "QC/T 857", "有备注", 24);
        let after = snap("焊接螺柱", "QC/T 857", "", 24);
        let changes = diff(&before, &after);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].to, "");
    }
}
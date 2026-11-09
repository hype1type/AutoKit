//! 挂图覆盖度统计（看板用）。

use super::*;

/// 挂图覆盖度（看板用）：目录里一共多少条、三个槽位各挂了多少、哪些还没挂。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage {
    /// 参与统计的条目数
    pub total: usize,
    /// 挂了「标准件」图的条数
    pub part: usize,
    /// 挂了「规格」图的条数
    pub spec: usize,
    /// 挂了「技术条件」图的条数
    pub tech: usize,
    /// 三个槽位里至少一个有图的条数
    pub any: usize,
}

impl Coverage {
    /// 缺图清单：按「一个都没有」→「还差一两个」排序，多的在前。
    pub fn missing(&self) -> usize {
        self.total.saturating_sub(self.any)
    }

    /// 完成度（0.0 ~ 1.0）：三个槽位全挂满算 1，按槽位计。
    pub fn ratio(&self) -> f32 {
        let slots = self.total * 3;
        if slots == 0 {
            return 0.0;
        }
        (self.part + self.spec + self.tech) as f32 / slots as f32
    }
}

/// 某个编号三个槽位各自的挂图情况（顺序与 `IMAGE_SLOTS` 一致）。
pub fn slots_of(code: &str) -> [bool; 3] {
    let book = get_specs();
    let part = book.get(code);
    let mut out = [false; 3];
    for (i, slot) in IMAGE_SLOTS.iter().enumerate() {
        out[i] = part
            .and_then(|p| part_image_decl(p, slot))
            .and_then(|d| d.get("文件"))
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
    }
    out
}

/// 统计一组编号的挂图覆盖度。
pub fn coverage_of(codes: &[String]) -> Coverage {
    let mut out = Coverage {
        total: codes.len(),
        ..Coverage::default()
    };
    for code in codes {
        let s = slots_of(code);
        if s[0] {
            out.part += 1;
        }
        if s[1] {
            out.tech += 1;
        }
        if s[2] {
            out.spec += 1;
        }
        if s.iter().any(|v| *v) {
            out.any += 1;
        }
    }
    out
}

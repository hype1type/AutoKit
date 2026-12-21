//! 统一错误类型。
//!
//! 铁律（迁移文档 §6.7）：所有 command 都返回 `Result<T, String>`，绝不 panic。
//! 前端只需要把字符串显示在状态栏里，所以这里不再包装成枚举 —— 额外的分类
//! 只会让 command 层出现「翻译 core 错误」这种多余代码。

use std::fmt::Display;

/// 本 crate 所有 command 的返回类型。
pub type CmdResult<T> = Result<T, String>;

/// 把任何 `Display` 错误转成给前端看的字符串。
pub fn msg<E: Display>(err: E) -> String {
    err.to_string()
}

/// 带上「在做什么」的错误：`读取图片失败：系统找不到指定的文件`。
pub fn context<E: Display>(what: &str, err: E) -> String {
    format!("{what}：{}", err.to_string())
}

/// 记一笔日志再返回错误字符串（用户看不到 stdout，日志是唯一的现场）。
pub fn logged<E: Display>(what: &str, err: E) -> String {
    let text = context(what, err);
    crate::log_error!("{text}");
    text
}

/// 参数校验失败的简写。
pub fn invalid(what: &str) -> String {
    format!("参数不正确：{what}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_keeps_the_operation_name() {
        assert_eq!(
            context("读取图片失败", "找不到文件"),
            "读取图片失败：找不到文件"
        );
    }

    #[test]
    fn invalid_says_which_argument() {
        assert!(invalid("code 不能为空").contains("code 不能为空"));
    }
}

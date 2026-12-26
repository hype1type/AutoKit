//! 线束领域（项目 / 器件 / 电源 / 线束 / 孔位 / 导线 / 版面）的 SQLite 存储。
//!
//! 历史快照与回收站仍用文件快照做「删之前留一份」的载体；数据库是运行期的
//! 唯一权威来源。文件快照可直接由 [`export_project_to_dir`] /
//! [`export_harness_to_dir`] 生成。

mod clone;
mod detail;
mod export;
mod harness;
mod import;
mod power;
mod projects;

pub(crate) use clone::*;
pub(crate) use detail::*;
pub(crate) use export::*;
pub(crate) use harness::*;
pub(crate) use import::*;
pub(crate) use power::*;
pub(crate) use projects::*;
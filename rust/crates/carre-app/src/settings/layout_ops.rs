//! `CarreApp` 里「layout_ops」这一块（从 settings.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl CarreApp {
    /// 直接设定目录两栏比例（设置面板与拖分隔条都走这里）。
    pub fn set_catalog_split(&mut self, split: f32, cx: &mut Context<Self>) {
        self.catalog_tool.split = split.clamp(SPLIT_MIN, SPLIT_MAX);
        cx.notify();
    }

    /// 设置面板里的「一步到位」：改完顺手写盘（拖分隔条那种连续改法由松手时写）。
    pub(crate) fn apply_split(&mut self, split: f32, cx: &mut Context<Self>) {
        self.set_catalog_split(split, cx);
        self.persist_ui();
    }

    pub(crate) fn nudge_catalog_split(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = (self.catalog_tool.split + delta).clamp(SPLIT_MIN, SPLIT_MAX);
        self.apply_split(next, cx);
    }

    /// 选型夹占左栏多高（设置里的「－ / ＋ / 预设」都走这里）。
    pub(crate) fn apply_pick_ratio(&mut self, ratio: f32, cx: &mut Context<Self>) {
        self.catalog_tool.pick_ratio = ratio.clamp(
            carre_core::storage::PICK_RATIO_MIN,
            carre_core::storage::PICK_RATIO_MAX,
        );
        self.persist_ui();
        cx.notify();
    }

    pub(crate) fn nudge_pick_ratio(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = self.catalog_tool.pick_ratio + delta;
        self.apply_pick_ratio(next, cx);
    }

    pub(crate) fn nudge_input_width(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = (self.parser.input_width + delta).clamp(INPUT_WIDTH_MIN, INPUT_WIDTH_MAX);
        self.parser.input_width = next;
        self.persist_ui();
        cx.notify();
    }
}

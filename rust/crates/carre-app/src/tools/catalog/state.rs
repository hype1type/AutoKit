use super::*;

impl Pick {
    pub fn new(code: &str) -> Self {
        let mut pick = Self {
            code: code.trim().to_uppercase(),
            size: Editor::new(false, ""),
            material: Editor::new(false, ""),
            surface: Editor::new(false, ""),
        };
        for editor in [&mut pick.size, &mut pick.material, &mut pick.surface] {
            editor.gutter = false;
            editor.family = SharedString::from(theme::FONT_MONO);
            editor.font_size = 10.0;
            editor.line_height = 16.0;
        }
        pick.size.placeholder = "1016".to_string();
        pick.material.placeholder = "T13".to_string();
        pick.surface.placeholder = "F61".to_string();
        pick
    }

    /// 完整型号：编号 + 规格 + 机械性能 + 表面处理。
    pub fn model(&self) -> String {
        format!(
            "{}{}{}{}",
            self.code,
            self.size.text.trim(),
            self.material.text.trim(),
            self.surface.text.trim()
        )
    }

    /// 三段都空着（就是「只报编号」）。
    pub fn bare(&self) -> bool {
        self.size.text.trim().is_empty()
            && self.material.text.trim().is_empty()
            && self.surface.text.trim().is_empty()
    }
}

impl TrashTab {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Images => "图片",
            Self::Pages => "工具页",
            Self::Templates => "模板",
            Self::Entries => "条目",
        }
    }
}

impl TrashView {
    pub fn counts(&self) -> [usize; 4] {
        [
            self.images.len(),
            self.pages.len(),
            self.templates.len(),
            self.entries.len(),
        ]
    }
}

impl CropState {
    pub(crate) fn new(code: String, slot: String, source: CropSource) -> Self {
        Self {
            code,
            rects: Vec::new(),
            group: 1,
            slots: vec![slot],
            sources: vec![source],
        }
    }

    pub(crate) fn slot_of(&self, group: usize) -> &str {
        self.slots
            .get(group.saturating_sub(1))
            .map(String::as_str)
            .unwrap_or(SLOT_SPEC)
    }

    pub(crate) fn set_slot(&mut self, group: usize, slot: &str) {
        let index = group.saturating_sub(1);
        while self.slots.len() <= index {
            self.slots.push(SLOT_SPEC.to_string());
        }
        self.slots[index] = slot.to_string();
    }

    /// 最大组号（没有框时是 1）。
    pub(crate) fn max_group(&self) -> usize {
        self.rects.iter().map(|r| r.group).max().unwrap_or(0).max(1)
    }

    pub(crate) fn count_of(&self, group: usize) -> usize {
        self.rects.iter().filter(|r| r.group == group).count()
    }

    /// 某一组的区域（按画出来的先后顺序，拼接时就是这个顺序）。
    pub(crate) fn rects_of(&self, group: usize) -> Vec<CropRect> {
        self.rects
            .iter()
            .filter(|r| r.group == group)
            .copied()
            .collect()
    }

    /// 记下 / 找到一张源图，返回它在 `sources` 里的下标。
    pub(crate) fn source_index(&mut self, source: CropSource) -> usize {
        if let Some(index) = self
            .sources
            .iter()
            .position(|item| item.path == source.path)
        {
            // 同一张图可能被从不同槽位打开（技术条件 ⇄ 规格 对调过）：
            // 以最新一次为准，免得切栏按钮指回旧槽位。
            self.sources[index].slot = source.slot;
            self.sources[index].pane = source.pane;
            self.sources[index].rotate = source.rotate;
            return index;
        }
        self.sources.push(source);
        self.sources.len() - 1
    }

    /// 某张图上画了几块（裁剪栏上按图统计）。
    pub(crate) fn count_on(&self, src: usize) -> usize {
        self.rects.iter().filter(|r| r.src == src).count()
    }

    /// 当前这张图上的框（按画出来的顺序，带上它在 `rects` 里的真实下标）。
    pub(crate) fn marks_on(&self, src: usize) -> Vec<(usize, CropRect)> {
        self.rects
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, rect)| rect.src == src)
            .collect()
    }

    pub(crate) fn total(&self) -> usize {
        self.rects.len()
    }

    /// 有没有框在别的图上（提示「那张图还有 N 块」）。
    pub(crate) fn other_sources(&self, src: usize) -> usize {
        self.sources
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != src && self.count_on(*index) > 0)
            .count()
    }

    /// 新框的一块该归到哪一组，返回 `(组号, 是不是自动开的组)`。
    ///
    /// 一组 = 拼成一张图、挂**一个**槽位。技术条件和规格是两张不同的扫描件，
    /// 用户在规格图上接着框的时候，当前组往往还停在「技术条件」那一组：
    /// 以前这块会被塞进同一组，于是两块被拼成一张图、全挂到技术条件上，
    /// 规格那边什么都没挂 —— 看着就是「同时裁两张图挂不上」。
    ///
    /// 所以只要**这个组已经指派给别的槽位**，就自动开一组（槽位跟着这一块
    /// 所在的图走）。同一个槽位想拼好几段（上页 + 下页）时不会开组，
    /// 仍然拼成一张 —— 那正是拼接的意义。
    pub(crate) fn group_for_new_rect(&mut self, slot: &str) -> (usize, bool) {
        let group = self.group.max(1);
        if self.count_of(group) == 0 || self.slot_of(group) == slot {
            return (group, false);
        }
        let next = self.max_group() + 1;
        self.group = next;
        self.set_slot(next, slot);
        (next, true)
    }

    /// 这次裁剪要挂的几个槽位（按组号先后，去重）。
    ///
    /// 按槽位归并、而不是按组逐个挂：同一个槽位可能有好几组（分段框的、
    /// 补框的），它们本来就该拼成这一槽位的一张图。
    pub(crate) fn slots_in_use(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for group in 1..=self.max_group() {
            if self.count_of(group) == 0 {
                continue;
            }
            let slot = self.slot_of(group).to_string();
            if !out.contains(&slot) {
                out.push(slot);
            }
        }
        out
    }

    /// 归到某个槽位的全部区域：先按组号、再按画框先后（拼接顺序）。
    pub(crate) fn rects_for_slot(&self, slot: &str) -> Vec<CropRect> {
        let mut out: Vec<CropRect> = Vec::new();
        for group in 1..=self.max_group() {
            if self.slot_of(group) == slot {
                out.extend(self.rects_of(group));
            }
        }
        out
    }
}

impl CatalogState {
    pub fn new() -> Self {
        Self {
            search: Editor::new(false, "").with_placeholder("编号 / 产品名称 / 标准 / 备注…"),
            rows: Vec::new(),
            row_items: std::rc::Rc::new(Vec::new()),
            selected: None,
            active_code: None,
            info: Vec::new(),
            note: "点左边任一条，右边就是它的手册原图".to_string(),
            loaded: false,
            left: {
                // 滚轮＝平移，Ctrl+滚轮＝缩放（工具栏上的 － / ＋ 已经去掉）
                let mut pane = ImagePane::new();
                pane.wheel_zoom = true;
                pane.wheel_pan = true;
                pane
            },
            right: {
                let mut pane = ImagePane::new();
                pane.wheel_zoom = true;
                pane.wheel_pan = true;
                pane
            },
            right_slot: SLOT_SPEC.to_string(),
            active_pane: 1,
            pending: None,
            pan_animating: false,
            split: carre_core::storage::SPLIT_DEFAULT,
            split_drag: None,
            list_scroll: ScrollHandle::new(),
            category: None,
            only_missing: false,
            picks: Vec::new(),
            pick_ratio: carre_core::storage::PICK_RATIO_DEFAULT,
            pick_menu: None,
            crop: None,
            confirm_remove: None,
            // 默认「全部」：一进来就得看得见东西。「一张都没挂」虽然更接近
            // 干活时的目标视图，但绝大多数编号都已经挂了图，那是个空列表，
            // 用户只会以为看板坏了。
            coverage_mode: 0,
            coverage_cache: None,
            coverage_mode_cache: usize::MAX,
            group_mode: false,
            group_pick: std::collections::BTreeSet::new(),
            edit: None,
            dedupe: None,
            history: None,
            preview: None,
            trash: None,
            audit: None,
        }
    }

    /// 首次进入目录时把整张表装进来；返回**这一下真的装了**（调用方要跟着重建行数据）。
    ///
    /// 之前这里只填了 `rows` 却没重建 `row_items`，于是列表一直空着，
    /// 非得点一下搜索框的「✕」才出来（那一按才会走 `rebuild_row_items`）。
    pub fn ensure_loaded(&mut self, catalog: &Catalog, book: &SpecBook) -> bool {
        if self.loaded {
            return false;
        }
        self.refresh_rows(catalog, book, "");
        self.loaded = true;
        true
    }

    /// 按「搜索词 + 类别 + 只看没挂图」三条条件重建列表。
    ///
    /// 过滤放在 `catalog.search` 之后做，因为类别和挂图状态不进搜索的 haystack
    /// （塞进去会让「3」这种字眼把正文里带 3 的条目全捞出来）。
    ///
    /// 「有没有挂图」按**有效**口径算：同页的兄弟挂了图，自己也算有
    /// （手册一页 2~3 个编号共用一张扫描件）。
    pub fn refresh_rows(&mut self, catalog: &Catalog, book: &SpecBook, keyword: &str) {
        let mut rows: Vec<String> = catalog
            .search(keyword, None)
            .into_iter()
            .map(|e| e.code.clone())
            .collect();
        if let Some(cat) = self.category.clone() {
            let cat = cat.to_uppercase();
            rows.retain(|code| category_of(code) == cat);
        }
        if self.only_missing {
            rows.retain(|code| {
                !carre_core::standards::effective_slots(catalog, book, code)
                    .iter()
                    .any(|v| *v)
            });
        }
        self.rows = rows;
    }

    /// 这个编号在不在选型夹里。
    pub fn is_picked(&self, code: &str) -> bool {
        self.picks.iter().any(|pick| pick.code == code)
    }

    /// 加入 / 移出选型夹，返回「现在在里面吗」。
    pub fn toggle_pick(&mut self, code: &str) -> bool {
        if let Some(index) = self.picks.iter().position(|pick| pick.code == code) {
            self.picks.remove(index);
            false
        } else {
            self.picks.push(Pick::new(code));
            true
        }
    }

    /// 目录里出现过的类别（编号第 2 个字符），升序。
    pub fn categories(&self, catalog: &Catalog) -> Vec<String> {
        let mut set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for code in catalog.codes() {
            set.insert(category_of(code));
        }
        set.into_iter().collect()
    }

    /// 把完整编号解析回目录条目（`Q32012T13F61` → `Q320`）。
    ///
    /// 也认得**本身就是目录编号**的输入（`Q120`、`Q150B`）：同页那一排按钮、
    /// 列表里点的一行、剪贴板里复制的一整行都是这种。以前一律走
    /// 「解析出品种代号」，而 `Q120` 没有尺寸规格代号，`parse_code` 会判错误，
    /// 于是这些按钮**点了毫无反应**（只在角落改了一行备注）。
    pub fn resolve_code(&self, catalog: &Catalog, text: &str) -> Option<String> {
        let text = normalize_code(text);
        if text.is_empty() {
            return None;
        }
        // 1) 直接命中目录编号（最常见，O(log n)）
        if catalog.get(&text).is_some() {
            return Some(text);
        }
        // 2) 完整编号：解析出品种代号再回查
        let parsed = parse_code(&text, Some(catalog));
        if parsed.is_error() {
            return None;
        }
        let variety = parsed.get("品种代号");
        if variety.is_empty() {
            return None;
        }
        let full = format!("Q{}", variety);
        if catalog.get(&full).is_some() {
            return Some(full);
        }
        let base: String = full.chars().take(4).collect();
        if catalog.get(&base).is_some() {
            return Some(base);
        }
        None
    }

    pub fn pane_mut(&mut self, index: usize) -> &mut ImagePane {
        if index == 0 {
            &mut self.left
        } else {
            &mut self.right
        }
    }
}

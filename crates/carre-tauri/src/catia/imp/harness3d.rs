//! 读 CATIA **当前激活产品**里的三维线束（Electrical Harness Installation）。
//!
//! 结构是 CATIA 定死的四层：几何线束 → 多分支 → 分支 → 束段。这里只负责
//! 从产品树 / `Publications` 里把节点和束段电气属性原样读出来，层级校验与
//! 长度汇总在 `carre_core::harness3d`（纯逻辑，有单测）。
//!
//! 读取策略：
//! * 几何线束、多分支优先读 `Product.Products` 里的产品节点；
//! * 多分支下面的分支 / 束段，V5 的规范树常把它们挂在 `Publications` 下，所以
//!   `Products` 里找不到分支时再按 `Publication.Name`（`Branchable*` /
//!   `Bundle Segment*`）成组，并通过 `Publication.Valuation` 取对象读属性；
//! * 零件号：几何线束 / 多分支走 `Product.PartNumber → ReferenceProduct →
//!   文件名去后缀`；分支 / 束段只认自身 `PartNumber`，读不到留空让界面按示例
//!   名称显示（不拿父级文件名硬顶，避免所有束段共用一个编号）；
//! * 电气属性（直径 / 创造模式 / 弯曲半径 / 长度 / 灵活度）从三个地方探测：
//!   对象直接属性 → 对象 `Parameters` → 多分支零件根参数表。读不到就留空并在
//!   警告里报告缺了哪几项，**绝不编造值**。
//!
//! 同步 COM 调用，调用方必须在后台线程（见 `commands/harness3d.rs`）。

use windows::Win32::System::Com::{IDispatch, DISPATCH_METHOD, DISPATCH_PROPERTYGET};
use windows::Win32::System::Variant::{
    VARIANT, VT_BSTR, VT_DISPATCH, VT_I2, VT_I4, VT_R4, VT_R8,
};

use carre_core::harness3d::{Level, RawNode};

use crate::catia::Harness3DSnapshot;

use super::bom::{file_stem_of, int_of, invoke, item_at, master_path_stem, name_of, text_of};

const MAX_DEPTH: usize = 16;
const MAX_NODES: usize = 20_000;

const DIAMETER_NAMES: &[&str] = &[
    "Elec_Diameter",
    "Elec_DiameterOUT",
    "Elec_Computed_Diameter",
];
const MODE_NAMES: &[&str] = &[
    "Elec_Creation_Mode",
    "Elec_CreationMode",
    "Elec_CreationModeOUT",
    "Elec_Construction_Mode",
    "Creation_Mode",
];
const BEND_NAMES: &[&str] = &[
    "Elec_Bend_Radius",
    "Elec_BendRadius",
    "Elec_Computed_Bend_Radius",
    "Elec_BendRadiusOUT",
];
const LENGTH_NAMES: &[&str] = &[
    "Elec_LengthOUT",
    "Elec_Length",
    "Elec_Computed_Length",
    "Length",
];
const FLEX_NAMES: &[&str] = &[
    "Elec_Flexibility",
    "Elec_FlexibilityOUT",
    "Elec_Flex",
    "Elec_FlexibilityValue",
    "Elec_FlexibilityRatio",
    "Flexibility",
];

/// 产品「属性 → 电气」页里的 Type（几何束 / 多段 / 分支 / 束段）。
///
/// 名字可以被用户改掉，所以层级优先认这个属性；`Type` 放最后只取能认出来的值，
/// 避免把普通产品误判成线束层级。
const PRODUCT_TYPE_NAMES: &[&str] = &[
    "Elec_Type",
    "ElecType",
    "Elec_Product_Type",
    "Elec_ProductType",
    "Electrical_Type",
    "ElectricalType",
    "Electrical_Product_Type",
    "Elec_Category",
    "Type",
];

pub fn read() -> Result<Harness3DSnapshot, String> {
    let _scope = super::ComScope::new()?;
    let app = super::catia_app()?;
    let doc = super::property_object(&app, "ActiveDocument").map_err(|_| {
        "CATIA 里没有打开的文档。\n先在 CATIA 里打开包含几何线束的装配（.CATProduct）".to_string()
    })?;
    let file = text_of(&doc, "Name").unwrap_or_default();
    if !file.to_lowercase().ends_with(".catproduct") {
        let what = if file.is_empty() {
            "未命名文档".to_string()
        } else {
            file
        };
        return Err(format!(
            "当前激活的是「{what}」，不是产品（.CATProduct）。\n三维线束结构在几何线束所在的产品文档里，先切到装配再读。"
        ));
    }
    let root = super::property_object(&doc, "Product")
        .map_err(|_| format!("这个文档读不到产品结构：{file}"))?;

    crate::log_info!("读三维线束：{file}");
    let mut walk = Walk::default();
    let root_ref = super::property_object(&root, "ReferenceProduct").ok();
    let root_name = name_of(&root, root_ref.as_ref());
    let root_pn = product_number(&root, root_ref.as_ref(), &root_name, true);
    let root_elec = product_electrical_type(&root, root_ref.as_ref());
    let file_level = Level::classify(&file);
    // 根产品本身可能是几何线束（GeometricalBundle2.CATProduct），也可能只是外层总成；
    // 文件名 / 电气属性 / 产品名任一个能认出层级就在此判定，其余情况才递归找子件。
    let root_level = root_elec
        .as_deref()
        .and_then(Level::classify)
        .or_else(|| Level::classify(&format!("{root_name} {root_pn}")))
        .or(file_level);
    walk.note_trace(format!(
        "根产品：名称={root_name}，零件号={root_pn}，电气类型={:?}，判定={root_level:?}，文件={file}",
        root_elec
    ));

    let mut roots = Vec::new();
    match root_level {
        Some(Level::GeometricalBundle) => {
            roots.push(walk.read_geo(&root, root_ref.as_ref(), &root_name, &root_pn, 0));
        }
        Some(Level::MultiBranch) => {
            // 当前文档本身就是多分支（有的用户会直接打开 Multi-Branchable 的 CATPart/CATProduct）
            let stem = carre_core::bom::document_stem(&file);
            let multi = walk.read_multi(&root, root_ref.as_ref(), &root_name, &root_pn, 0, None);
            roots.push(RawNode::new(Level::GeometricalBundle, stem, "").with_children(vec![multi]));
            walk.warnings.push(
                "当前文档本身是多分支（Multi-Branchable / 多段），已补一层几何线束便于按四层展示"
                    .to_string(),
            );
        }
        _ => {
            roots = walk.find_bundles(&root, 0);
        }
    }

    // 再兜一层：根产品名字被改过、电气属性也读不到时，只要它下面确实挂了多分支，
    // 就把它当几何线束（CATIA 的四层结构里几何线束本身就是个 Product）。
    if roots.is_empty() && walk.has_branch_children(&root, root_ref.as_ref()) {
        roots.push(walk.read_geo(&root, root_ref.as_ref(), &root_name, &root_pn, 0));
        walk.warnings.push(format!(
            "根产品「{}」没有可识别的名称/电气类型，但下面存在多分支，已按几何线束读取",
            root_name.trim()
        ));
    }
    if roots.is_empty() {
        walk.warnings.push(
            "当前激活产品里没有找到 Geometrical Bundle（几何线束）。\n请确认打开的是电气线束装配，且几何线束不是藏在未展开/脱载的引用里。"
                .to_string(),
        );
    }

    for line in &walk.trace {
        crate::log_info!("三维线束诊断：{line}");
    }
    crate::log_info!(
        "读三维线束完成：{} 个几何线束，{} 个束段",
        roots.len(),
        walk.segments
    );
    let mut warnings = walk.attr_warnings();
    warnings.append(&mut walk.warnings);
    Ok(Harness3DSnapshot {
        product: file,
        roots,
        warnings,
    })
}

#[derive(Default)]
struct Walk {
    visited: usize,
    segments: usize,
    got_diameter: usize,
    got_mode: usize,
    got_bend: usize,
    got_length: usize,
    got_flex: usize,
    /// 完全读不到任何属性的束段样例（最多 3 个）
    empty_samples: Vec<String>,
    /// 诊断信息：写日志，也在「一个属性都没读到」时进警告
    trace: Vec<String>,
    warnings: Vec<String>,
}

impl Walk {
    fn attr_warnings(&self) -> Vec<String> {
        let mut list = Vec::new();
        if self.segments == 0 {
            return list;
        }
        let missing = [
            ("直径", self.got_diameter),
            ("创造模式", self.got_mode),
            ("弯曲半径", self.got_bend),
            ("长度", self.got_length),
            ("灵活度", self.got_flex),
        ];
        let missing_text: Vec<String> = missing
            .iter()
            .filter_map(|(name, got)| {
                let lack = self.segments.saturating_sub(*got);
                (lack > 0).then(|| format!("{name}缺 {lack} 段"))
            })
            .collect();
        if !missing_text.is_empty() {
            list.push(format!(
                "{} 个束段中有电气属性没读到：{}。读不到的项目留空（不编造值）；若 CATIA 属性框里明明有值，请把这条诊断发给开发者定位属性名。",
                self.segments,
                missing_text.join("、")
            ));
        }
        if self.got_diameter + self.got_mode + self.got_bend + self.got_length + self.got_flex == 0 {
            list.push(format!(
                "所有束段的电气属性都读不到（如 {}）。已尝试直接属性、对象 Parameters、零件根 Parameters；请在 CATIA 里更新/计算一次线束后重读。",
                self.empty_samples.join("、")
            ));
        }
        list
    }

    fn note_trace(&mut self, line: String) {
        if self.trace.len() < 12 {
            self.trace.push(line);
        }
    }

    /// 直接子件里是否有可识别的线束层级（不依赖父节点的电气属性）。
    fn has_direct_harness_child(&self, item: &IDispatch) -> bool {
        for child in product_children(item) {
            let child_ref = super::property_object(&child, "ReferenceProduct").ok();
            let name = name_of(&child, child_ref.as_ref());
            let pn = product_number(&child, child_ref.as_ref(), &name, true);
            if matches!(
                classify_product(&child, child_ref.as_ref(), &name, &pn).0,
                Some(Level::MultiBranch) | Some(Level::Branch) | Some(Level::Segment)
            ) {
                return true;
            }
        }
        false
    }

    /// 某个产品下面是否挂着可识别的多分支（按电气类型/名称/Publications 判断）。
    fn has_branch_children(&self, item: &IDispatch, reference: Option<&IDispatch>) -> bool {
        for child in product_children(item) {
            let child_ref = super::property_object(&child, "ReferenceProduct").ok();
            let name = name_of(&child, child_ref.as_ref());
            let pn = product_number(&child, child_ref.as_ref(), &name, true);
            if matches!(
                classify_product(&child, child_ref.as_ref(), &name, &pn).0,
                Some(Level::MultiBranch) | Some(Level::Branch) | Some(Level::Segment)
            ) || publications_look_like_harness(&child, child_ref.as_ref())
            {
                return true;
            }
        }
        publications_look_like_harness(item, reference)
    }

    fn find_bundles(&mut self, item: &IDispatch, depth: usize) -> Vec<RawNode> {
        if depth > MAX_DEPTH || self.visited >= MAX_NODES {
            self.warnings
                .push("产品树层级过深或节点过多，更深处未继续查找几何线束".to_string());
            return Vec::new();
        }
        self.visited += 1;
        let reference = super::property_object(item, "ReferenceProduct").ok();
        let name = name_of(item, reference.as_ref());
        let part_number = product_number(item, reference.as_ref(), &name, true);
        let (level, elec) = classify_product(item, reference.as_ref(), &name, &part_number);
        self.note_trace(format!(
            "产品：名称={}，零件号={}，电气类型={:?}，判定={level:?}",
            name.trim(),
            part_number.trim(),
            elec
        ));
        match level {
            Some(Level::GeometricalBundle) => {
                return vec![self.read_geo(item, reference.as_ref(), &name, &part_number, depth)];
            }
            Some(Level::MultiBranch) => {
                let multi = self.read_multi(
                    item,
                    reference.as_ref(),
                    &name,
                    &part_number,
                    depth,
                    None,
                );
                return vec![
                    RawNode::new(Level::GeometricalBundle, "默认几何线束", "")
                        .with_children(vec![multi]),
                ];
            }
            Some(Level::Branch) | Some(Level::Segment) => return Vec::new(),
            None => {
                // 几何线束 / 多分支本身可能读不到电气属性，名字也被改掉。
                // 只要直接子件里出现了可识别的多分支、分支或束段，就把当前节点当几何线束继续读。
                if self.has_direct_harness_child(item) {
                    return vec![self.read_geo(item, reference.as_ref(), &name, &part_number, depth)];
                }
            }
        }
        let mut out = Vec::new();
        for child in product_children(item) {
            out.extend(self.find_bundles(&child, depth + 1));
        }
        out
    }

    fn read_geo(
        &mut self,
        item: &IDispatch,
        reference: Option<&IDispatch>,
        name: &str,
        part_number: &str,
        depth: usize,
    ) -> RawNode {
        let params = collect_param_map(item, reference);
        let mut children = Vec::new();
        for child in product_children(item) {
            self.collect_multis(&child, depth + 1, &params, &mut children);
        }
        // 几何线束 / 多分支的电气属性可能读不到，层级不能只靠它判定：
        // 把扫描到的 MultiBranch 保留，直挂的 Branch / Segment 收进默认分组。
        let mut leading_segments = Vec::new();
        let mut loose_branches = Vec::new();
        let mut multis = Vec::new();
        for node in children {
            match node.level {
                Level::MultiBranch => multis.push(node),
                Level::Branch => loose_branches.push(node),
                Level::Segment => leading_segments.push(node),
                Level::GeometricalBundle => {}
            }
        }
        if !leading_segments.is_empty() {
            loose_branches.push(
                RawNode::new(Level::Branch, "默认分支", "").with_children(leading_segments),
            );
        }
        if !loose_branches.is_empty() {
            let count = loose_branches
                .iter()
                .map(|branch| branch.children.len())
                .sum::<usize>();
            if let Some(multi) = multis
                .iter_mut()
                .rev()
                .find(|node| node.level == Level::MultiBranch && node.children.is_empty())
            {
                multi.children.extend(loose_branches);
            } else {
                multis.push(
                    RawNode::new(Level::MultiBranch, "默认多分支", "")
                        .with_children(loose_branches),
                );
            }
            self.note_trace(format!(
                "几何线束下直接挂着未归入多分支的分支/束段（共 {count} 个束段），已补默认分组"
            ));
        }
        let children = multis;
        if children.is_empty() {
            self.warnings.push(format!(
                "几何线束「{}」下面没有找到多分支（Multi-Branchable）产品节点",
                name.trim()
            ));
        }
        RawNode::new(Level::GeometricalBundle, name, part_number).with_children(children)
    }

    fn collect_multis(
        &mut self,
        item: &IDispatch,
        depth: usize,
        geo_params: &ParamMap,
        out: &mut Vec<RawNode>,
    ) {
        if depth > MAX_DEPTH || self.visited >= MAX_NODES {
            return;
        }
        self.visited += 1;
        let reference = super::property_object(item, "ReferenceProduct").ok();
        let name = name_of(item, reference.as_ref());
        let part_number = product_number(item, reference.as_ref(), &name, true);
        let (level, elec) = classify_product(item, reference.as_ref(), &name, &part_number);
        let level = level.or_else(|| {
            publications_look_like_harness(item, reference.as_ref())
                .then_some(Level::MultiBranch)
        });
        self.note_trace(format!(
            "几何线束子件：名称={}，零件号={}，电气类型={:?}，判定={level:?}",
            name.trim(),
            part_number.trim(),
            elec
        ));
        match level {
            Some(Level::MultiBranch) => {
                out.push(self.read_multi(
                    item,
                    reference.as_ref(),
                    &name,
                    &part_number,
                    depth,
                    Some(geo_params),
                ));
            }
            Some(Level::Segment) => {
                // CATIA 的 Product4 等模型把束段直接挂在几何线束下，中间没有多分支/分支节点。
                // 先保留束段，再由 read_geo 补一层分组，避免统计成 0 个束段。
                let mut seg_params = collect_param_map(item, reference.as_ref());
                seg_params.merge_missing(geo_params);
                let mut segment = RawNode::new(Level::Segment, &name, &part_number);
                self.read_segment_attrs(
                    item,
                    reference.as_ref(),
                    &name,
                    &seg_params,
                    &mut segment,
                );
                out.push(segment);
            }
            Some(Level::Branch) => {
                // 多分支本身识别不出（改名且读不到电气属性）时，它下面的分支会走到这里。
                let mut segments = Vec::new();
                for child in product_children(item) {
                    self.collect_segments(&child, depth + 1, geo_params, &mut segments);
                }
                out.push(
                    RawNode::new(Level::Branch, &name, &part_number).with_children(segments),
                );
            }
            Some(Level::GeometricalBundle) => {}
            None => {
                // 中间可能有产品分组节点，继续往下找（连接器等没有线束子件，不会命中）
                for child in product_children(item) {
                    self.collect_multis(&child, depth + 1, geo_params, out);
                }
            }
        }
    }

    fn read_multi(
        &mut self,
        item: &IDispatch,
        reference: Option<&IDispatch>,
        name: &str,
        part_number: &str,
        depth: usize,
        context: Option<&ParamMap>,
    ) -> RawNode {
        let mut params = collect_param_map(item, reference);
        if let Some(context) = context {
            params.merge_missing(context);
        }
        // CATIA 默认把多分支起成「几何束2-多分支2 (几何束2-多分支2.1)」：
        // 名称与零件号都去掉上级前缀和实例后缀，界面只留「多分支2」。
        let name = tidy_multi_name(name);
        let part_number = tidy_multi_name(part_number);
        let mut branches = Vec::new();
        let mut loose_segments = Vec::new();
        for child in product_children(item) {
            self.collect_branches(
                &child,
                depth + 1,
                &params,
                &mut branches,
                &mut loose_segments,
            );
        }
        if !loose_segments.is_empty() {
            branches.push(
                RawNode::new(Level::Branch, "默认分支", "").with_children(loose_segments),
            );
        }
        // CATIA EHI 把分支/束段的约束与电气属性平铺在产品参数里：
        // `…\约束\分支.1\参考指示符`、`…\约束\束段.1\直径/弯曲半径/长度/灵活性`。
        // 参数顺序就是树顺序：分支参数后面跟着它自己的束段参数。
        if branches.is_empty() {
            branches = self.read_branches_from_params(&params);
        }
        if branches.is_empty() {
            branches = self.read_branches_from_publications(item, reference, &params);
        }
        if branches.is_empty() {
            // 不在这里急着报错：几何线束下可能直接挂束段，由 read_geo 补默认分支后再统计。
            self.note_trace(format!(
                "多分支「{}」没有从产品子件、Publications 或 Part 参数约束读到分支/束段",
                name.trim()
            ));
        }
        RawNode::new(Level::MultiBranch, &name, &part_number).with_children(branches)
    }

    fn collect_branches(
        &mut self,
        item: &IDispatch,
        depth: usize,
        params: &ParamMap,
        out: &mut Vec<RawNode>,
        loose_segments: &mut Vec<RawNode>,
    ) {
        if depth > MAX_DEPTH || self.visited >= MAX_NODES {
            return;
        }
        self.visited += 1;
        let reference = super::property_object(item, "ReferenceProduct").ok();
        let name = name_of(item, reference.as_ref());
        let part_number = product_number(item, reference.as_ref(), &name, false);
        let (level, _) = classify_product(item, reference.as_ref(), &name, &part_number);
        match level {
            Some(Level::Branch) => {
                let mut segments = Vec::new();
                for child in product_children(item) {
                    self.collect_segments(&child, depth + 1, params, &mut segments);
                }
                out.push(
                    RawNode::new(Level::Branch, &name, &part_number).with_children(segments),
                );
            }
            Some(Level::Segment) => {
                // 束段可能直接挂在多分支下，或挂在名字识别不出的分组下：先收着，最后补默认分支。
                let mut segment = RawNode::new(Level::Segment, &name, &part_number);
                self.read_segment_attrs(item, reference.as_ref(), &name, params, &mut segment);
                loose_segments.push(segment);
            }
            Some(Level::MultiBranch) | Some(Level::GeometricalBundle) => {}
            None => {
                for child in product_children(item) {
                    self.collect_branches(&child, depth + 1, params, out, loose_segments);
                }
            }
        }
    }

    fn collect_segments(
        &mut self,
        item: &IDispatch,
        depth: usize,
        params: &ParamMap,
        out: &mut Vec<RawNode>,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        let reference = super::property_object(item, "ReferenceProduct").ok();
        let name = name_of(item, reference.as_ref());
        let part_number = product_number(item, reference.as_ref(), &name, false);
        let (level, _) = classify_product(item, reference.as_ref(), &name, &part_number);
        match level {
            Some(Level::Segment) => {
                let mut segment = RawNode::new(Level::Segment, &name, &part_number);
                self.read_segment_attrs(item, reference.as_ref(), &name, params, &mut segment);
                out.push(segment);
            }
            Some(Level::Branch) => {
                for child in product_children(item) {
                    self.collect_segments(&child, depth + 1, params, out);
                }
            }
            None => {
                // 允许穿过无名中间分组节点，避免多包一层装配就漏掉整棵束段。
                for child in product_children(item) {
                    self.collect_segments(&child, depth + 1, params, out);
                }
            }
            _ => {}
        }
    }

    /// 从 Part/Product 的电气约束参数重建分支与束段。
    ///
    /// 参数名形如 `几何束2-多分支2\约束\分支.1\参考指示符`、
    /// `几何束2-多分支2\约束\束段.1\直径`（英文环境为 `Constraints`）。
    /// 参数按树顺序排列：分支参数之后紧跟它下面的束段参数，据此归组。
    fn read_branches_from_params(&mut self, params: &ParamMap) -> Vec<RawNode> {
        let mut branches: Vec<RawNode> = Vec::new();
        let mut current_branch: Option<usize> = None;
        let mut segment_owner: Vec<(String, usize, usize)> = Vec::new();

        for (_key, raw, value) in &params.entries {
            // CATIA 不同版本的参数路径分隔符可能是 `\` 或 `/`，统一成 `\` 再拆。
            let raw = raw.trim().replace('/', "\\");
            let mut parts = raw.rsplit('\\');
            let Some(prop) = parts.next() else {
                continue;
            };
            let Some(item) = parts.next() else {
                continue;
            };
            let Some(group) = parts.next() else {
                continue;
            };
            let group_key = normalize_key(group);
            if !(group_key.contains("约束") || group_key.contains("constraint")) {
                continue;
            }
            let item = item.trim();
            let prop = prop.trim();
            match Level::classify(item) {
                Some(Level::Branch) => {
                    if let Some(index) = branches.iter().position(|b| b.name == item) {
                        current_branch = Some(index);
                    } else {
                        branches.push(RawNode::new(Level::Branch, item, ""));
                        current_branch = Some(branches.len() - 1);
                    }
                }
                Some(Level::Segment) => {
                    let (branch_index, child_index) =
                        if let Some(found) = segment_owner.iter().find(|(name, _, _)| name == item) {
                            (found.1, found.2)
                        } else {
                            let branch_index = match current_branch {
                                Some(index) => index,
                                None => {
                                    branches.push(RawNode::new(Level::Branch, "分支", ""));
                                    current_branch = Some(branches.len() - 1);
                                    branches.len() - 1
                                }
                            };
                            branches[branch_index]
                                .children
                                .push(RawNode::new(Level::Segment, item, ""));
                            let child_index = branches[branch_index].children.len() - 1;
                            segment_owner.push((item.to_string(), branch_index, child_index));
                            (branch_index, child_index)
                        };
                    let segment = &mut branches[branch_index].children[child_index];
                    let key = normalize_key(prop);
                    let number = value
                        .number
                        .or_else(|| value.text.trim().parse::<f64>().ok());
                    if key.contains("直径") || key.contains("diameter") {
                        if let Some(number) = number {
                            segment.diameter_mm = Some(number);
                        }
                    } else if key.contains("弯曲半径") || key.contains("bendradius") {
                        if let Some(number) = number {
                            segment.bend_radius_mm = Some(number);
                        }
                    } else if key == "长度" || key == "length" {
                        if let Some(number) = number {
                            segment.length_mm = Some(number);
                        }
                    } else if key.contains("灵活性") || key.contains("flexibility") {
                        let text = param_val_text(value);
                        if !text.is_empty() {
                            segment.flexibility = Some(text);
                        }
                    } else if key.contains("创造模式")
                        || key.contains("创建模式")
                        || key.contains("构造模式")
                        || key.contains("creationmode")
                        || key.contains("constructionmode")
                    {
                        let text = param_val_text(value);
                        if !text.is_empty() {
                            segment.creation_mode = Some(text);
                        }
                    }
                }
                _ => {}
            }
        }

        for branch in &branches {
            for segment in &branch.children {
                self.segments += 1;
                if segment.diameter_mm.is_some() {
                    self.got_diameter += 1;
                }
                if segment.bend_radius_mm.is_some() {
                    self.got_bend += 1;
                }
                if segment.length_mm.is_some() {
                    self.got_length += 1;
                }
                if segment.creation_mode.is_some() {
                    self.got_mode += 1;
                }
                if segment.flexibility.is_some() {
                    self.got_flex += 1;
                }
            }
        }
        let segments: usize = branches.iter().map(|b| b.children.len()).sum();
        if segments > 0 {
            self.note_trace(format!(
                "从 Part 参数约束读到 {} 个分支、{} 个束段（直径 {}/{}，弯曲半径 {}/{}，长度 {}/{}，灵活度 {}/{}，创造模式 {}/{}）",
                branches.len(),
                segments,
                self.got_diameter,
                segments,
                self.got_bend,
                segments,
                self.got_length,
                segments,
                self.got_flex,
                segments,
                self.got_mode,
                segments,
            ));
        }
        branches
    }

    fn read_branches_from_publications(
        &mut self,
        item: &IDispatch,
        reference: Option<&IDispatch>,
        params: &ParamMap,
    ) -> Vec<RawNode> {
        let (pubs, pub_log) = publication_collections(item, reference);
        if pubs.is_empty() {
            self.note_trace(format!(
                "Publications 取不到非空集合：{}",
                pub_log.join("；")
            ));
            return Vec::new();
        }
        let total: i32 = pubs
            .iter()
            .map(|(_, collection)| int_of(collection, "Count").unwrap_or(0).max(0))
            .sum();
        self.note_trace(format!(
            "Publications 共 {total} 个（{} 个来源：{}）",
            pubs.len(),
            pub_log.join("；")
        ));
        let entries = published_names(&pubs);
        let mut names_sample = Vec::new();
        let mut branches: Vec<RawNode> = Vec::new();
        let mut seen = 0usize;
        for (pub_name, pub_item) in entries.iter() {
            if names_sample.len() < 12 {
                names_sample.push(if pub_name.is_empty() {
                    "<空>".to_string()
                } else {
                    pub_name.clone()
                });
            }
            let Some(level) = Level::classify(pub_name) else {
                continue;
            };
            if !matches!(level, Level::Branch | Level::Segment) {
                continue;
            }
            seen += 1;
            let valuation = publication_value(pub_item);
            match level {
                Level::Branch => {
                    let pn = valuation
                        .as_ref()
                        .and_then(direct_part_number)
                        .unwrap_or_default();
                    branches.push(RawNode::new(Level::Branch, pub_name, pn));
                }
                Level::Segment => {
                    let pn = valuation
                        .as_ref()
                        .and_then(direct_part_number)
                        .unwrap_or_default();
                    let mut segment = RawNode::new(Level::Segment, pub_name, pn);
                    if let Some(feature) = valuation.as_ref() {
                        self.read_segment_attrs(
                            feature,
                            None,
                            pub_name,
                            params,
                            &mut segment,
                        );
                    } else {
                        self.record_empty_segment(pub_name, "Valuation 取不到对象");
                    }
                    if let Some(branch) = branches.last_mut() {
                        branch.children.push(segment);
                    } else {
                        // 没有先碰到 Branchable：按束段名推出所属分支，保证四层结构不丢段
                        let branch_name = implied_branch_name(pub_name);
                        let mut branch = RawNode::new(Level::Branch, branch_name, "");
                        branch.children.push(segment);
                        branches.push(branch);
                    }
                }
                _ => {}
            }
        }
        if !names_sample.is_empty() {
            self.note_trace(format!(
                "Publications 前几个：{}",
                names_sample.join("、")
            ));
        }
        if seen == 0 {
            self.note_trace(format!(
                "Publications 共 {total} 个，但没有 Branchable / Bundle Segment 发布的条目"
            ));
        }
        branches
    }

    fn record_empty_segment(&mut self, name: &str, reason: &str) {
        self.segments += 1;
        if self.empty_samples.len() < 3 {
            self.empty_samples.push(format!("{}（{reason}）", name.trim()));
        }
        self.note_trace(format!("{}：电气属性对象取不到（{reason}）", name.trim()));
    }

    fn read_segment_attrs(
        &mut self,
        obj: &IDispatch,
        reference: Option<&IDispatch>,
        name: &str,
        params: &ParamMap,
        segment: &mut RawNode,
    ) {
        self.segments += 1;
        let diameter = measure_attr(obj, reference, DIAMETER_NAMES, name, params, "直径");
        let bend = measure_attr(obj, reference, BEND_NAMES, name, params, "弯曲半径");
        let length = measure_attr(obj, reference, LENGTH_NAMES, name, params, "长度");
        let mode = text_attr(obj, reference, MODE_NAMES, name, params, "创造模式");
        let flex = text_attr(obj, reference, FLEX_NAMES, name, params, "灵活度");

        if diameter.is_some() {
            self.got_diameter += 1;
        }
        if bend.is_some() {
            self.got_bend += 1;
        }
        if length.is_some() {
            self.got_length += 1;
        }
        if mode.is_some() {
            self.got_mode += 1;
        }
        if flex.is_some() {
            self.got_flex += 1;
        }
        if diameter.is_none() && bend.is_none() && length.is_none() && mode.is_none() && flex.is_none()
        {
            self.record_empty_segment(name, "直接属性/Parameters 都未命中");
        } else if self.trace.len() < 3 {
            self.note_trace(format!(
                "{}：直径={:?}，弯曲半径={:?}，长度={:?}，模式={:?}，灵活度={:?}",
                name.trim(),
                diameter,
                bend,
                length,
                mode,
                flex
            ));
        }
        segment.diameter_mm = diameter;
        segment.bend_radius_mm = bend;
        segment.length_mm = length;
        segment.creation_mode = mode;
        segment.flexibility = flex;
    }
}

/// 产品层级：**电气属性 Type 优先**，其次才是产品名 / 零件号兜底。
/// 返回 `(判定层级, 读到的电气类型原文)`，后者写进诊断日志方便排查。
fn classify_product(
    item: &IDispatch,
    reference: Option<&IDispatch>,
    name: &str,
    part_number: &str,
) -> (Option<Level>, Option<String>) {
    let elec = product_electrical_type(item, reference);
    let level = elec
        .as_deref()
        .and_then(Level::classify)
        .or_else(|| Level::classify(&format!("{name} {part_number}")));
    (level, elec)
}

/// 读产品「属性 → 电气 → Type」（几何束 / 多段 / 分支 / 束段）。
///
/// 不同 CATIA 版本 / 界面语言下这个值的暴露方式不一样，按四条路都试一遍：
/// 产品对象直接属性 → 引用件直接属性 → 用户自定义属性（UserProps / UserRefProps）
/// → 参数表。只采取能认出线束层级的字符串，认不出的当没读到。
fn product_electrical_type(item: &IDispatch, reference: Option<&IDispatch>) -> Option<String> {
    if let Some(text) = direct_level_text(item) {
        return Some(text);
    }
    if let Some(reference) = reference {
        if let Some(text) = direct_level_text(reference) {
            return Some(text);
        }
    }
    if let Some(text) = user_prop_level(item) {
        return Some(text);
    }
    if let Some(reference) = reference {
        if let Some(text) = user_prop_level(reference) {
            return Some(text);
        }
    }
    let sources = parameter_collections(item, reference);
    for parameters in sources {
        let count = int_of(&parameters, "Count").unwrap_or(0).clamp(0, 2_000);
        for index in 1..=count {
            let Ok(param) = item_at(&parameters, index) else {
                continue;
            };
            let Some(name) = text_of(&param, "Name") else {
                continue;
            };
            let key = normalize_key(&name);
            let looks_type = key.contains("type") && (key.contains("elec") || key.contains("harn"));
            if !looks_type {
                continue;
            }
            for field in ["ValueAsString", "Value"] {
                if let Ok(value) = invoke(&param, field, DISPATCH_PROPERTYGET, Vec::new()) {
                    if let Some(text) = text_from_variant(&value, 0) {
                        if Level::classify(&text).is_some() {
                            return Some(text);
                        }
                    }
                }
            }
        }
    }
    None
}

fn direct_level_text(obj: &IDispatch) -> Option<String> {
    for name in PRODUCT_TYPE_NAMES {
        for flags in [DISPATCH_PROPERTYGET, DISPATCH_METHOD] {
            if let Ok(value) = invoke(obj, name, flags, Vec::new()) {
                if let Some(text) = text_from_variant(&value, 0) {
                    if Level::classify(&text).is_some() {
                        return Some(text);
                    }
                }
            }
        }
    }
    None
}

fn user_prop_level(obj: &IDispatch) -> Option<String> {
    for collection in ["UserProps", "UserRefProps"] {
        let Ok(props) = super::property_object(obj, collection) else {
            continue;
        };
        let count = int_of(&props, "Count").unwrap_or(0).clamp(0, 500);
        for index in 1..=count {
            let Ok(prop) = item_at(&props, index) else {
                continue;
            };
            let prop_name = text_of(&prop, "Name").unwrap_or_default();
            let key = normalize_key(&prop_name);
            let looks_type = key.contains("type")
                || key.contains("类型")
                || key.contains("电气")
                || (key.contains("elec") && key.contains("level"));
            if !looks_type {
                continue;
            }
            if let Ok(value) = invoke(&prop, "Value", DISPATCH_PROPERTYGET, Vec::new()) {
                if let Some(text) = text_from_variant(&value, 0) {
                    if Level::classify(&text).is_some() {
                        return Some(text);
                    }
                }
            }
        }
    }
    None
}

/// `Publications` 里是否有 Branchable / Bundle Segment 发布项 —— 多分支的 CATPart
/// 参考件即使名字被改过，也能靠这个认出它是多分支。
fn publications_look_like_harness(item: &IDispatch, reference: Option<&IDispatch>) -> bool {
    let pubs = publications_of(item, reference);
    published_names(&pubs).iter().any(|(name, _)| {
        matches!(
            Level::classify(name),
            Some(Level::Branch) | Some(Level::Segment)
        )
    })
}

fn product_children(item: &IDispatch) -> Vec<IDispatch> {
    let Ok(products) = super::property_object(item, "Products") else {
        return Vec::new();
    };
    let count = int_of(&products, "Count").unwrap_or(0).clamp(0, 5_000);
    let mut out = Vec::with_capacity(count as usize);
    for index in 1..=count {
        if let Ok(child) = item_at(&products, index) {
            out.push(child);
        }
    }
    out
}

/// 产品零件号：自身 `PartNumber` → 引用件 `PartNumber` →（可选）文件名去后缀。
fn product_number(
    item: &IDispatch,
    reference: Option<&IDispatch>,
    _name: &str,
    allow_stem: bool,
) -> String {
    if let Some(text) = text_of(item, "PartNumber") {
        let text = text.trim();
        if !text.is_empty() {
            return text.to_string();
        }
    }
    if let Some(reference) = reference {
        if let Some(text) = text_of(reference, "PartNumber") {
            let text = text.trim();
            if !text.is_empty() {
                return text.to_string();
            }
        }
        if allow_stem {
            if let Some(stem) = file_stem_of(reference) {
                return stem;
            }
        }
    }
    if allow_stem {
        if let Some(stem) = master_path_stem(item) {
            return stem;
        }
    }
    String::new()
}

/// 发布特征自身的零件号：只认直接 `PartNumber`，读不到就空着（界面用示例名称）。
fn direct_part_number(feature: &IDispatch) -> Option<String> {
    let text = text_of(feature, "PartNumber")?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// `Bundle Segment1.2` / `Bundle Segment1` → `Branchable1`（没有 Branch 发布时的兜底）。
fn implied_branch_name(segment_name: &str) -> String {
    let mut digits = String::new();
    for ch in segment_name.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    if digits.is_empty() {
        "分支".to_string()
    } else {
        format!("Branchable{digits}")
    }
}

// ------------------------------------------------------------------ Publications

/// 多分支显示名：去掉「几何束2-」这种上级前缀和「 (几何束2-多分支2.1)」实例后缀。
fn tidy_multi_name(raw: &str) -> String {
    let base = raw.trim();
    // 先去掉 CATIA 树里跟在名字后面的实例括号；括号里可能还有空格
    let base = match base.find(" (") {
        Some(cut) => base[..cut].trim(),
        None => base,
    };
    // 「几何束2-多分支2」→「多分支2」（右半边仍然是多分支才切，避免误切自定义名）
    for sep in ['-', '/'] {
        if let Some((_, right)) = base.rsplit_once(sep) {
            let right = right.trim();
            if Level::classify(right) == Some(Level::MultiBranch) {
                return right.to_string();
            }
        }
    }
    base.to_string()
}

fn publications_of(item: &IDispatch, reference: Option<&IDispatch>) -> Vec<(String, IDispatch)> {
    publication_collections(item, reference).0
}

/// 依次探测 Publications 挂在哪儿，把**所有**非空集合都收回来。
///
/// 不只读 `item.Publications`：实机上产品自己的 Publications 可能只有
/// 段端点 / 柔性曲线 / 点这些底层发布，分支 / 束段挂在引用产品或其 Part 的
/// Publications 里；只取第一个非空集合就会漏掉整棵分支树。
fn publication_collections(
    item: &IDispatch,
    reference: Option<&IDispatch>,
) -> (Vec<(String, IDispatch)>, Vec<String>) {
    let mut log: Vec<String> = Vec::new();
    let mut found: Vec<(String, IDispatch)> = Vec::new();
    let probe = |label: &str, owner: &IDispatch, log: &mut Vec<String>, found: &mut Vec<(String, IDispatch)>| {
        match invoke(owner, "Publications", DISPATCH_PROPERTYGET, Vec::new())
            .or_else(|_| invoke(owner, "Publications", DISPATCH_METHOD, Vec::new()))
        {
            Ok(value) => match dispatch_from_variant(&value) {
                Ok(collection) => {
                    let count = int_of(&collection, "Count").unwrap_or(-1);
                    log.push(format!("{label}.Publications 取到，Count={count}"));
                    if count > 0 {
                        found.push((label.to_string(), collection));
                    }
                }
                Err(_) => log.push(format!("{label}.Publications 不是对象")),
            },
            Err(error) => log.push(format!("{label}.Publications 失败：{error}")),
        }
    };

    probe("产品", item, &mut log, &mut found);
    let mut refs: Vec<(&str, IDispatch)> = Vec::new();
    if let Some(reference) = reference {
        refs.push(("引用产品", reference.clone()));
    }
    if let Ok(own_ref) = super::property_object(item, "ReferenceProduct") {
        let duplicate = reference.is_some_and(|r| std::ptr::eq(r, &own_ref));
        if !duplicate {
            refs.push(("自取引用产品", own_ref));
        }
    }
    for (label, reference) in refs.iter() {
        probe(label, reference, &mut log, &mut found);
        // 引用件的 Part 对象：ReferenceProduct.Parent.Part
        let mut current: Option<IDispatch> = Some(reference.clone());
        for depth in 0..3 {
            let Some(product) = current else {
                break;
            };
            let Ok(parent) = super::property_object(&product, "Parent") else {
                break;
            };
            if let Ok(part) = super::property_object(&parent, "Part") {
                probe(
                    &format!("{label}.Parent{depth}..Part"),
                    &part,
                    &mut log,
                    &mut found,
                );
                // PartDocument 的根 Product：分支 / 束段有时只发布在它身上
                if let Ok(root_product) = super::property_object(&parent, "Product") {
                    probe(
                        &format!("{label}.Parent{depth}..Product"),
                        &root_product,
                        &mut log,
                        &mut found,
                    );
                }
                let part_names = part_tree_names(&part);
                if !part_names.is_empty() {
                    log.push(format!(
                        "{label}.Parent{depth}..Part 特征：{}",
                        part_names.join("、")
                    ));
                }
            } else if let Ok(root_product) = super::property_object(&parent, "Product") {
                probe(
                    &format!("{label}.Parent{depth}..Product"),
                    &root_product,
                    &mut log,
                    &mut found,
                );
            }
            current = Some(parent);
        }
    }
    (found, log)
}

/// 列出 Part 下的 Body / HybridBody / 特征名，诊断分支与束段到底挂在哪个容器里。
fn part_tree_names(part: &IDispatch) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(bodies) = super::property_object(part, "Bodies") {
        let count = int_of(&bodies, "Count").unwrap_or(0).clamp(0, 200);
        for index in 1..=count {
            if let Ok(body) = item_at(&bodies, index) {
                if let Some(name) = text_of(&body, "Name") {
                    let mut line = format!("Body:{}", name.trim());
                    if let Ok(shapes) = super::property_object(&body, "Shapes") {
                        let shape_count = int_of(&shapes, "Count").unwrap_or(0).clamp(0, 200);
                        let mut shape_names = Vec::new();
                        for shape_index in 1..=shape_count {
                            if let Ok(shape) = item_at(&shapes, shape_index) {
                                if let Some(shape_name) = text_of(&shape, "Name") {
                                    shape_names.push(shape_name.trim().to_string());
                                }
                            }
                        }
                        if !shape_names.is_empty() {
                            line.push_str(&format!("[{}]", shape_names.join("/")));
                        }
                    }
                    out.push(line);
                }
            }
        }
    }
    if let Ok(hybrid_bodies) = super::property_object(part, "HybridBodies") {
        collect_hybrid_body_names(&hybrid_bodies, 0, &mut out);
    }
    out.truncate(120);
    out
}

fn collect_hybrid_body_names(collection: &IDispatch, depth: usize, out: &mut Vec<String>) {
    if depth > 3 || out.len() >= 120 {
        return;
    }
    let count = int_of(collection, "Count").unwrap_or(0).clamp(0, 300);
    for index in 1..=count {
        if out.len() >= 120 {
            return;
        }
        let Ok(body) = item_at(collection, index) else {
            continue;
        };
        let body_name = text_of(&body, "Name").unwrap_or_default();
        let mut lines = Vec::new();
        if let Ok(shapes) = super::property_object(&body, "HybridShapes") {
            let shape_count = int_of(&shapes, "Count").unwrap_or(0).clamp(0, 300);
            for shape_index in 1..=shape_count {
                if let Ok(shape) = item_at(&shapes, shape_index) {
                    if let Some(name) = text_of(&shape, "Name") {
                        lines.push(format!("Shape:{}", name.trim()));
                    }
                }
            }
        }
        if let Ok(children) = super::property_object(&body, "HybridBodies") {
            let child_count = int_of(&children, "Count").unwrap_or(0).clamp(0, 100);
            for child_index in 1..=child_count {
                if let Ok(child) = item_at(&children, child_index) {
                    if let Some(name) = text_of(&child, "Name") {
                        lines.push(format!("SubBody:{}", name.trim()));
                    }
                }
            }
        }
        out.push(format!("HybridBody:{}[{}]", body_name.trim(), lines.join("/")));
    }
}

/// 全部 Publications 里的发布项名字（跨多个集合合并，按名字去重）。
fn published_names(collections: &[(String, IDispatch)]) -> Vec<(String, IDispatch)> {
    let mut out: Vec<(String, IDispatch)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (_, collection) in collections {
        let count = int_of(collection, "Count").unwrap_or(0).clamp(0, 5_000);
        for index in 1..=count {
            let Ok(pub_item) = item_at(collection, index) else {
                continue;
            };
            let pub_name = text_of(&pub_item, "Name")
                .map(|name| name.trim().to_string())
                .unwrap_or_default();
            if pub_name.is_empty() || seen.contains(&pub_name) {
                continue;
            }
            seen.push(pub_name.clone());
            out.push((pub_name, pub_item));
        }
    }
    out
}

fn dispatch_from_variant(value: &VARIANT) -> Result<IDispatch, String> {
    unsafe {
        let raw = &*value.Anonymous.Anonymous;
        if !raw.vt.contains(VT_DISPATCH) {
            return Err("变体不是对象".to_string());
        }
        // pdispVal 在 ManuallyDrop 里：先按引用取再 clone
        let dispatch: &Option<IDispatch> = &raw.Anonymous.pdispVal;
        dispatch
            .clone()
            .ok_or_else(|| "对象变体为空".to_string())
    }
}

fn publication_value(pub_item: &IDispatch) -> Option<IDispatch> {
    if let Ok(object) = super::property_object(pub_item, "Valuation") {
        return Some(object);
    }
    if let Ok(object) = super::property_object(pub_item, "Value") {
        return Some(object);
    }
    for method in ["GetValuation", "ValuationObject"] {
        if let Ok(value) = invoke(pub_item, method, DISPATCH_METHOD, Vec::new()) {
            if let Some(object) = variant_object(&value) {
                return Some(object);
            }
        }
    }
    None
}

fn variant_object(value: &VARIANT) -> Option<IDispatch> {
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if !inner.vt.contains(VT_DISPATCH) {
            return None;
        }
        let dispatch: &Option<IDispatch> = &inner.Anonymous.pdispVal;
        dispatch.clone()
    }
}

// ------------------------------------------------------------------ 属性读取

#[derive(Clone, Debug)]
struct ParamVal {
    text: String,
    number: Option<f64>,
}

#[derive(Default)]
struct ParamMap {
    entries: Vec<(String, String, ParamVal)>,
}

impl ParamMap {
    /// 合并另一份参数表：只补充当前表里没有的条目，保留自身参数优先级。
    fn merge_missing(&mut self, other: &ParamMap) {
        for (key, raw, value) in &other.entries {
            if self
                .entries
                .iter()
                .any(|(k, r, _)| k == key && r == raw)
            {
                continue;
            }
            self.entries.push((key.clone(), raw.clone(), value.clone()));
        }
    }

    fn lookup(&self, segment: &str, tokens: &[&str]) -> Option<&ParamVal> {
        let seg_key = normalize_key(segment);
        let token_keys: Vec<String> = tokens.iter().map(|token| normalize_key(token)).collect();
        let mut loose: Option<&ParamVal> = None;
        let mut loose_count = 0usize;
        for (key, _raw, value) in &self.entries {
            if !token_keys.iter().any(|token| key.contains(token)) {
                continue;
            }
            if !seg_key.is_empty() && key.contains(&seg_key) {
                return Some(value);
            }
            loose = Some(value);
            loose_count += 1;
        }
        if loose_count == 1 {
            loose
        } else {
            None
        }
    }
}

fn normalize_key(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn param_val_text(value: &ParamVal) -> String {
    let text = value.text.trim();
    if !text.is_empty() {
        return text.to_string();
    }
    match value.number {
        Some(number) if (number.fract()).abs() < 1e-9 => format!("{}", number.trunc()),
        Some(number) => format!("{number}"),
        None => String::new(),
    }
}

fn collect_param_map(item: &IDispatch, reference: Option<&IDispatch>) -> ParamMap {
    let sources = parameter_collections(item, reference);
    if sources.is_empty() {
        return ParamMap::default();
    }
    let mut map = ParamMap::default();
    for source in sources {
        let count = int_of(&source, "Count").unwrap_or(0).clamp(0, 3_000);
        for index in 1..=count {
            let Ok(param) = item_at(&source, index) else {
                continue;
            };
            let Some(name) = text_of(&param, "Name") else {
                continue;
            };
            let name = name.trim().to_string();
            if name.is_empty() {
                continue;
            }
            let key = normalize_key(&name);
            let text = text_of(&param, "ValueAsString").unwrap_or_default();
            let number = invoke(&param, "Value", DISPATCH_PROPERTYGET, Vec::new())
                .ok()
                .and_then(|value| scalar_number(&value, 0));
            // Product / ReferenceProduct / Part 的 Parameters 可能是同一份或互补的：
            // 同名同值只留一份；某一处是空壳（没有 Value）时用后面的来源补值。
            if let Some(existing) = map
                .entries
                .iter_mut()
                .find(|(k, raw, _)| *k == key && *raw == name)
            {
                if existing.2.text.trim().is_empty() && existing.2.number.is_none() {
                    existing.2 = ParamVal { text, number };
                }
                continue;
            }
            map.entries.push((
                key,
                name,
                ParamVal { text, number },
            ));
        }
    }
    map
}

/// 收集 Product 本身、ReferenceProduct、ReferenceProduct.Parent.Part 三处 Parameters。
/// 以前拿到第一个就返回；嵌套装配里 Product.Parameters 可能不含约束参数，必须合并。
fn parameter_collections(item: &IDispatch, reference: Option<&IDispatch>) -> Vec<IDispatch> {
    let mut out = Vec::new();
    if let Ok(parameters) = super::property_object(item, "Parameters") {
        out.push(parameters);
    }
    if let Some(reference) = reference {
        if let Ok(parameters) = super::property_object(reference, "Parameters") {
            out.push(parameters);
        }
        if let Ok(parent) = super::property_object(reference, "Parent") {
            if let Ok(part) = super::property_object(&parent, "Part") {
                if let Ok(parameters) = super::property_object(&part, "Parameters") {
                    out.push(parameters);
                }
            }
        }
    }
    out
}

/// 对象本身 + 引用件的直接属性、对象 Parameters、零件根 Parameters 四路探测。
fn measure_attr(
    obj: &IDispatch,
    reference: Option<&IDispatch>,
    names: &[&str],
    segment: &str,
    params: &ParamMap,
    label: &str,
) -> Option<f64> {
    if let Some(value) = direct_measure(obj, names) {
        return Some(value);
    }
    if let Some(reference) = reference {
        if let Some(value) = direct_measure(reference, names) {
            return Some(value);
        }
    }
    if let Some(value) = param_measure(obj, names) {
        return Some(value);
    }
    if let Some(value) = param_measure_from_map(params, segment, names) {
        return Some(value);
    }
    let _ = label;
    None
}

fn text_attr(
    obj: &IDispatch,
    reference: Option<&IDispatch>,
    names: &[&str],
    segment: &str,
    params: &ParamMap,
    label: &str,
) -> Option<String> {
    if let Some(value) = direct_text(obj, names) {
        return Some(value);
    }
    if let Some(reference) = reference {
        if let Some(value) = direct_text(reference, names) {
            return Some(value);
        }
    }
    if let Some(value) = param_text(obj, names) {
        return Some(value);
    }
    if let Some(value) = params.lookup(segment, names) {
        let text = value.text.trim();
        if !text.is_empty() {
            return Some(text.to_string());
        }
        if let Some(number) = value.number {
            return Some(format_number(number));
        }
    }
    let _ = label;
    None
}

fn direct_measure(obj: &IDispatch, names: &[&str]) -> Option<f64> {
    for name in names {
        for flags in [DISPATCH_PROPERTYGET, DISPATCH_METHOD] {
            if let Ok(value) = invoke(obj, name, flags, Vec::new()) {
                if let Some(number) = measure_from_variant(&value, 0) {
                    return Some(number);
                }
            }
        }
    }
    None
}

fn direct_text(obj: &IDispatch, names: &[&str]) -> Option<String> {
    for name in names {
        for flags in [DISPATCH_PROPERTYGET, DISPATCH_METHOD] {
            if let Ok(value) = invoke(obj, name, flags, Vec::new()) {
                if let Some(text) = text_from_variant(&value, 0) {
                    return Some(text);
                }
            }
        }
    }
    None
}

fn param_measure(obj: &IDispatch, names: &[&str]) -> Option<f64> {
    let parameters = super::property_object(obj, "Parameters").ok()?;
    for name in names {
        if let Some(param) = param_by_name(&parameters, name) {
            if let Ok(value) = invoke(&param, "Value", DISPATCH_PROPERTYGET, Vec::new()) {
                if let Some(number) = measure_from_variant(&value, 0) {
                    return Some(number);
                }
            }
            if let Some(text) = text_of(&param, "ValueAsString") {
                if let Some(number) = parse_measure_mm(&text) {
                    return Some(number);
                }
            }
        }
    }
    None
}

fn param_text(obj: &IDispatch, names: &[&str]) -> Option<String> {
    let parameters = super::property_object(obj, "Parameters").ok()?;
    for name in names {
        if let Some(param) = param_by_name(&parameters, name) {
            if let Some(text) = text_of(&param, "ValueAsString") {
                let text = text.trim();
                if !text.is_empty() {
                    return Some(text.to_string());
                }
            }
            if let Ok(value) = invoke(&param, "Value", DISPATCH_PROPERTYGET, Vec::new()) {
                if let Some(text) = text_from_variant(&value, 0) {
                    return Some(text);
                }
            }
        }
    }
    None
}

fn param_by_name(parameters: &IDispatch, name: &str) -> Option<IDispatch> {
    for method in ["Item", "GetItem"] {
        let Ok(value) = invoke(
            parameters,
            method,
            DISPATCH_METHOD | DISPATCH_PROPERTYGET,
            vec![super::var_bstr(name)],
        ) else {
            continue;
        };
        if let Some(object) = variant_object(&value) {
            return Some(object);
        }
    }
    None
}

fn param_measure_from_map(params: &ParamMap, segment: &str, names: &[&str]) -> Option<f64> {
    let value = params.lookup(segment, names)?;
    let text = value.text.trim();
    if !text.is_empty() {
        if let Some(number) = parse_measure_mm(text) {
            return Some(number);
        }
    }
    value.number.map(|number| number * 1000.0)
}

fn measure_from_variant(value: &VARIANT, depth: usize) -> Option<f64> {
    if depth > 2 {
        return None;
    }
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if inner.vt.contains(VT_R8) {
            return Some(inner.Anonymous.dblVal * 1000.0);
        }
        if inner.vt.contains(VT_R4) {
            return Some(f64::from(inner.Anonymous.fltVal) * 1000.0);
        }
        if inner.vt.contains(VT_I4) {
            return Some(f64::from(inner.Anonymous.lVal) * 1000.0);
        }
        if inner.vt.contains(VT_I2) {
            return Some(f64::from(inner.Anonymous.iVal) * 1000.0);
        }
        if inner.vt.contains(VT_BSTR) {
            let text = inner.Anonymous.bstrVal.to_string();
            return parse_measure_mm(&text);
        }
        if inner.vt.contains(VT_DISPATCH) {
            let dispatch: &Option<IDispatch> = &inner.Anonymous.pdispVal;
            let object = dispatch.clone()?;
            for name in ["ValueAsString", "Value"] {
                if let Ok(nested) = invoke(&object, name, DISPATCH_PROPERTYGET, Vec::new()) {
                    if let Some(number) = measure_from_variant(&nested, depth + 1) {
                        return Some(number);
                    }
                }
            }
        }
    }
    None
}

fn text_from_variant(value: &VARIANT, depth: usize) -> Option<String> {
    if depth > 2 {
        return None;
    }
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if inner.vt.contains(VT_BSTR) {
            let text = inner.Anonymous.bstrVal.to_string();
            let text = text.trim();
            return (!text.is_empty()).then(|| text.to_string());
        }
        if inner.vt.contains(VT_R8) {
            return Some(format_number(inner.Anonymous.dblVal));
        }
        if inner.vt.contains(VT_R4) {
            return Some(format_number(f64::from(inner.Anonymous.fltVal)));
        }
        if inner.vt.contains(VT_I4) {
            return Some(inner.Anonymous.lVal.to_string());
        }
        if inner.vt.contains(VT_DISPATCH) {
            let dispatch: &Option<IDispatch> = &inner.Anonymous.pdispVal;
            let object = dispatch.clone()?;
            for name in ["ValueAsString", "Value"] {
                if let Ok(nested) = invoke(&object, name, DISPATCH_PROPERTYGET, Vec::new()) {
                    if let Some(text) = text_from_variant(&nested, depth + 1) {
                        return Some(text);
                    }
                }
            }
        }
    }
    None
}

/// 只用于参数表的 `Value`：返回原始数值（不做米→毫米换算）。
fn scalar_number(value: &VARIANT, depth: usize) -> Option<f64> {
    if depth > 2 {
        return None;
    }
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if inner.vt.contains(VT_R8) {
            return Some(inner.Anonymous.dblVal);
        }
        if inner.vt.contains(VT_R4) {
            return Some(f64::from(inner.Anonymous.fltVal));
        }
        if inner.vt.contains(VT_I4) {
            return Some(f64::from(inner.Anonymous.lVal));
        }
        if inner.vt.contains(VT_I2) {
            return Some(f64::from(inner.Anonymous.iVal));
        }
        if inner.vt.contains(VT_BSTR) {
            return inner.Anonymous.bstrVal.to_string().trim().parse::<f64>().ok();
        }
        if inner.vt.contains(VT_DISPATCH) {
            let dispatch: &Option<IDispatch> = &inner.Anonymous.pdispVal;
            let object = dispatch.clone()?;
            let nested = invoke(&object, "Value", DISPATCH_PROPERTYGET, Vec::new()).ok()?;
            return scalar_number(&nested, depth + 1);
        }
    }
    None
}

/// 文本数值 → mm（兼容 `8mm` / `0.008 m` / `10`）：
/// 显式单位按单位换算；**裸数字按 mm**（CATIA 显示的 `ValueAsString` 通常已经是
/// 毫米）；对象 `Value` 那种纯数值走 `measure_from_variant`，按 SI 米 ×1000。
fn parse_measure_mm(text: &str) -> Option<f64> {
    let trimmed = text.trim().to_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let split = trimmed
        .char_indices()
        .find(|(_, ch)| !(ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+' | 'e')))
        .map(|(index, _)| index)
        .unwrap_or(trimmed.len());
    let number: f64 = trimmed[..split].parse().ok()?;
    let unit = trimmed[split..].trim();
    let mm = if unit.starts_with("mm") || unit.contains("毫米") {
        number
    } else if unit.starts_with("cm") || unit.contains("厘米") {
        number * 10.0
    } else if unit == "in" || unit == "inch" || unit == "\"" || unit.contains("英寸") {
        number * 25.4
    } else if unit == "m" || unit.starts_with('m') || unit.contains('米') {
        number * 1000.0
    } else {
        number
    };
    mm.is_finite().then_some(mm)
}

fn format_number(number: f64) -> String {
    if (number - number.round()).abs() < 1e-9 {
        format!("{}", number.round() as i64)
    } else {
        let text = format!("{number:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
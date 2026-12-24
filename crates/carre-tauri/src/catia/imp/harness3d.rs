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
//! * 电气属性（直径 / 弯曲半径 / 长度 / 灵活度）从三个地方探测：
//!   对象直接属性 → 对象 `Parameters` → 多分支零件根参数表。读不到就留空并在
//!   警告里报告缺了哪几项，**绝不编造值**。
//!
//! 同步 COM 调用，调用方必须在后台线程（见 `commands/harness3d.rs`）。

use std::collections::BTreeMap;

use windows::Win32::System::Com::{IDispatch, DISPATCH_METHOD, DISPATCH_PROPERTYGET};
use windows::Win32::System::Variant::{
    VARIANT, VT_BSTR, VT_DISPATCH, VT_I2, VT_I4, VT_R4, VT_R8,
};

use carre_core::harness3d::{Level, RawNode};

use crate::catia::Harness3DSnapshot;

use super::bom::{
    file_stem_of, int_of, invoke, item_at, master_path_stem, name_of, text_of, var_dispatch,
};

const MAX_DEPTH: usize = 16;
const MAX_NODES: usize = 20_000;

const DIAMETER_NAMES: &[&str] = &[
    "Elec_Diameter",
    "Elec_DiameterOUT",
    "Elec_Computed_Diameter",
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

/// 点选读取：只读 CATIA 当前选择集里选中的对象，并按四层结构包一层
/// 「已选分支」的几何线束 / 多分支，方便前端复用同一套节点与长度汇总。
///
/// 各层级的语义：
/// * 几何线束 / 多分支（如「底盘线」）：读它下面的全部产品子件；
/// * 分支：读整条分支（它下面的全部束段）；
/// * 束段：**只读选中的那几段**，挂回它真正所属的分支下面，同分支里没选的
///   束段不出现，长度也只汇总选中的束段。
///
/// 选中的对象可能是 Product，也可能是 Part 里的 Branchable / Bundle Segment
/// 特征（不同 CATIA 版本、不同树节点给出来的 `SelectedObject.Value` 不一样）。
/// 束段的电气属性不在束段特征自己身上，而在所属多分支 / 分支产品的约束参数表里
/// （`…\约束\束段.1\直径`），所以点选束段时要顺着 `LeafProduct` / `Parent` 找到
/// 上级产品，从参数表里按名字只挑出选中的那一段。
pub fn read_selected() -> Result<Harness3DSnapshot, String> {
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
            "当前激活的是「{what}」，不是产品（.CATProduct）。\n点选分支要在几何线束所在的装配文档里进行。"
        ));
    }
    let selection = super::property_object(&doc, "Selection")
        .map_err(|_| "当前产品文档读不到选择集（Selection）".to_string())?;
    let count = int_of(&selection, "Count").unwrap_or(0).clamp(0, 5_000);
    if count == 0 {
        return Err(
            "CATIA 里还没有选中对象。\n在规格树里按住 Ctrl / Shift 多选分支、多分支或束段，再点「读取选中」。"
                .to_string(),
        );
    }

    let mut walk = Walk::default();
    let mut picked = PickBranches::default();
    let mut seen: Vec<String> = Vec::new();
    let mut seen_objects: Vec<String> = Vec::new();
    let mut param_cache = ParamCache::default();
    let fallback_geo = carre_core::bom::document_stem(&file);

    // 鼠标点分支时选择项会被 CATIA 报成所属「多分支」产品；先按子树电气属性
    // 反查究竟选了哪些分支，避免把同一多分支下的全部分支都读出来。
    let (branch_choices, choice_notes) =
        resolve_branch_choices(&selection, count, &fallback_geo, &mut param_cache);
    for note in choice_notes {
        walk.note_trace(note);
    }

    // CATIA 规格树里的束段节点在选择集中是 `ElectricalAttributeAccess`，对象的
    // `Name` 只是自动编号（`CATIAElectricalAttributeAccessN`），树上的真实名字
    // （`束段.1`）读不到。这里先通过 `Selection.Search` 把编号映射回束段名，并恢复
    // 用户原来的选择；只有选中了这类对象时才会动选择集。
    let (access_segment_names, access_leaf_products, mapping_notes) =
        resolve_electrical_access_names(&selection, count);
    for note in mapping_notes {
        walk.note_trace(note);
    }

    for index in 1..=count {
        let Ok(selected_item) = item_at(&selection, index) else {
            walk.warnings.push(format!("选择集第 {index} 项取不到对象，已跳过"));
            continue;
        };
        let selected_value = selected_value_object(&selected_item);
        let access_name = selected_value
            .as_ref()
            .and_then(|value| electrical_access_name(&selected_item, value));
        let (
            obj,
            is_product,
            reference,
            name,
            part_number,
            level,
            elec,
            params,
            object_key,
        ) = if let Some(access_name) = access_name.as_deref() {
            // 选中的是束段对应的 `ElectricalAttributeAccess`：拿映射回来的真实束段名，
            // 参数表从搜索前捕获的 `LeafProduct`（所属多分支产品实例）祖先链上取。
            let Some(segment_name) = access_segment_names.get(access_name) else {
                walk.warnings.push(format!(
                    "已选中束段（{access_name}），但没能从模型里定位到它在规格树里的名称，已跳过；请确认该束段已展开/计算。"
                ));
                continue;
            };
            let Some(value_obj) = selected_value.clone() else {
                walk.warnings.push(format!("选择集第 {index} 项取不到束段对象，已跳过"));
                continue;
            };
            let leaf = access_leaf_products
                .get(access_name)
                .cloned()
                .or_else(|| leaf_product_of(&selected_item));
            let leaf_reference = leaf
                .as_ref()
                .and_then(|leaf| super::property_object(leaf, "ReferenceProduct").ok());
            let params = match &leaf {
                Some(leaf) => ancestor_param_map(leaf, leaf_reference.as_ref()),
                None => ParamMap::default(),
            };
            (
                value_obj,
                false,
                None,
                segment_name.clone(),
                String::new(),
                Some(Level::Segment),
                None,
                params,
                None,
            )
        } else {
            let Some(obj) = selected_object_dispatch(&selected_item) else {
                walk.warnings.push(format!("选择集第 {index} 项不是可读取的对象，已跳过"));
                continue;
            };
            let is_product = is_product_dispatch(&obj);
            let reference = if is_product {
                super::property_object(&obj, "ReferenceProduct").ok()
            } else {
                None
            };
            let name = if is_product {
                name_of(&obj, reference.as_ref())
            } else {
                text_of(&obj, "Name").unwrap_or_default()
            };
            let name = name.trim().to_string();
            let part_number = if is_product {
                product_number(&obj, reference.as_ref(), &name, false)
            } else {
                text_of(&obj, "PartNumber").unwrap_or_default().trim().to_string()
            };
            let (level, elec) = if is_product {
                classify_product(&obj, reference.as_ref(), &name, &part_number)
            } else {
                (
                    Level::classify(&format!("{name} {part_number}")),
                    None,
                )
            };
            let object_key = if is_product {
                Some(product_identity_key(&obj))
            } else {
                None
            };
            let params = match &object_key {
                Some(key) => param_cache.ancestor(&obj, reference.as_ref(), key),
                None => ancestor_param_map(&obj, reference.as_ref()),
            };
            (
                obj,
                is_product,
                reference,
                name,
                part_number,
                level,
                elec,
                params,
                object_key,
            )
        };
        if let Some(key) = &object_key {
            if seen_objects.iter().any(|item| item == key) {
                continue;
            }
            seen_objects.push(key.clone());
        }
        walk.note_trace(format!(
            "选中对象：名称={name}，零件号={part_number}，是否产品={is_product}，电气类型={elec:?}，判定={level:?}"
        ));

        match level {
            Some(Level::GeometricalBundle) => {
                // 选中的是几何线束：把下面所有多分支 / 分支都读出来，并保留真实名称。
                let src_key = format!("geo-src|{}|{}", name, part_number);
                if seen.iter().any(|item| item == &src_key) {
                    continue;
                }
                seen.push(src_key);
                let geo = walk.read_geo(&obj, reference.as_ref(), &name, &part_number, 0);
                let geo_name = geo.name.trim().to_string();
                let geo_pn = geo.part_number.trim().to_string();
                let mut count = 0usize;
                for multi in geo.children {
                    let multi_name = multi.name.trim().to_string();
                    let multi_pn = multi.part_number.trim().to_string();
                    for branch in multi.children {
                        if picked.add_whole(
                            &geo_name,
                            &geo_pn,
                            &multi_name,
                            &multi_pn,
                            branch,
                        ) {
                            count += 1;
                        }
                    }
                }
                if count == 0 {
                    walk.warnings.push(format!(
                        "选中的几何线束「{}」下面没有读到分支/束段；请确认它在 CATIA 里已经展开/计算。",
                        name
                    ));
                }
            }
            Some(Level::MultiBranch) => {
                // 用户点的是规格树里的「底盘线 / 多分支」节点，或点的是它下面某个分支：
                // CATIA 对这两种选择都只报所属多分支产品，所以用展开选择集识别出的
                // 分支集合决定读全部还是只读选中的分支。
                let (geo_name, geo_pn) = geometrical_bundle_context(&[&obj], &fallback_geo);
                let owner_key = object_key
                    .clone()
                    .unwrap_or_else(|| product_identity_key(&obj));
                let selected_names = branch_choices.get(&owner_key).cloned();
                let src_key = format!(
                    "multi-src|{}|{}|{}",
                    name,
                    part_number,
                    selected_names
                        .as_ref()
                        .map(|list| list.join(","))
                        .unwrap_or_default()
                );
                if seen.iter().any(|item| item == &src_key) {
                    continue;
                }
                seen.push(src_key);
                let (multi, selected_subset) = match selected_names {
                    Some(names) => {
                        let mut isolated = Walk::default();
                        let multi = isolated.read_multi_precomputed(
                            &obj,
                            reference.as_ref(),
                            &name,
                            &part_number,
                            0,
                            &params,
                        );
                        let selected: Vec<RawNode> = multi
                            .children
                            .iter()
                            .filter(|branch| {
                                names.iter().any(|wanted| {
                                    wanted.trim() == branch.name.trim()
                                        || normalize_key(wanted.trim())
                                            == normalize_key(branch.name.trim())
                                })
                            })
                            .cloned()
                            .collect();
                        for branch in &selected {
                            walk.absorb_branch(branch);
                        }
                        let mut kept = multi;
                        kept.children = selected;
                        (kept, Some(names))
                    }
                    None => (
                        walk.read_multi_precomputed(
                            &obj,
                            reference.as_ref(),
                            &name,
                            &part_number,
                            0,
                            &params,
                        ),
                        None,
                    ),
                };
                let mut count = 0usize;
                for branch in multi.children {
                    let branch_selected = selected_subset
                        .as_ref()
                        .map(|names| {
                            names.iter().any(|wanted| {
                                wanted.trim() == branch.name.trim()
                                    || normalize_key(wanted.trim())
                                        == normalize_key(branch.name.trim())
                            })
                        })
                        .unwrap_or(true);
                    if !branch_selected {
                        continue;
                    }
                    if picked.add_whole(
                        &geo_name,
                        &geo_pn,
                        &multi.name,
                        &multi.part_number,
                        branch,
                    ) {
                        count += 1;
                    }
                }
                if count == 0 {
                    walk.warnings.push(format!(
                        "选中的多分支「{}」下面没有读到分支/束段；请确认它在 CATIA 里已经展开/计算。",
                        name
                    ));
                }
            }
            Some(Level::Branch) => {
                let context = segment_context(&params, &[&obj], &fallback_geo);
                let branch_name = if !context.branch_name.trim().is_empty() {
                    context.branch_name.trim().to_string()
                } else {
                    name.clone()
                };
                let branch_pn = if !context.branch_pn.trim().is_empty() {
                    context.branch_pn.trim().to_string()
                } else {
                    part_number.clone()
                };
                let key = pick_group_key(
                    &context.geo_name,
                    &context.geo_pn,
                    &context.multi_name,
                    &context.multi_pn,
                    &branch_name,
                    &branch_pn,
                );
                if seen.iter().any(|item| item == &key) {
                    continue;
                }
                seen.push(key);
                let mut segments = Vec::new();
                if is_product {
                    for child in product_children(&obj) {
                        walk.collect_segments(&child, 1, &params, &mut segments);
                    }
                }
                let mut branch = if segments.is_empty() {
                    // 参数约束里的分支是「分支.1 + 它的束段」平铺的，按名字取回自己的那一条。
                    let all = parse_branches_from_params_isolated(&params);
                    let found = find_branch_by_name(&all, &branch_name);
                    match found {
                        Some(branch) => {
                            walk.absorb_branch(&branch);
                            branch
                        }
                        None => RawNode::new(Level::Branch, &branch_name, &branch_pn),
                    }
                } else {
                    RawNode::new(Level::Branch, &branch_name, &branch_pn).with_children(segments)
                };
                if branch.name.trim().is_empty() {
                    branch.name = branch_name.clone();
                }
                if branch.part_number.trim().is_empty() && !branch_pn.is_empty() {
                    branch.part_number = branch_pn.clone();
                }
                if branch.children.is_empty() {
                    walk.warnings.push(format!(
                        "选中的分支「{}」下面没有读到束段；请确认它在 CATIA 里已经展开/计算，或直接多选束段再读。",
                        if branch.name.trim().is_empty() { "未命名分支" } else { branch.name.trim() }
                    ));
                }
                picked.add_whole(
                    &context.geo_name,
                    &context.geo_pn,
                    &context.multi_name,
                    &context.multi_pn,
                    branch,
                );
            }
            Some(Level::Segment) => {
                // 选中的是束段：只读选中的那几段，并挂回它们真正所属的分支。
                let leaf = if is_product {
                    Some(obj.clone())
                } else {
                    access_name
                        .as_deref()
                        .and_then(|name| access_leaf_products.get(name).cloned())
                        .or_else(|| leaf_product_of(&selected_item))
                };
                // 不同多分支下都可能有「束段.1」，去重键要带上所属产品，不能只按名字。
                let leaf_key = leaf
                    .as_ref()
                    .map(|leaf| {
                        let leaf_reference =
                            super::property_object(leaf, "ReferenceProduct").ok();
                        let leaf_name = name_of(leaf, leaf_reference.as_ref());
                        let leaf_pn =
                            product_number(leaf, leaf_reference.as_ref(), &leaf_name, false);
                        format!("{}|{}", leaf_name.trim(), leaf_pn.trim())
                    })
                    .unwrap_or_default();
                let key = format!("segment|{name}|{part_number}|{leaf_key}");
                if seen.iter().any(|item| item == &key) {
                    continue;
                }
                seen.push(key);
                // 特征自己的祖先链 + LeafProduct 的祖先链一起收参数和上级产品名。
                let starts: Vec<&IDispatch> = std::iter::once(&obj).chain(leaf.iter()).collect();
                let context = segment_context(&params, &starts, &fallback_geo);
                let parsed = parse_branches_from_params_isolated(&context.params);
                let matched = find_picked_segment(&parsed, &name);
                let parsed_branch = matched.as_ref().map(|(branch, _)| branch.clone());
                let parsed_segment = matched.map(|(_, segment)| segment);

                // 参数表里的那一段带完整电气属性；对象自身能直接读到的属性用来补缺。
                let direct = probe_segment_attrs(&obj, reference.as_ref(), &name, &params);
                let attrs = match parsed_segment {
                    Some(segment) => {
                        let mut attrs = SegmentAttrs {
                            diameter: segment.diameter_mm,
                            bend: segment.bend_radius_mm,
                            length: segment.length_mm,
                            flex: segment.flexibility,
                        };
                        attrs.fill_missing_from(&direct);
                        attrs
                    }
                    None => direct,
                };
                let mut segment = RawNode::new(Level::Segment, &name, &part_number);
                attrs.apply_to(&mut segment);

                let branch_name = if !context.branch_name.trim().is_empty() {
                    context.branch_name.trim().to_string()
                } else {
                    parsed_branch
                        .as_ref()
                        .map(|branch| branch.name.trim().to_string())
                        .filter(|value| !value.is_empty())
                        .unwrap_or_else(|| "已选束段".to_string())
                };
                let branch_pn = if !context.branch_pn.trim().is_empty() {
                    context.branch_pn.trim().to_string()
                } else {
                    parsed_branch
                        .as_ref()
                        .map(|branch| branch.part_number.trim().to_string())
                        .unwrap_or_default()
                };
                let group_key = pick_group_key(
                    &context.geo_name,
                    &context.geo_pn,
                    &context.multi_name,
                    &context.multi_pn,
                    &branch_name,
                    &branch_pn,
                );
                let counted = segment.clone();
                if picked.add_segment(
                    group_key,
                    &context.geo_name,
                    &context.geo_pn,
                    &context.multi_name,
                    &context.multi_pn,
                    &branch_name,
                    &branch_pn,
                    segment,
                ) {
                    walk.absorb_segment(&counted);
                    walk.note_trace(format!(
                        "束段 {name}：已挂到分支「{branch_name}」（只读该束段）"
                    ));
                }
            }
            _ => {
                let label = if name.is_empty() { "未命名对象" } else { name.as_str() };
                walk.warnings.push(format!(
                    "已跳过不支持的选择项：{label}（请选分支、多分支/底盘线、几何束或束段）"
                ));
            }
        }
    }

    let roots = picked.into_roots();
    if roots.is_empty() {
        walk.warnings.push(
            "选中的对象里没有识别到线束分支或束段。\n请在 CATIA 规格树里多选分支、多分支（底盘线）、几何束或束段后重试。"
                .to_string(),
        );
    }

    for line in &walk.trace {
        crate::log_info!("三维线束点选诊断：{line}");
    }
    crate::log_info!(
        "读三维线束点选完成：{} 个分支，{} 个束段",
        roots
            .first()
            .map(|geo| {
                geo.children
                    .iter()
                    .flat_map(|multi| multi.children.iter())
                    .count()
            })
            .unwrap_or(0),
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

/// 点选结果里的分支分组：同一分支下只挂用户点中的束段。
///
/// * 选中分支 / 多分支 / 几何束 → 整条分支（`whole = true`，带它自己的全部束段）；
/// * 选中束段 → 只把选中的那几段挂进所属分支（`whole = false`），同分支里没选的
///   束段不出现；
/// * 同一个分支既读了整条又点了其中的束段时以整条为准，不重复挂。
#[derive(Default)]
struct PickBranches {
    groups: Vec<PickGroup>,
}

struct PickGroup {
    key: String,
    /// 真实上层归属：几何线束 → 多分支 → 分支。
    geo_name: String,
    geo_pn: String,
    multi_name: String,
    multi_pn: String,
    branch: RawNode,
    whole: bool,
}

fn pick_group_key(geo_name: &str, geo_pn: &str, multi_name: &str, multi_pn: &str, branch: &str, branch_pn: &str) -> String {
    format!(
        "branch|{}|{}|{}|{}|{}|{}",
        geo_name.trim(),
        geo_pn.trim(),
        multi_name.trim(),
        multi_pn.trim(),
        branch.trim(),
        branch_pn.trim()
    )
}

impl PickBranches {
    fn add_whole(
        &mut self,
        geo_name: &str,
        geo_pn: &str,
        multi_name: &str,
        multi_pn: &str,
        branch: RawNode,
    ) -> bool {
        let key = pick_group_key(
            geo_name,
            geo_pn,
            multi_name,
            multi_pn,
            &branch.name,
            &branch.part_number,
        );
        if let Some(group) = self.groups.iter_mut().find(|group| group.key == key) {
            if group.whole {
                return false;
            }
            group.branch = branch;
            group.whole = true;
            return true;
        }
        self.groups.push(PickGroup {
            key,
            geo_name: geo_name.trim().to_string(),
            geo_pn: geo_pn.trim().to_string(),
            multi_name: multi_name.trim().to_string(),
            multi_pn: multi_pn.trim().to_string(),
            branch,
            whole: true,
        });
        true
    }

    fn add_segment(
        &mut self,
        key: String,
        geo_name: &str,
        geo_pn: &str,
        multi_name: &str,
        multi_pn: &str,
        branch_name: &str,
        branch_pn: &str,
        segment: RawNode,
    ) -> bool {
        let seg_key = normalize_key(segment.name.trim());
        if let Some(group) = self.groups.iter_mut().find(|group| group.key == key) {
            if group.whole {
                return false;
            }
            if !seg_key.is_empty()
                && group
                    .branch
                    .children
                    .iter()
                    .any(|child| normalize_key(child.name.trim()) == seg_key)
            {
                return false;
            }
            group.branch.children.push(segment);
            return true;
        }
        let branch =
            RawNode::new(Level::Branch, branch_name, branch_pn).with_children(vec![segment]);
        self.groups.push(PickGroup {
            key,
            geo_name: geo_name.trim().to_string(),
            geo_pn: geo_pn.trim().to_string(),
            multi_name: multi_name.trim().to_string(),
            multi_pn: multi_pn.trim().to_string(),
            branch,
            whole: false,
        });
        true
    }

    /// 按 几何线束 → 多分支 → 分支 的真实归属拼回四层结构。
    fn into_roots(self) -> Vec<RawNode> {
        let mut roots: Vec<RawNode> = Vec::new();
        for group in self.groups {
            let geo_index = if let Some(index) = roots.iter().position(|geo| {
                geo.name.trim() == group.geo_name && geo.part_number.trim() == group.geo_pn
            }) {
                index
            } else {
                roots.push(
                    RawNode::new(Level::GeometricalBundle, &group.geo_name, &group.geo_pn)
                        .with_children(Vec::new()),
                );
                roots.len() - 1
            };
            let multi_index = if let Some(index) = roots[geo_index].children.iter().position(|multi| {
                multi.name.trim() == group.multi_name
                    && multi.part_number.trim() == group.multi_pn
            }) {
                index
            } else {
                roots[geo_index].children.push(
                    RawNode::new(Level::MultiBranch, &group.multi_name, &group.multi_pn)
                        .with_children(Vec::new()),
                );
                roots[geo_index].children.len() - 1
            };
            roots[geo_index].children[multi_index]
                .children
                .push(group.branch);
        }
        roots
    }
}

/// `SelectedObject.LeafProduct`：选中 Part 特征时它指向该特征所属的产品实例。
fn leaf_product_of(selected_item: &IDispatch) -> Option<IDispatch> {
    let mut obj = invoke(
        selected_item,
        "LeafProduct",
        DISPATCH_PROPERTYGET | DISPATCH_METHOD,
        Vec::new(),
    )
    .ok()
    .and_then(|value| variant_object(&value))
    .or_else(|| super::property_object(selected_item, "LeafProduct").ok())?;
    if let Ok(valuation) = super::property_object(&obj, "Valuation") {
        obj = valuation;
    }
    Some(obj)
}

/// CATIA 给规格树里束段节点生成的 `ElectricalAttributeAccess` 对象名前缀。
/// 这类对象的 `Name` 是自动编号，真实树名（`束段.1`）只能靠 `Selection.Search` 反查。
const ELEC_ACCESS_NAME_PREFIX: &str = "CATIAElectricalAttributeAccess";

fn selected_value_object(selected_item: &IDispatch) -> Option<IDispatch> {
    invoke(selected_item, "Value", DISPATCH_PROPERTYGET, Vec::new())
        .ok()
        .and_then(|value| variant_object(&value))
        .or_else(|| super::property_object(selected_item, "Value").ok())
}

/// 选择集里的这一项是不是 CATIA 电气属性对象（树上的束段 / 分支节点）。
fn electrical_access_name(selected_item: &IDispatch, value: &IDispatch) -> Option<String> {
    let value_name = text_of(value, "Name").unwrap_or_default();
    if value_name.starts_with(ELEC_ACCESS_NAME_PREFIX) {
        return Some(value_name);
    }
    let kind = text_of(selected_item, "Type").unwrap_or_default();
    if kind.contains("ElectricalAttributeAccess") && !value_name.is_empty() {
        return Some(value_name);
    }
    None
}

/// 从束段所属多分支产品的参数约束里列出全部候选束段名（如 `束段.1`）。
fn segment_name_candidates(leaf: &IDispatch) -> Vec<String> {
    let reference = super::property_object(leaf, "ReferenceProduct").ok();
    let params = ancestor_param_map(leaf, reference.as_ref());
    let mut names = Vec::new();
    for branch in parse_branches_from_params_isolated(&params) {
        for segment in branch.children {
            let name = segment.name.trim().to_string();
            if !name.is_empty() && !names.iter().any(|item| item == &name) {
                names.push(name);
            }
        }
    }
    names
}

/// 把选择集里的 `ElectricalAttributeAccess` 自动编号映射回规格树里的束段名。
///
/// CATIA 中选中树上「束段.1」后，`Selection.Item(i).Value` 是
/// `CATIAElectricalAttributeAccess0`（`Name` 只有编号，`ReferenceDesignator`
/// 等属性在 COM 里返回 E_NOTIMPL），直接读不出树上显示的名字。先用所属产品的
/// 参数表列出候选束段名，再逐个 `Selection.Search("Name=束段.1,all")` 找到对应的
/// 自动编号；`Search` 会覆盖当前选择集，所以调用前快照所有选中对象的 `Value`，
/// 结束时用 `Clear` + `Add` 原样恢复。
fn resolve_electrical_access_names(
    selection: &IDispatch,
    count: i32,
) -> (
    BTreeMap<String, String>,
    BTreeMap<String, IDispatch>,
    Vec<String>,
) {
    let mut saved_values: Vec<IDispatch> = Vec::new();
    let mut candidates: Vec<String> = Vec::new();
    let mut leaf_products: BTreeMap<String, IDispatch> = BTreeMap::new();
    let mut access_count = 0usize;

    for index in 1..=count {
        let Ok(item) = item_at(selection, index) else {
            continue;
        };
        let Some(value) = selected_value_object(&item) else {
            continue;
        };
        saved_values.push(value.clone());
        let Some(access_name) = electrical_access_name(&item, &value) else {
            continue;
        };
        access_count += 1;
        // 必须在 Search 之前取 LeafProduct：CATIA 在搜索后重新 `Add(Value)` 恢复选择时，
        // SelectedObject.LeafProduct 会退化成 ReferenceProduct（Parent 指向 CATPart 文档），
        // 之后沿 Parent 找不到几何束。这里先把当时的产品实例留下来。
        if let Some(leaf) = leaf_product_of(&item) {
            leaf_products.entry(access_name.clone()).or_insert(leaf);
        }
        let Some(leaf) = leaf_products.get(&access_name) else {
            continue;
        };
        for name in segment_name_candidates(leaf) {
            if !candidates.iter().any(|item| item == &name) {
                candidates.push(name);
            }
        }
    }
    if access_count == 0 || candidates.is_empty() {
        return (BTreeMap::new(), BTreeMap::new(), Vec::new());
    }

    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut notes = Vec::new();
    for candidate in &candidates {
        let query = format!("Name={candidate},all");
        if let Err(err) = invoke(
            selection,
            "Search",
            DISPATCH_METHOD,
            vec![super::var_bstr(&query)],
        ) {
            notes.push(format!("搜索束段「{candidate}」失败：{err}"));
            continue;
        }
        let found = int_of(selection, "Count").unwrap_or(0).clamp(0, 5_000);
        for index in 1..=found {
            let Ok(item) = item_at(selection, index) else {
                continue;
            };
            let Some(value) = selected_value_object(&item) else {
                continue;
            };
            let value_name = text_of(&value, "Name").unwrap_or_default();
            if value_name.starts_with(ELEC_ACCESS_NAME_PREFIX) {
                names
                    .entry(value_name)
                    .or_insert_with(|| candidate.clone());
            }
        }
    }

    // 恢复用户原来的选择集（中途任何一步失败也要恢复）。
    let mut clear_error = None;
    if let Err(err) = invoke(selection, "Clear", DISPATCH_METHOD, Vec::new()) {
        clear_error = Some(err);
    }
    let mut restored = 0usize;
    for value in &saved_values {
        if invoke(
            selection,
            "Add",
            DISPATCH_METHOD,
            vec![var_dispatch(value)],
        )
        .is_ok()
        {
            restored += 1;
        }
    }
    let after = int_of(selection, "Count").unwrap_or(0);
    notes.push(format!(
        "束段名称映射：选中电气属性对象 {access_count} 个，候选束段名 {} 个，匹配到 {} 个；已恢复选择 {restored}/{}（当前 Count={after}）",
        candidates.len(),
        names.len(),
        saved_values.len(),
    ));
    if let Some(err) = clear_error {
        notes.push(format!("恢复选择前清空失败：{err}"));
    }
    (names, leaf_products, notes)
}

/// 点选分支时，CATIA 的 `SelectedObject.Value` 只给出所属「多分支」产品，
/// 鼠标点的是「多分支」节点还是它下面某个「分支」节点，顶层属性完全一样。
/// 这里用 `Selection.Search("Name=*,sel")` 展开当前选择：
/// * 选中分支节点 → 只出现该分支组（Reference + 它的 ElectricalAttributeAccess）；
/// * 选中多分支产品 → 出现产品 Publications + 全部分支组。
/// 把每个分支组的电气属性对象集合与该多分支候选分支（逐个 `Name=<分支>,all`
/// 反查）比对，就能知道用户到底选了哪几个分支，而不是把整个多分支都读出来。
/// 展开选择集后，每组开头是分支所属的多分支 Product（有时包装成 Reference）。
/// 用 Product 实例本身算稳定键：实例名 + 零件号 + 父产品链，避免两条不同
/// 路径下同名多分支互相串组。
fn product_identity_key(product: &IDispatch) -> String {
    let mut names: Vec<String> = Vec::new();
    let mut current = Some(product.clone());
    for _ in 0..12 {
        let Some(node) = current else { break };
        let reference = super::property_object(&node, "ReferenceProduct").ok();
        let is_product = reference.is_some() || is_product_dispatch(&node);
        if is_product {
            let name = name_of(&node, reference.as_ref()).trim().to_string();
            if !name.is_empty() && !names.iter().any(|item| item == &name) {
                names.push(name);
            }
        }
        let Ok(parent) = super::property_object(&node, "Parent") else {
            break;
        };
        current = Some(parent);
    }
    let reference = super::property_object(product, "ReferenceProduct").ok();
    let name = name_of(product, reference.as_ref()).trim().to_string();
    let pn = product_number(product, reference.as_ref(), &name, false)
        .trim()
        .to_string();
    format!("{}|{}", names.join("/"), pn)
}

fn group_owner_key(item: &IDispatch) -> String {
    let value = selected_value_object(item).or_else(|| selected_object_dispatch(item));
    match value {
        Some(value) => product_identity_key(&value),
        None => String::new(),
    }
}

#[derive(Default)]
struct ExpandedBranchGroup {
    owner_key: String,
    ea_names: Vec<String>,
}

/// 解析 `Name=*,sel` 展开后的扁平结果：每个 `Product` / `Reference` 开始一个新的
/// 分支组，后面跟的 `ElectricalAttributeAccess` 归这个分支组。
fn parse_expanded_groups(selection: &IDispatch) -> (Vec<ExpandedBranchGroup>, bool, usize) {
    let count = int_of(selection, "Count").unwrap_or(0).clamp(0, 5_000);
    let mut groups: Vec<ExpandedBranchGroup> = Vec::new();
    let mut saw_other = false;
    let mut empty_ref_groups = 0usize;
    for index in 1..=count {
        let Ok(item) = item_at(selection, index) else {
            continue;
        };
        let kind = text_of(&item, "Type").unwrap_or_default();
        if kind == "Reference" || kind == "Product" {
            if let Some(last) = groups.last() {
                if last.ea_names.is_empty() {
                    empty_ref_groups += 1;
                }
            }
            let owner_key = group_owner_key(&item);
            groups.push(ExpandedBranchGroup {
                owner_key,
                ea_names: Vec::new(),
            });
            continue;
        }
        if kind.contains("ElectricalAttributeAccess") {
            let Some(value) = selected_value_object(&item) else {
                continue;
            };
            let name = text_of(&value, "Name").unwrap_or_default();
            if name.starts_with(ELEC_ACCESS_NAME_PREFIX) {
                if let Some(last) = groups.last_mut() {
                    last.ea_names.push(name);
                }
            }
            continue;
        }
        saw_other = true;
    }
    if let Some(last) = groups.last() {
        if last.ea_names.is_empty() {
            empty_ref_groups += 1;
        }
    }
    (groups, saw_other, empty_ref_groups)
}

fn sorted_ea_key(mut names: Vec<String>) -> String {
    names.sort();
    names.join("|")
}

/// 把所有候选分支名合成一条 CATIA Search 查询，避免逐分支全树搜索。
fn branch_batch_query(names: &[String]) -> String {
    let terms = names
        .iter()
        .map(|name| format!("Name={}", name.trim()))
        .collect::<Vec<_>>()
        .join(" + ");
    format!("{terms},all")
}

/// 一条批量查询按规格树顺序返回每个分支的展开组；参数表里的分支名也是树顺序，
/// 因此可以按顺序一一对应。数量对不上时返回 `None`，由调用方回退逐分支识别。
fn candidate_ea_map_by_order(
    names: &[String],
    groups: &[ExpandedBranchGroup],
) -> Option<BTreeMap<String, String>> {
    if names.len() != groups.len() {
        return None;
    }
    let mut map = BTreeMap::new();
    for (name, group) in names.iter().zip(groups) {
        if group.ea_names.is_empty() {
            continue;
        }
        map.entry(sorted_ea_key(group.ea_names.clone()))
            .or_insert_with(|| name.clone());
    }
    Some(map)
}

fn choose_query(selection: &IDispatch, query: &str) -> Result<(), String> {
    invoke(
        selection,
        "Search",
        DISPATCH_METHOD,
        vec![super::var_bstr(query)],
    )
    .map(|_| ())
    .map_err(|err| format!("搜索「{query}」失败：{err}"))
}

/// 点选分支时解析出「每个多分支客户只读哪些分支」。返回值按
/// `Reference.DisplayName`（没有路径时用 `name|pn`）索引；只有真正选中了
/// 部分分支才入表，选中整个多分支 / 几何线束（应读全部）不在表里。
fn resolve_branch_choices(
    selection: &IDispatch,
    count: i32,
    _fallback_geo: &str,
    param_cache: &mut ParamCache,
) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
    struct OwnerInfo {
        key: String,
        name: String,
        params: ParamMap,
    }
    let mut owners: BTreeMap<String, OwnerInfo> = BTreeMap::new();
    let mut saved_values: Vec<IDispatch> = Vec::new();
    let mut ambiguous_items = 0usize;
    let mut total_items = 0usize;
    for index in 1..=count {
        let Ok(item) = item_at(selection, index) else {
            continue;
        };
        total_items += 1;
        let Some(value) = selected_value_object(&item) else {
            continue;
        };
        saved_values.push(value.clone());
        if electrical_access_name(&item, &value).is_some() {
            continue;
        }
        let Some(obj) = selected_object_dispatch(&item) else {
            continue;
        };
        let is_product = is_product_dispatch(&obj);
        if !is_product {
            continue;
        }
        let reference = super::property_object(&obj, "ReferenceProduct").ok();
        let name = name_of(&obj, reference.as_ref()).trim().to_string();
        let pn = product_number(&obj, reference.as_ref(), &name, false)
            .trim()
            .to_string();
        let (level, _) = classify_product(&obj, reference.as_ref(), &name, &pn);
        if level != Some(Level::MultiBranch) {
            continue;
        }
        ambiguous_items += 1;
        let key = product_identity_key(&obj);
        owners.entry(key.clone()).or_insert_with(|| {
            let params = param_cache.ancestor(&obj, reference.as_ref(), &key);
            OwnerInfo {
                key,
                name,
                params,
            }
        });
    }
    if ambiguous_items == 0 || owners.is_empty() {
        return (BTreeMap::new(), Vec::new());
    }

    let mut notes = Vec::new();
    if let Err(err) = choose_query(selection, "Name=*,sel") {
        notes.push(format!("展开当前选择集失败：{err}"));
        return (BTreeMap::new(), notes);
    }
    let (expanded_groups, saw_other, empty_ref_groups) = parse_expanded_groups(selection);
    let branch_only_selection = !saw_other && empty_ref_groups == 0;

    let mut candidate_names_by_owner: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut candidate_total: BTreeMap<String, usize> = BTreeMap::new();
    let mut unique_names: Vec<String> = Vec::new();
    for owner in owners.values() {
        let branches = parse_branches_from_params_isolated(&owner.params);
        let names: Vec<String> = branches
            .iter()
            .map(|branch| branch.name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        for name in &names {
            if !unique_names.iter().any(|item| item == name) {
                unique_names.push(name.clone());
            }
        }
        candidate_total.insert(owner.key.clone(), names.len());
        candidate_names_by_owner.insert(owner.key.clone(), names);
    }

    // 每个多分支下的分支通常都叫「分支.1 / 分支.2 …」，逐分支搜索会把同名分支
    // 在不同的多分支下重复搜很多遍。这里把候选分支名合成一次查询 + 一次展开，
    // 展开结果仍按规格树顺序返回，和参数表里的分支顺序一一对应。
    let mut batch_groups_by_owner: BTreeMap<String, Vec<ExpandedBranchGroup>> = BTreeMap::new();
    let mut batch_matched = false;
    if !unique_names.is_empty() {
        let query = branch_batch_query(&unique_names);
        let batch_result = choose_query(selection, &query)
            .and_then(|_| choose_query(selection, "Name=*,sel"));
        match batch_result {
            Ok(()) => {
                let (groups, _, _) = parse_expanded_groups(selection);
                let total_groups = groups.len();
                for group in groups {
                    if owners.contains_key(&group.owner_key) {
                        batch_groups_by_owner
                            .entry(group.owner_key.clone())
                            .or_default()
                            .push(group);
                    }
                }
                batch_matched = true;
                notes.push(format!(
                    "分支批量查询：{} 个候选分支名，展开 {} 组",
                    unique_names.len(),
                    total_groups
                ));
            }
            Err(err) => {
                notes.push(format!("批量搜索分支失败，回退逐分支识别：{err}"));
            }
        }
    }

    let mut candidate_ea: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for owner in owners.values() {
        let names = candidate_names_by_owner
            .get(&owner.key)
            .cloned()
            .unwrap_or_default();
        let batch_map = if batch_matched {
            batch_groups_by_owner
                .remove(&owner.key)
                .and_then(|groups| candidate_ea_map_by_order(&names, &groups))
        } else {
            None
        };
        let ea_map = match batch_map {
            Some(map) => map,
            None => {
                // 数量对不上（某些分支没搜到 / 展开结果少了组）时，才退回逐分支搜索，
                // 宁可慢这一条多分支，也不要按错位的顺序把分支认错。
                if batch_matched && !names.is_empty() {
                    notes.push(format!(
                        "分支「{}」批量展开数量与候选数不一致，回退逐分支识别",
                        owner.name
                    ));
                }
                let mut fallback = BTreeMap::new();
                for candidate in &names {
                    if let Err(err) = choose_query(selection, &format!("Name={candidate},all")) {
                        notes.push(format!("搜索分支「{candidate}」失败：{err}"));
                        continue;
                    }
                    if let Err(err) = choose_query(selection, "Name=*,sel") {
                        notes.push(format!("展开分支「{candidate}」失败：{err}"));
                        continue;
                    }
                    let (groups, _, _) = parse_expanded_groups(selection);
                    for group in groups {
                        if group.ea_names.is_empty() || group.owner_key != owner.key {
                            continue;
                        }
                        fallback
                            .entry(sorted_ea_key(group.ea_names))
                            .or_insert_with(|| candidate.clone());
                    }
                }
                fallback
            }
        };
        candidate_ea.insert(owner.key.clone(), ea_map);
        notes.push(format!(
            "分支归属候选：{}（{} 个），匹配到 {} 组电气属性",
            owner.name,
            names.len(),
            candidate_ea
                .get(&owner.key)
                .map(|map| map.len())
                .unwrap_or(0)
        ));
    }

    let mut mapped_by_owner: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for group in &expanded_groups {
        if group.ea_names.is_empty() {
            continue;
        }
        let Some(owner) = owners.values().find(|owner| owner.key == group.owner_key) else {
            continue;
        };
        let ea_key = sorted_ea_key(group.ea_names.clone());
        if let Some(name) = candidate_ea
            .get(&owner.key)
            .and_then(|map| map.get(&ea_key))
        {
            let list = mapped_by_owner.entry(owner.key.clone()).or_default();
            if !list.iter().any(|item| item == name) {
                list.push(name.clone());
            }
        }
    }

    let mut choices = BTreeMap::new();
    for owner in owners.values() {
        let selected = mapped_by_owner
            .get(&owner.key)
            .cloned()
            .unwrap_or_default();
        let total = candidate_total.get(&owner.key).copied().unwrap_or(0);
        if !selected.is_empty() && total > 0 && selected.len() < total {
            notes.push(format!(
                "点选分支识别：{} 只读取选中的 {} / {} 个分支（{}）",
                owner.name,
                selected.len(),
                total,
                selected.join("、")
            ));
            choices.insert(owner.key.clone(), selected);
        } else {
            notes.push(format!(
                "点选分支识别：{} 读取全部 {} 个分支（识别到 {} 个）",
                owner.name,
                total,
                selected.len()
            ));
        }
    }

    // 恢复用户原来的选择：分支节点靠 `+` 联合查询重建（Add 只能恢复成产品级选择）；
    // 产品级选择 / 混合选择退回原来的 Add 方式。读数据本身不依赖这里的恢复结果。
    let _ = invoke(selection, "Clear", DISPATCH_METHOD, Vec::new());
    if branch_only_selection {
        let names: Vec<String> = mapped_by_owner
            .values()
            .flat_map(|list| list.iter().cloned())
            .collect();
        if !names.is_empty() {
            let query = format!(
                "{},all",
                names
                    .iter()
                    .map(|name| format!("Name={name}"))
                    .collect::<Vec<_>>()
                    .join(" + ")
            );
            if let Err(err) = choose_query(selection, &query) {
                notes.push(format!("恢复分支选择失败：{err}"));
            } else {
                // 多几何束下同名分支可能被一起查出来；删掉不属于本次选中产品的项。
                let mut index = int_of(selection, "Count").unwrap_or(0);
                while index >= 1 {
                    let keep = item_at(selection, index)
                        .ok()
                        .map(|item| {
                            let key = group_owner_key(&item);
                            !key.is_empty() && owners.values().any(|owner| owner.key == key)
                        })
                        .unwrap_or(false);
                    if !keep {
                        let _ = invoke(
                            selection,
                            "Remove",
                            DISPATCH_METHOD,
                            vec![super::var_i4(index)],
                        );
                    }
                    index -= 1;
                }
            }
        }
    } else {
        for value in &saved_values {
            let _ = invoke(
                selection,
                "Add",
                DISPATCH_METHOD,
                vec![var_dispatch(value)],
            );
        }
    }
    if total_items == 0 {
        notes.push("当前选择集为空".to_string());
    }
    (choices, notes)
}

/// 点选束段时收集到的上级信息：所属多分支 / 分支的名字、零件号和祖先参数表。
#[derive(Default)]
struct SegmentContext {
    geo_name: String,
    geo_pn: String,
    multi_name: String,
    multi_pn: String,
    branch_name: String,
    branch_pn: String,
    params: ParamMap,
}

/// 沿起点对象（选中对象本身、LeafProduct）的 `Parent` 链向上：
/// 认产品层级拿真实的多分支 / 分支名，同时把每一层的参数表都并进 `params`。
fn segment_context(params: &ParamMap, starts: &[&IDispatch], fallback_geo: &str) -> SegmentContext {
    let mut ctx = SegmentContext {
        params: params.clone(),
        ..SegmentContext::default()
    };
    for start in starts {
        let mut current = Some((*start).clone());
        for _ in 0..16 {
            let Some(node) = current else { break };
            let reference = super::property_object(&node, "ReferenceProduct").ok();
            let is_product = reference.is_some() || is_product_dispatch(&node);
            if is_product {
                let name = name_of(&node, reference.as_ref());
                let pn = product_number(&node, reference.as_ref(), &name, true);
                let (level, _) = classify_product(&node, reference.as_ref(), &name, &pn);
                match level {
                    Some(Level::GeometricalBundle) if ctx.geo_name.is_empty() => {
                        ctx.geo_name = name.trim().to_string();
                        ctx.geo_pn = pn.trim().to_string();
                    }
                    Some(Level::MultiBranch) if ctx.multi_name.is_empty() => {
                        ctx.multi_name = tidy_multi_name(&name);
                        ctx.multi_pn = tidy_multi_name(&pn);
                    }
                    Some(Level::Branch) if ctx.branch_name.is_empty() => {
                        ctx.branch_name = name.trim().to_string();
                        ctx.branch_pn = pn.trim().to_string();
                    }
                    _ => {}
                }
            }
            ctx.params
                .merge_missing(&collect_param_map(&node, reference.as_ref()));
            let Ok(parent) = super::property_object(&node, "Parent") else {
                break;
            };
            current = Some(parent);
        }
    }
    if ctx.geo_name.is_empty() {
        ctx.geo_name = fallback_geo.trim().to_string();
    }
    ctx
}

/// 从产品 / 特征沿 `Parent` 链向上找真实的几何线束节点；找不到才退回文档名。
fn geometrical_bundle_context(starts: &[&IDispatch], fallback_geo: &str) -> (String, String) {
    for start in starts {
        let mut current = Some((*start).clone());
        for _ in 0..16 {
            let Some(node) = current else { break };
            let reference = super::property_object(&node, "ReferenceProduct").ok();
            let is_product = reference.is_some() || is_product_dispatch(&node);
            if is_product {
                let name = name_of(&node, reference.as_ref());
                let pn = product_number(&node, reference.as_ref(), &name, true);
                let (level, _) = classify_product(&node, reference.as_ref(), &name, &pn);
                if level == Some(Level::GeometricalBundle) {
                    return (name.trim().to_string(), pn.trim().to_string());
                }
            }
            let Ok(parent) = super::property_object(&node, "Parent") else {
                break;
            };
            current = Some(parent);
        }
    }
    (fallback_geo.trim().to_string(), String::new())
}

/// 在参数约束解析出的分支表里按名字找选中的束段，返回 `(所属分支, 束段)`。
///
/// 只返回匹配上的那一段，不展开同分支的其它束段；名字比较去掉空格 / 点号等
/// 差异，并兼容选择集里的 `名称 (实例名)` 写法。
fn find_picked_segment(all: &[RawNode], selected_name: &str) -> Option<(RawNode, RawNode)> {
    let wanted = selected_name.trim();
    if wanted.is_empty() {
        return None;
    }
    let base = wanted.split(" (").next().unwrap_or(wanted).trim();
    let wanted_key = normalize_key(base);
    for branch in all {
        for segment in &branch.children {
            let seg_name = segment.name.trim();
            if seg_name == base || normalize_key(seg_name) == wanted_key {
                return Some((branch.clone(), segment.clone()));
            }
        }
    }
    None
}

/// 束段的四项电气属性（直径 / 弯曲半径 / 长度 / 灵活度）。
struct SegmentAttrs {
    diameter: Option<f64>,
    bend: Option<f64>,
    length: Option<f64>,
    flex: Option<String>,
}

impl SegmentAttrs {
    fn fill_missing_from(&mut self, other: &SegmentAttrs) {
        if self.diameter.is_none() {
            self.diameter = other.diameter;
        }
        if self.bend.is_none() {
            self.bend = other.bend;
        }
        if self.length.is_none() {
            self.length = other.length;
        }
        if self.flex.is_none() {
            self.flex = other.flex.clone();
        }
    }

    fn apply_to(&self, segment: &mut RawNode) {
        segment.diameter_mm = self.diameter;
        segment.bend_radius_mm = self.bend;
        segment.length_mm = self.length;
        segment.flexibility = self.flex.clone();
    }
}

/// 探测一个束段的电气属性（不计数）：对象直接属性 → 对象 Parameters → 传入的参数表。
fn probe_segment_attrs(
    obj: &IDispatch,
    reference: Option<&IDispatch>,
    name: &str,
    params: &ParamMap,
) -> SegmentAttrs {
    SegmentAttrs {
        diameter: measure_attr(obj, reference, DIAMETER_NAMES, name, params, "直径"),
        bend: measure_attr(obj, reference, BEND_NAMES, name, params, "弯曲半径"),
        length: measure_attr(obj, reference, LENGTH_NAMES, name, params, "长度"),
        flex: text_attr(obj, reference, FLEX_NAMES, name, params, "灵活度"),
    }
}

/// `SelectedObject.Value` → `SelectedObject.LeafProduct`；前者可能是 Product 或
/// Part 特征，后者兜底取它所在的产品实例。
///
/// 优先返回能认出是「产品」或名字能认出线束层级的候选；如果 `Value` 只是
/// 发布 / 底层几何特征（名字认不出），继续试 `LeafProduct`，避免明明选在分支上
/// 却把整个选择项当成无关对象跳过。
fn selected_object_dispatch(selected_item: &IDispatch) -> Option<IDispatch> {
    let mut fallback: Option<IDispatch> = None;
    for property in ["Value", "LeafProduct"] {
        let mut obj = match invoke(selected_item, property, DISPATCH_PROPERTYGET, Vec::new())
            .ok()
            .and_then(|value| variant_object(&value))
            .or_else(|| super::property_object(selected_item, property).ok())
        {
            Some(obj) => obj,
            None => continue,
        };
        // 发布（Publication）本身不是产品/特征，取它的 Valuation 指向的真实对象。
        if let Ok(valuation) = super::property_object(&obj, "Valuation") {
            obj = valuation;
        }
        if is_product_dispatch(&obj) {
            return Some(obj);
        }
        let name = text_of(&obj, "Name").unwrap_or_default();
        if is_plausible_feature_name(&name) && Level::classify(&name).is_some() {
            return Some(obj);
        }
        if fallback.is_none() {
            fallback = Some(obj);
        }
    }
    fallback
}

/// `Selection_RSur:(Face:(...EhiBundleSegmentRib.4...))` 这类是 CATIA 自动生成的
/// 面/边选择名，不是真正的分支/束段特征名；按名字判定前必须排掉，否则会被
/// 「BundleSegment」字样误认成束段。
fn is_plausible_feature_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.chars().count() <= 80
        && !name.starts_with("Selection_")
        && !name.contains(":(Face:")
        && !name.contains(":(Edge:")
}

fn is_product_dispatch(obj: &IDispatch) -> bool {
    super::property_object(obj, "ReferenceProduct").is_ok()
        || super::property_object(obj, "Products").is_ok()
}

/// 选中对象（Product 或 Part 特征）自身及祖先链上的全部 Parameters。
/// 分支/束段的电气属性经常只挂在多分支 Part 的约束参数里，而选中的是子产品/特征，
/// 所以必须一路往上收集，不能只看对象自己。
/// 一次点选读取里按产品身份缓存祖先参数表：多选同一个多分支下的多个分支时，
/// 选择项都指向同一个多分支产品，不能每项都把整条祖先链的 Parameters 走一遍。
#[derive(Default)]
struct ParamCache {
    maps: BTreeMap<String, ParamMap>,
}

impl ParamCache {
    fn ancestor(&mut self, obj: &IDispatch, reference: Option<&IDispatch>, key: &str) -> ParamMap {
        if let Some(found) = self.maps.get(key) {
            return found.clone();
        }
        let map = ancestor_param_map(obj, reference);
        self.maps.insert(key.to_string(), map.clone());
        map
    }
}

fn ancestor_param_map(obj: &IDispatch, reference: Option<&IDispatch>) -> ParamMap {
    let mut map = collect_param_map(obj, reference);
    // 当前对象自己已经给出完整的分支 + 束段约束时不必再往上扫：父产品 / 根产品
    // 的参数表通常包含同一批约束，再扫一遍只是把相同的参数名和值重新读一次。
    let has_harness_tree = parse_branches_from_params_isolated(&map)
        .iter()
        .any(|branch| !branch.children.is_empty());
    if has_harness_tree {
        return map;
    }
    let mut current = Some(obj.clone());
    for _ in 0..10 {
        let Some(node) = current else { break };
        let Ok(parent) = super::property_object(&node, "Parent") else {
            break;
        };
        let parent_ref = super::property_object(&parent, "ReferenceProduct").ok();
        let params = collect_param_map(&parent, parent_ref.as_ref());
        map.merge_missing(&params);
        if parse_branches_from_params_isolated(&map)
            .iter()
            .any(|branch| !branch.children.is_empty())
        {
            break;
        }
        current = Some(parent);
    }
    map
}

/// 在独立 Walk 里跑一次参数约束解析，避免把「全集」的计数重复累加到主 Walk。
fn parse_branches_from_params_isolated(params: &ParamMap) -> Vec<RawNode> {
    let mut temp = Walk::default();
    temp.read_branches_from_params(params)
}

fn find_branch_by_name(all: &[RawNode], selected_name: &str) -> Option<RawNode> {
    let wanted = selected_name.trim();
    if wanted.is_empty() {
        return None;
    }
    let base = wanted.split(" (").next().unwrap_or(wanted).trim();
    let wanted_key = normalize_key(base);
    if let Some(found) = all
        .iter()
        .find(|branch| branch.name.trim() == wanted || branch.name.trim() == base)
    {
        return Some(found.clone());
    }
    if let Some(found) = all
        .iter()
        .find(|branch| normalize_key(branch.name.trim()) == wanted_key)
    {
        return Some(found.clone());
    }
    if all.len() == 1 {
        return Some(all[0].clone());
    }
    None
}

#[derive(Default)]
struct Walk {
    visited: usize,
    segments: usize,
    got_diameter: usize,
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
        if self.got_diameter + self.got_bend + self.got_length + self.got_flex == 0 {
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
        self.read_multi_precomputed(item, reference, name, part_number, depth, &params)
    }

    fn read_multi_precomputed(
        &mut self,
        item: &IDispatch,
        reference: Option<&IDispatch>,
        name: &str,
        part_number: &str,
        depth: usize,
        params: &ParamMap,
    ) -> RawNode {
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
                params,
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
            branches = self.read_branches_from_params(params);
        }
        if branches.is_empty() {
            branches = self.read_branches_from_publications(item, reference, params);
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
                if segment.flexibility.is_some() {
                    self.got_flex += 1;
                }
            }
        }
        let segments: usize = branches.iter().map(|b| b.children.len()).sum();
        if segments > 0 {
            self.note_trace(format!(
                "从 Part 参数约束读到 {} 个分支、{} 个束段（直径 {}/{}，弯曲半径 {}/{}，长度 {}/{}，灵活度 {}/{}）",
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
                        self.segments += 1;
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

    /// 记录一个「一项属性都没读到」的束段样例（调用方负责 `self.segments` 计数）。
    fn record_empty_segment(&mut self, name: &str, reason: &str) {
        if self.empty_samples.len() < 3 {
            self.empty_samples.push(format!("{}（{reason}）", name.trim()));
        }
        self.note_trace(format!("{}：电气属性对象取不到（{reason}）", name.trim()));
    }

    /// 把一个束段并入主 Walk 的计数（点选读取用，保证缺属性警告基于本次读到的束段）。
    fn absorb_segment(&mut self, segment: &RawNode) {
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
        if segment.flexibility.is_some() {
            self.got_flex += 1;
        }
        if segment.diameter_mm.is_none()
            && segment.bend_radius_mm.is_none()
            && segment.length_mm.is_none()
            && segment.flexibility.is_none()
        {
            self.record_empty_segment(&segment.name, "直接属性/Parameters 都未命中");
        }
    }

    /// 点选读取回退到参数约束时，把已解析好的分支束段计数并入主 Walk，
    /// 保证「缺属性」警告基于本次读到的全部束段。
    fn absorb_branch(&mut self, branch: &RawNode) {
        for segment in &branch.children {
            self.absorb_segment(segment);
        }
    }

    fn read_segment_attrs(
        &mut self,
        obj: &IDispatch,
        reference: Option<&IDispatch>,
        name: &str,
        params: &ParamMap,
        segment: &mut RawNode,
    ) {
        let attrs = probe_segment_attrs(obj, reference, name, params);
        self.segments += 1;
        if attrs.diameter.is_some() {
            self.got_diameter += 1;
        }
        if attrs.bend.is_some() {
            self.got_bend += 1;
        }
        if attrs.length.is_some() {
            self.got_length += 1;
        }
        if attrs.flex.is_some() {
            self.got_flex += 1;
        }
        if attrs.diameter.is_none()
            && attrs.bend.is_none()
            && attrs.length.is_none()
            && attrs.flex.is_none()
        {
            self.record_empty_segment(name, "直接属性/Parameters 都未命中");
        } else if self.trace.len() < 3 {
            self.note_trace(format!(
                "{}：直径={:?}，弯曲半径={:?}，长度={:?}，灵活度={:?}",
                name.trim(),
                attrs.diameter,
                attrs.bend,
                attrs.length,
                attrs.flex
            ));
        }
        attrs.apply_to(segment);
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

#[derive(Clone, Default)]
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
        let mut reference_has_params = false;
        if let Ok(parameters) = super::property_object(reference, "Parameters") {
            reference_has_params = int_of(&parameters, "Count").unwrap_or(0) > 0;
            out.push(parameters);
        }
        // ReferenceProduct.Parameters 与 ReferenceProduct.Parent.Part.Parameters 通常
        // 是同一份（当前模型里都是 190 项，逐项完全一致）；只有前者拿不到内容时
        // 才退回 Part，避免每条参数都通过 COM 读两遍。
        if !reference_has_params {
            if let Ok(parent) = super::property_object(reference, "Parent") {
                if let Ok(part) = super::property_object(&parent, "Part") {
                    if let Ok(parameters) = super::property_object(&part, "Parameters") {
                        out.push(parameters);
                    }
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

#[cfg(test)]
#[path = "harness3d_tests.rs"]
mod tests;
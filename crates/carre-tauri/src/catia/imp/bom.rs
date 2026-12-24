//! 读 CATIA **当前激活产品**的件（BOM 清单块用）。
//!
//! 两种读法：
//! * **只读顶层**（`expand = false`）：这个总成下面装了什么，子装配算一行；
//! * **展开子件**（`expand = true`）：一直钻到最底层的零件，交出的是**整棵树**
//!   （数量怎么折算、怎么合并由 `carre_core::bom` 决定 —— 这里只忠实读结构）。
//!
//! 交出去的是 `RawNode` 树，不是扁平列表：合并要按父装配分组（用户要的是
//! 「不同装配体下面的零件分开算」），路径在扁平列表里只能靠字符串拼，重建时容易错位。
//!
//! **同一个子装配只递归一次**：B 在 A 下出现 20 次时，产品树里是 20 个 B 节点，
//! 但它们的子件是同一份。这里用 `merge_key` 去重（只展开第一个），其余节点
//! 只留 `assembly = true`、`children` 留空 —— core 合并时会取组内第一个带子件的，
//! 数量靠乘法算，不用把同一棵子树走 20 遍。
//!
//! ## 名称和零件号读的是**两个不同的属性**（用户第三次反馈这件事）
//!
//! * **名称** = `Product.Name`，即 CATIA 树里那一行的**实例名**（`支架.1`）。
//!   core 会把末尾 `.N` 去掉当名称显示。实例名读不出来时才退到
//!   `ReferenceProduct.Name`（此时名称列至少不是空的，但它只进名称列）。
//! * **零件号** = 产品的**零件编号**，按这个顺序取：
//!   1. `Product.PartNumber`；
//!   2. 空就退到 `Product.ReferenceProduct.PartNumber`（复制来的件常只有引用件上有编号）；
//!   3. 再退到**文件名去扩展名** —— `ReferenceProduct.Parent.Name`（文档名，
//!      `ABC-123.CATPart` → `ABC-123`）；个别版本取不到文档时，才拿
//!      `ReferenceProduct.Name` 试一次，**而且只认带 `.CATPart`/`.CATProduct` 后缀的值**
//!      （否则「支架总成」这种名字会顺着这条路混进编号列，正是前两次的毛病）。
//!   4. 引用件**脱载**（`ReferenceProduct` 直接报错）时走
//!      `Product.GetMasterShapeRepresentationPathName()`，从路径里取文件名 ——
//!      大装配里「属性框明明有编号、这里却读不到」多半就是这一种。
//!
//! **再也没有「拿引用件名当零件号」那一级了**。几路都读不到就留空，界面上显示
//! 「—」，并在警告里报出来 —— 空着比拿名字冒充强，前者一眼看得出缺什么。
//! 所以这里分三类计数：用文件名顶上的 / 编号和文件名都没有的 / COM 调用失败的，
//! 各带几个实例名当例子；**另外把「每一路读到了什么」记进 `Walk::trace`**，
//! 读不到时这句话就是排查的唯一线索。
//!
//! **调用方必须保证不在主线程**：这里是同步 COM 调用（见 `commands/bom.rs`）。
//!
//! 除了名称和零件号，每个实例还带一条**磁盘文件全路径**（[`path_of`]）：
//! 结构页不显示它，但它决定路径页能不能核对「件指到哪个目录」。两条来源
//! （引用件所属文档的 `FullName` / 主表示路径）都取不到时留空，不影响清单。

use std::collections::HashSet;

use windows::core::{BSTR, GUID};
use windows::Win32::System::Com::{IDispatch, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS};
use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VT_DISPATCH, VT_I4};

use carre_core::bom::{merge_key, RawNode};

use crate::catia::BomSnapshot;

/// 顶层实例数的上限：正常总成几百个，几万个只能是数据出了问题
/// （或者 `Count` 读到了别的东西），别让界面卡在那儿等一个没尽头的循环。
const MAX_TOP: i32 = 20_000;

/// 树节点总数（未合并）的上限。深装配一层套一层很容易上万，超过就停下并告警 ——
/// 半份清单比卡死好，而且告警里会写清是截断的。
const MAX_TOTAL: usize = 50_000;

/// 递归深度上限。CATIA 的产品树不会成环，但损坏的文档 / 递归引用会，
/// 有个硬上限才不至于把栈跑穿。
const MAX_DEPTH: i32 = 12;

pub fn read(expand: bool) -> Result<BomSnapshot, String> {
    let _scope = super::ComScope::new()?;
    let app = super::catia_app()?;
    let doc = super::property_object(&app, "ActiveDocument").map_err(|_| {
        "CATIA 里没有打开的文档。\n先在 CATIA 里打开要读的装配（.CATProduct）".to_string()
    })?;

    let file = text_of(&doc, "Name").unwrap_or_default();
    if !file.to_lowercase().ends_with(".catproduct") {
        let what = if file.is_empty() {
            "未命名文档".to_string()
        } else {
            file
        };
        return Err(format!(
            "当前激活的是「{what}」，不是产品（.CATProduct）。\n产品结构只在 .CATProduct 里，先切到装配再读。"
        ));
    }

    // ProductDocument.Product 是树的根；读件要读它的 Products 集合，
    // 根自己不是一个「件」（它是整个总成），不能算进清单。
    let root = super::property_object(&doc, "Product")
        .map_err(|_| format!("这个文档读不到产品结构：{file}"))?;
    let children = super::property_object(&root, "Products")
        .map_err(|_| format!("「{file}」没有子件（Product.Products 取不到）"))?;
    let count = int_of(&children, "Count").unwrap_or(0);
    if count > MAX_TOP {
        return Err(format!(
            "顶层有 {count} 个实例，超过上限 {MAX_TOP}。\n这通常是读到了别的集合，先确认 CATIA 里激活的是要读的那个装配。"
        ));
    }

    crate::log_info!(
        "读 BOM：{file}（顶层 {count} 个实例，{}）",
        if expand {
            "展开子件"
        } else {
            "只看顶层"
        }
    );

    let mut walk = Walk::default();
    let nodes = walk_products(&children, 1, &mut walk, expand);

    let mut warnings = walk.warnings();
    // 读不到零件号的件，把「每一路读到了什么」也写进日志：用户反馈时直接看这一段
    for line in &walk.trace {
        crate::log_info!("BOM 零件号诊断：{line}");
    }
    if walk.failed > 0 {
        warnings.push(format!(
            "有 {} 个实例读不出名字和零件号，已跳过",
            walk.failed
        ));
    }
    crate::log_info!(
        "读 BOM 完成：{} 个实例（{} 个装配）",
        walk.nodes,
        walk.assemblies
    );

    Ok(BomSnapshot {
        product: file,
        nodes,
        warnings,
    })
}

// ------------------------------------------------------------------ 递归读树

#[derive(Default)]
struct Walk {
    /// 读到的节点数（未合并，用来卡上限）
    nodes: usize,
    /// 用了文件名兜底的件（编号为空，但文档名在）
    stem_number: usize,
    stem_samples: Vec<String>,
    /// 编号和文件名都没有的（零件号会留空）
    empty_number: usize,
    empty_samples: Vec<String>,
    /// COM 调用失败（读不到）
    unreadable_number: usize,
    unreadable_samples: Vec<String>,
    /// 碰到过的装配数（界面用来标「装配」）
    assemblies: usize,
    /// 名字和零件号都读不到的实例
    failed: usize,
    /// 撞到总条数上限 / 深度上限
    truncated: bool,
    too_deep: bool,
    /// 零件号一路都没读到的件，逐个记下「每一路读到了什么」（最多 3 条，进警告）。
    /// 用户在 CATIA 属性框里明明看到编号、界面上却是「—」时，这条就是唯一的线索。
    trace: Vec<String>,
}

impl Walk {
    fn warnings(&self) -> Vec<String> {
        let mut list = Vec::new();
        if self.stem_number > 0 {
            list.push(format!(
                "有 {} 个件在 CATIA 里没有零件编号，已用文件名顶上（如 {}）",
                self.stem_number,
                samples(&self.stem_samples)
            ));
        }
        if self.empty_number > 0 {
            list.push(format!(
                "有 {} 个件的零件编号和文件名都读不到（如 {}），零件号留空 —— 在 CATIA 里补上编号后重读",
                self.empty_number,
                samples(&self.empty_samples)
            ));
        }
        if self.unreadable_number > 0 {
            list.push(format!(
                "有 {} 个件的零件编号读取失败（如 {}），零件号留空",
                self.unreadable_number,
                samples(&self.unreadable_samples)
            ));
        }
        if !self.trace.is_empty() {
            list.push(format!("零件号为什么读不到：{}", self.trace.join("；")));
        }
        if self.too_deep {
            list.push(format!("装配超过 {MAX_DEPTH} 层，更深的部分没有展开"));
        }
        if self.truncated {
            list.push(format!(
                "展开的件超过 {MAX_TOTAL} 条上限，只读了前面这些（清单不完整）"
            ));
        }
        list
    }
}

fn samples(list: &[String]) -> String {
    list.join("、")
}

/// 递归读一层 `Products` 集合，返回这一层的节点。`depth` 从 1（顶层）开始。
fn walk_products(products: &IDispatch, depth: i32, walk: &mut Walk, expand: bool) -> Vec<RawNode> {
    let count = int_of(products, "Count").unwrap_or(0);
    let mut out: Vec<RawNode> = Vec::with_capacity(count.max(0) as usize);
    // 这一层里已经展开过的合并键：同一个子装配装了几十次，子树只走一遍
    let mut expanded: HashSet<String> = HashSet::new();

    for index in 1..=count {
        if walk.nodes >= MAX_TOTAL {
            walk.truncated = true;
            break;
        }
        let Ok(item) = item_at(products, index) else {
            walk.failed += 1;
            continue;
        };

        // 引用件只取一次：名称兜底和零件号都要用它，别为同一个属性调两遍 COM
        let reference = super::property_object(&item, "ReferenceProduct").ok();
        let instance = name_of(&item, reference.as_ref());
        let part_number = number_of(&item, reference.as_ref(), &instance, walk);
        // 路径页要「这个件到底指到哪个文件」，与零件号分开读（读不到就空着，不影响清单）
        let path = path_of(&item, reference.as_ref());

        // 先取子集合：既用来判断「是不是装配」，展开时也直接复用
        let children = super::property_object(&item, "Products").ok();
        let child_count = children
            .as_ref()
            .and_then(|collection| int_of(collection, "Count").ok())
            .unwrap_or(0);
        let assembly = child_count > 0;

        if instance.is_empty() && part_number.is_empty() {
            walk.failed += 1;
            continue;
        }
        if assembly {
            walk.assemblies += 1;
        }
        walk.nodes += 1;

        let mut kids: Vec<RawNode> = Vec::new();
        if expand && assembly {
            let key = merge_key(&part_number, &instance);
            if depth >= MAX_DEPTH {
                walk.too_deep = true;
            } else if expanded.insert(key) {
                if let Some(collection) = children {
                    kids = walk_products(&collection, depth + 1, walk, expand);
                }
            }
        }

        out.push(RawNode {
            instance,
            part_number,
            path,
            assembly,
            children: kids,
        });
    }
    out
}

/// 这个实例指向的**磁盘文件全路径**（路径页用：核对“这个件是指到哪个目录的”）。
///
/// 两级，和零件号那几级是两回事 —— 零件号是「这个件叫什么」，路径是「它在哪」：
///
/// 1. `ReferenceProduct.Parent.FullName` —— 引用件所属**文档**的全路径。引用件已
///    加载时这条最准：那就是 CATIA 真正打开着的那个文件，路径页要核的就是它；
/// 2. `GetMasterShapeRepresentationPathName()` —— 链接指向的文档**没加载**时
///    （大装配里很常见）第 1 条取不到，但 CATIA 还留着主表示路径。
///
/// 都取不到就回空串：路径是补充信息，缺了不该让整份清单读不出来（界面上显示「—」）。
/// 读失败也不进 `Walk` 的警告 —— 路径读不到的原因（脱载 / 无主表示）和零件号读不到
/// 是同一批件，混进同一份清单会重复报。
pub(super) fn path_of(item: &IDispatch, reference: Option<&IDispatch>) -> String {
    // 1. 引用件所属文档的全路径
    if let Some(reference) = reference {
        if let Ok(parent) = super::property_object(reference, "Parent") {
            if let Some(path) = text_of(&parent, "FullName") {
                let path = path.trim().to_string();
                if !path.is_empty() {
                    return path;
                }
            }
        }
    }
    // 2. 主表示路径：脱载的件只剩这一条线索
    if let Ok(path) = text_method(item, "GetMasterShapeRepresentationPathName") {
        let path = path.trim().to_string();
        if !path.is_empty() {
            return path;
        }
    }
    String::new()
}

/// 名称：`Product.Name` —— CATIA 树里那一行的**实例名**。
///
/// 实例名真的读不出来时才退到引用件名：名称列空着的话整个件在表里就是「— —」，
/// 比「名字对了、编号缺着」更难查。**这条兜底只进名称列**，不参与零件号。
pub(super) fn name_of(item: &IDispatch, reference: Option<&IDispatch>) -> String {
    if let Some(name) = text_of(item, "Name").map(|name| name.trim().to_string()) {
        if !name.is_empty() {
            return name;
        }
    }
    reference
        .and_then(|reference| text_of(reference, "Name"))
        .map(|name| name.trim().to_string())
        .unwrap_or_default()
}

/// 零件号：`PartNumber` → 引用件编号 → **文件名去扩展名** → 主表示路径 → 空。
///
/// 文件名这一级是用户点名要的：自研件 / 子装配的 `PartNumber` 经常是空的，
/// 但文档名几乎总是「图号.CATPart」。
///
/// **没有「拿引用件名顶上」这一级**。引用件名常常就是名称列那个中文名，
/// 一旦流进编号列，界面上就分不清「这个件真的叫这个」和「什么都没读到」——
/// 这正是用户反复反馈的现象。读不到就回空串，界面上显示「—」并给警告。
///
/// 最后一级「主表示路径」是给**脱载的引用件**兜的：大装配里很多件的
/// `ReferenceProduct` 根本取不到（链接指向的文档没加载），但 CATIA 还留着它的
/// 主表示路径（`...\3D_5DA0-34552_000_FC303-034-1.CATPart`），文件名照样能用。
///
/// 空和读失败分开记：前者是 CATIA 里真的没填，后者是调用出错 ——
/// 两种情况处置不一样（一个要用户补编号，一个是程序的问题）。
fn number_of(
    item: &IDispatch,
    reference: Option<&IDispatch>,
    name: &str,
    walk: &mut Walk,
) -> String {
    // 每一路的结果都要记：读不到时这条线索就是唯一能查的东西（见 Walk::trace）
    let mut notes: Vec<String> = Vec::new();

    // 1. 自己的零件编号
    match text_strict(item, "PartNumber") {
        Ok(text) if !text.trim().is_empty() => return text.trim().to_string(),
        Ok(_) => notes.push("PartNumber 空".to_string()),
        Err(err) => {
            walk.unreadable_number += 1;
            if walk.unreadable_samples.len() < 3 {
                walk.unreadable_samples.push(display(name));
            }
            notes.push(format!("PartNumber 读失败（{err}）"));
        }
    }

    // 2~4. 引用件：编号 → 文档名 → 引用件名（必须像文件名）
    match reference {
        Some(reference) => {
            match text_strict(reference, "PartNumber") {
                Ok(text) if !text.trim().is_empty() => return text.trim().to_string(),
                Ok(_) => notes.push("引用件编号空".to_string()),
                Err(err) => notes.push(format!("引用件编号读失败（{err}）")),
            }
            if let Some(stem) = file_stem_of(reference) {
                return takes_stem(walk, name, stem);
            }
            notes.push("文档名不是 .CATPart / .CATProduct".to_string());
        }
        None => notes.push("ReferenceProduct 取不到（引用件可能没加载）".to_string()),
    }

    // 5. 主表示路径：脱载的件只剩这一条线索
    if let Some(stem) = master_path_stem(item) {
        return takes_stem(walk, name, stem);
    }
    notes.push("主表示路径也取不到".to_string());

    walk.empty_number += 1;
    if walk.empty_samples.len() < 3 {
        walk.empty_samples.push(display(name));
    }
    if walk.trace.len() < 3 {
        walk.trace
            .push(format!("{}〔{}〕", display(name), notes.join("；")));
    }
    String::new()
}

/// 用文件名顶上：计数 + 留样例（兜底不许静默）。
fn takes_stem(walk: &mut Walk, name: &str, stem: String) -> String {
    walk.stem_number += 1;
    if walk.stem_samples.len() < 3 {
        walk.stem_samples
            .push(format!("{} → {stem}", display(name)));
    }
    stem
}

/// 零件的**文件名去后缀**：`ReferenceProduct.Parent.Name` = `ABC-123.CATPart`
/// → `ABC-123`。
///
/// 为什么绕到 `.Parent`：`ReferenceProduct.Name` 是**部件的名字**（自研件上常常是
/// 「支架总成」），不是磁盘上的文件名；文档名才是那个 `.CATPart`。
///
/// 两条路：先 `.Parent.Name`；取不到（个别 CATIA 版本、或引用件没有独立文档）时
/// 再拿 `ReferenceProduct.Name` 试一次 —— **但它必须长得像 CATIA 文件名**才算数
/// （`.CATPart` / `.CATProduct`），否则「支架总成」会顺着这条路混进编号列。
pub(super) fn file_stem_of(reference: &IDispatch) -> Option<String> {
    if let Ok(parent) = super::property_object(reference, "Parent") {
        if let Some(stem) =
            text_of(&parent, "Name").and_then(|name| carre_core::bom::document_stem_of(&name))
        {
            return Some(stem);
        }
    }
    text_of(reference, "Name").and_then(|name| carre_core::bom::document_stem_of(&name))
}

/// 产品的**主表示路径** → 文件名去后缀。
///
/// `ReferenceProduct` 在「链接指向的文档没加载」时会直接报错（CATIA 的已知行为），
/// 这时 `GetMasterShapeRepresentationPathName()` 仍然给得出
/// `...\3D_5DA0-34552_000_FC303-034-1.CATPart`。老版本没有这个方法 → `None`。
pub(super) fn master_path_stem(item: &IDispatch) -> Option<String> {
    let path = text_method(item, "GetMasterShapeRepresentationPathName").ok()?;
    // 这条给的是**文件路径**（`...\D015\34\3D_5DA0-34552_000_FC303-034-1.CATPart`），
    // 所以不管有没有扩展名都能取主干：取最后一段、去掉像扩展名的那一截。
    let stem = carre_core::bom::document_stem(&path);
    if stem.trim().is_empty() {
        None
    } else {
        Some(stem)
    }
}

fn display(instance: &str) -> String {
    if instance.trim().is_empty() {
        "（无实例名）".to_string()
    } else {
        instance.trim().to_string()
    }
}

// ------------------------------------------------------------------ COM 取值

/// 读一个整数属性（`Products.Count`）。
pub(super) fn int_of(disp: &IDispatch, name: &str) -> Result<i32, String> {
    let value = invoke(disp, name, DISPATCH_PROPERTYGET, Vec::new())?;
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if inner.vt != VT_I4 {
            return Err(format!("CATIA.{name} 不是整数"));
        }
        Ok(inner.Anonymous.lVal)
    }
}

/// 读一个字符串属性；取不到 / 类型不对就是 `None`（名称这类字段本来就可能空）。
pub(super) fn text_of(disp: &IDispatch, name: &str) -> Option<String> {
    text_strict(disp, name).ok()
}

/// 和 `text_of` 一样，但**区分「空」和「读失败」**：
/// 返回 `Ok("")` = 属性有、值是空；`Err` = 调用失败 / 类型不对。
pub(super) fn text_strict(disp: &IDispatch, name: &str) -> Result<String, String> {
    let value = invoke(disp, name, DISPATCH_PROPERTYGET, Vec::new())?;
    text_in(&value)
}

/// 调一个**无参方法**取字符串（`GetMasterShapeRepresentationPathName`）。
/// 方法不存在 / 版本没有就是 `Err`，由调用方继续兜底。
pub(super) fn text_method(disp: &IDispatch, name: &str) -> Result<String, String> {
    let value = invoke(disp, name, DISPATCH_METHOD, Vec::new())?;
    text_in(&value)
}

/// VARIANT → 字符串。不是字符串就当「没有值」（CATIA 对空字段返回 VT_EMPTY），
/// 只有调用本身失败才算读取失败。
pub(super) fn text_in(value: &VARIANT) -> Result<String, String> {
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if !inner.vt.contains(VT_BSTR) {
            return Ok(String::new());
        }
        let bstr: &BSTR = &inner.Anonymous.bstrVal;
        Ok(bstr.to_string())
    }
}

/// `collection.Item(i)`：集合的下标从 1 开始。
pub(super) fn item_at(collection: &IDispatch, index: i32) -> Result<IDispatch, String> {
    let value = invoke(
        collection,
        "Item",
        DISPATCH_METHOD | DISPATCH_PROPERTYGET,
        vec![super::var_i4(index)],
    )?;
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if !inner.vt.contains(VT_DISPATCH) {
            return Err(format!("Products.Item({index}) 不是对象"));
        }
        // pdispVal 在 ManuallyDrop 里：先按引用取再 clone，直接 clone 会编译不过
        let dispatch: &Option<IDispatch> = &inner.Anonymous.pdispVal;
        dispatch
            .clone()
            .ok_or_else(|| format!("Products.Item({index}) 是空的"))
    }
}

/// 把 COM 对象包成 `VT_DISPATCH` 实参（用于 `Selection.Add(obj)` 这类方法）。
///
/// `obj.clone()` 会 AddRef 一次，VARIANT 析构时 `VariantClear` 会 Release 一次，
/// 正好抵消；所有权交给 VARIANT 后不能再手动 Release。
pub(super) fn var_dispatch(obj: &IDispatch) -> VARIANT {
    let mut value = VARIANT::default();
    unsafe {
        let inner = &mut *value.Anonymous.Anonymous;
        inner.vt = VT_DISPATCH;
        inner.Anonymous.pdispVal = std::mem::ManuallyDrop::new(Some(obj.clone()));
    }
    value
}

/// 通用的属性/方法调用。`args` 由调用方按**声明顺序**给，这里负责倒序摆放 ——
/// IDispatch 的实参是反着的（`rgvarg[0]` 是最后一个参数）。
pub(super) fn invoke(
    disp: &IDispatch,
    name: &str,
    flags: windows::Win32::System::Com::DISPATCH_FLAGS,
    args: Vec<VARIANT>,
) -> Result<VARIANT, String> {
    let dispid = super::dispid_of(disp, name)?;
    let null_iid = GUID::from_u128(0);
    let mut ordered = args;
    ordered.reverse();
    let params = DISPPARAMS {
        // 没有实参时给空指针：空 `Vec` 的 `as_mut_ptr()` 是个「对齐的假地址」，
        // 虽然 cArgs=0 时 COM 不会去读，但没必要留这么个东西在结构体里。
        rgvarg: if ordered.is_empty() {
            std::ptr::null_mut()
        } else {
            ordered.as_mut_ptr()
        },
        rgdispidNamedArgs: std::ptr::null_mut(),
        cArgs: ordered.len() as u32,
        cNamedArgs: 0,
    };
    let mut out = VARIANT::default();
    unsafe {
        disp.Invoke(
            dispid,
            &null_iid,
            0,
            flags,
            &params,
            Some(&mut out),
            None,
            None,
        )
        .map_err(|err| format!("调 CATIA.{name} 失败：{}", super::map_hresult(err)))?;
    }
    Ok(out)
}


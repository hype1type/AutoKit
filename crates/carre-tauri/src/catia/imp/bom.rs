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
//! 零件号怎么读（用户反馈过两次：「零件号显示的是实例名」）：
//!
//! 1. `Product.PartNumber`；
//! 2. 空就退到 `Product.ReferenceProduct.PartNumber`（复制来的件常只有引用件上有编号）；
//! 3. 再退到**文档名去扩展名**（`ReferenceProduct.Parent.Name`，`ABC-123.CATPart`
//!    → `ABC-123`）—— 自研件的 `PartNumber` 经常没填，但文件名基本就是图号；
//! 4. 再退到 `ReferenceProduct.Name`（被引用部件的名字，常常是个中文名）；
//! 5. 都没有才承认「没有」，交给 `carre_core::bom` 用实例名顶上。
//!
//! **第 3 种和第 5 种都必须报出来**。core 的兜底是静默的，界面上「编号真的叫这个」
//! 和「没读到 / 本来就是空的」长得一模一样 —— 不报的话用户永远只能猜。
//! 所以这里分别统计「用文件名顶上的」「属性为空且文件名也没有的」和「COM 读取失败」，
//! 各自带几个实例名当例子。
//!
//! **调用方必须保证不在主线程**：这里是同步 COM 调用（见 `commands/bom.rs`）。

use std::collections::HashSet;

use windows::core::{BSTR, GUID};
use windows::Win32::System::Com::{
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS, IDispatch,
};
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
    let doc = super::property_object(&app, "ActiveDocument")
        .map_err(|_| "CATIA 里没有打开的文档。\n先在 CATIA 里打开要读的装配（.CATProduct）".to_string())?;

    let file = text_of(&doc, "Name").unwrap_or_default();
    if !file.to_lowercase().ends_with(".catproduct") {
        let what = if file.is_empty() { "未命名文档".to_string() } else { file };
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
        if expand { "展开子件" } else { "只看顶层" }
    );

    let mut walk = Walk::default();
    let nodes = walk_products(&children, 1, &mut walk, expand);

    let mut warnings = walk.warnings();
    if walk.failed > 0 {
        warnings.push(format!("有 {} 个实例读不出名字和零件号，已跳过", walk.failed));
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
    /// 用了文件名兜底的件（属性为空，但文档名还在）
    stem_number: usize,
    stem_samples: Vec<String>,
    /// 连文档名都没有的（CATIA 里确实没编号）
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
}

impl Walk {
    fn warnings(&self) -> Vec<String> {
        let mut list = Vec::new();
        if self.stem_number > 0 {
            list.push(format!(
                "有 {} 个件在 CATIA 里没有零件号，已用文件名顶上（如 {}）",
                self.stem_number,
                samples(&self.stem_samples)
            ));
        }
        if self.empty_number > 0 {
            list.push(format!(
                "有 {} 个件的零件号和文件名都读不到（如 {}），已用实例名顶上",
                self.empty_number,
                samples(&self.empty_samples)
            ));
        }
        if self.unreadable_number > 0 {
            list.push(format!(
                "有 {} 个件的零件号读取失败（如 {}），已用实例名顶上",
                self.unreadable_number,
                samples(&self.unreadable_samples)
            ));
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

        let instance = text_of(&item, "Name").unwrap_or_default();
        let part_number = number_of(&item, &instance, walk);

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
            assembly,
            children: kids,
        });
    }
    out
}

/// 零件号：`PartNumber` → 引用件编号 → **文档名去扩展名** → 引用件名 → 空。
///
/// 文件名这一级是用户点名要的：自研件 / 子装配的 `PartNumber` 经常是空的，
/// 但文档名几乎总是「图号.CATPart」。它排在引用件名前面 —— 引用件名常常是个
/// 中文名（「支架总成」），拿来当零件号对不上图纸。
///
/// 空和读失败分开记：前者是 CATIA 里真的没填，后者是调用出错 ——
/// 两种情况处置不一样（一个要用户补编号，一个是程序的问题）。
fn number_of(item: &IDispatch, instance: &str, walk: &mut Walk) -> String {
    match text_strict(item, "PartNumber") {
        Ok(text) if !text.trim().is_empty() => return text,
        Ok(_) => {}
        Err(_) => {
            walk.unreadable_number += 1;
            if walk.unreadable_samples.len() < 3 {
                walk.unreadable_samples.push(display(instance));
            }
        }
    }

    if let Ok(reference) = super::property_object(item, "ReferenceProduct") {
        if let Ok(text) = text_strict(&reference, "PartNumber") {
            if !text.trim().is_empty() {
                return text;
            }
        }
        if let Some(stem) = document_stem_of(&reference) {
            walk.stem_number += 1;
            if walk.stem_samples.len() < 3 {
                walk.stem_samples.push(format!("{} → {stem}", display(instance)));
            }
            return stem;
        }
        if let Ok(text) = text_strict(&reference, "Name") {
            if !text.trim().is_empty() {
                return text;
            }
        }
    }

    walk.empty_number += 1;
    if walk.empty_samples.len() < 3 {
        walk.empty_samples.push(display(instance));
    }
    String::new()
}

/// 引用件的**文档名**去扩展名：`ReferenceProduct.Parent.Name` = `ABC-123.CATPart`
/// → `ABC-123`。
///
/// 为什么不直接读 `ReferenceProduct.Name`：那是部件的名字，自研件上经常是中文名；
/// 文档名才是磁盘上的文件名，和图纸号一致。`.Parent` 在个别 CATIA 版本上可能给
/// 的是别的东西（不是文档），那就返回 `None`，交给下一级兜底 —— 这里不许 unwrap。
fn document_stem_of(reference: &IDispatch) -> Option<String> {
    let parent = super::property_object(reference, "Parent").ok()?;
    let name = text_of(&parent, "Name")?;
    let stem = carre_core::bom::document_stem(&name);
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
fn int_of(disp: &IDispatch, name: &str) -> Result<i32, String> {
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
fn text_of(disp: &IDispatch, name: &str) -> Option<String> {
    text_strict(disp, name).ok()
}

/// 和 `text_of` 一样，但**区分「空」和「读失败」**：
/// 返回 `Ok("")` = 属性有、值是空；`Err` = 调用失败 / 类型不对。
fn text_strict(disp: &IDispatch, name: &str) -> Result<String, String> {
    let value = invoke(disp, name, DISPATCH_PROPERTYGET, Vec::new())?;
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if !inner.vt.contains(VT_BSTR) {
            // 不是字符串：当作「没有值」，不是读取失败（CATIA 对空字段就返回 VT_EMPTY）
            return Ok(String::new());
        }
        let bstr: &BSTR = &inner.Anonymous.bstrVal;
        Ok(bstr.to_string())
    }
}

/// `collection.Item(i)`：集合的下标从 1 开始。
fn item_at(collection: &IDispatch, index: i32) -> Result<IDispatch, String> {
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

/// 通用的属性/方法调用。`args` 由调用方按**声明顺序**给，这里负责倒序摆放 ——
/// IDispatch 的实参是反着的（`rgvarg[0]` 是最后一个参数）。
fn invoke(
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

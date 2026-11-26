//! 读 CATIA **当前激活产品**的顶层一层件（BOM 清单块用）。
//!
//! 为什么只读一层：这是和用户确认过的口径 —— 顶层 BOM 就是「这个总成下面装了
//! 什么」，子装配算一行（数量 = 实例数），不往下钻。全展平要递归几百上千个
//! IDispatch，慢且没有任何进度感，而多数时候核对的正是顶层这一层。
//!
//! 走 Rust 直连 COM（不跑 Python）：产品结构就是几个属性和一个集合，
//! `catia.rs` 里已经有连实例 / 取属性 / 读 DISPID 的那套，不必再维护一份脚本。
//!
//! **调用方必须保证不在主线程**：这里是同步 COM 调用（见 `commands/bom.rs`）。

use windows::core::{BSTR, GUID};
use windows::Win32::System::Com::{
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS, IDispatch,
};
use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VT_DISPATCH, VT_I4};

use carre_core::bom::Instance;

use crate::catia::BomSnapshot;

/// 顶层实例数的上限：正常总成几百个，几万个只能是数据出了问题
/// （或者 `Count` 读到了别的东西），别让界面卡在那儿等一个没尽头的循环。
const MAX_INSTANCES: i32 = 20_000;

pub fn read() -> Result<BomSnapshot, String> {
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
    if count > MAX_INSTANCES {
        return Err(format!(
            "顶层有 {count} 个实例，超过上限 {MAX_INSTANCES}。\n这通常是读到了别的集合，先确认 CATIA 里激活的是要读的那个装配。"
        ));
    }

    crate::log_info!("读 BOM：{file}（顶层 {count} 个实例）");
    let mut instances = Vec::with_capacity(count.max(0) as usize);
    let mut warnings: Vec<String> = Vec::new();
    let mut failed = 0usize;

    for index in 1..=count {
        let Ok(item) = item_at(&children, index) else {
            failed += 1;
            continue;
        };
        let instance = text_of(&item, "Name").unwrap_or_default();
        let part_number = text_of(&item, "PartNumber").unwrap_or_default();
        // 「名称」不止一个来源：`Nomenclature` 是 CATIA 的「名称」字段（多数件没填，
        // 也常被回填成编号），`DescriptionRef` 是「描述」—— 有的企业把中文名填在那里。
        // 按顺序取第一个**像名称**的：编号 / 实例名 / 文件名 / `Part1` 这类回填值由
        // `core::bom::usable_name` 挡掉，剩下的空着交给界面去标准件目录里找。
        let name = ["Nomenclature", "DescriptionRef"]
            .iter()
            .filter_map(|prop| text_of(&item, prop))
            .map(|text| carre_core::bom::usable_name(&text, &part_number, &instance))
            .find(|text| !text.is_empty())
            .unwrap_or_default();
        if instance.is_empty() && part_number.is_empty() {
            failed += 1;
            continue;
        }
        instances.push(Instance {
            instance,
            part_number,
            name,
        });
    }

    if failed > 0 {
        warnings.push(format!("有 {failed} 个实例读不出名字或零件号，已跳过"));
    }
    crate::log_info!("读 BOM 完成：{} 个实例", instances.len());

    Ok(BomSnapshot {
        product: file,
        instances,
        warnings,
    })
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
    let value = invoke(disp, name, DISPATCH_PROPERTYGET, Vec::new()).ok()?;
    unsafe {
        let inner = &*value.Anonymous.Anonymous;
        if !inner.vt.contains(VT_BSTR) {
            return None;
        }
        let bstr: &BSTR = &inner.Anonymous.bstrVal;
        Some(bstr.to_string())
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

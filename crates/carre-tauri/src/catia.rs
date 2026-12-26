//! CATIA V5 直连：走 COM 拿**当前正在运行**的 `CATIA.Application`，再用
//! `SystemService.ExecuteScript` 在 CATIA 进程内跑 `.catvbs` 宏。
//!
//! ## 为什么不是「脚本块 + pycatia」
//!
//! 整车环境（几万个零件）里用 Python + pycatia 搜一次要 22 秒：跨进程一次、
//! pycatia 逐层封装一次、CATIA 每次 Selection 变更还要刷新一次内部表示。
//! 这里换成「一次 COM 调用 → 宏在 CATIA 进程内跑完」，搜索和居中都不再跨进程。
//!
//! ```text
//! Rust(本文件)  --IDispatch-->  CATIA.exe
//!                                  └─ SystemService.ExecuteScript
//!                                       └─ <宏目录>\xxx.catvbs: CATMain(target)
//! ```
//!
//! 宏文件不打进 exe：运行时从「设置 → CATIA 宏」配的那个目录里读，
//! 改宏、加宏都不用重新编译。
//!
//! ## 几个必须踩对的点
//!
//! - **只连已运行的实例**：用 `GetActiveObject(CLSIDFromProgID("CATIA.Application"))`。
//!   绝对不要用 `CoCreateInstance`，那会**再开一个** CATIA。
//! - **参数是位置约定的**：`ExecuteScript(库目录, 1, 宏文件名, 函数名, 参数数组)`，
//!   库类型 1 = `catScriptLibraryTypeDirectory`（库名传的是**目录**，文件名单独传）。
//! - **IDispatch 的实参是倒序的**：`DISPPARAMS.rgvarg[0]` 是**最后一个**参数。
//! - **没有返回值可用**：VBScript 的 `Sub` 不返回东西，`ExecuteScript` 的返回
//!   值不可靠。所以宏把结论写到 `%TEMP%\carre_catia_result.txt`，这边读完再删。
//! - **宏里出任何未捕获错误都会在 CATIA 里弹模态框**，把调用方永久卡住，
//!   所以宏里全程 `On Error Resume Next`。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// 一次宏执行的结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatiaCenterResult {
    /// 第一个参数（定位宏里就是查找值）。
    pub target: String,
    /// 命中的对象个数（`Name` 匹配可能有多个，只取第一个）。
    pub matched: usize,
    /// 靠哪个字段命中的：`PartNumber` / `Name`。
    pub by_field: String,
    /// 宏自报的耗时（毫秒），含搜索 + 居中。
    pub elapsed_ms: u64,
    /// 给界面直接显示的一句话。
    pub message: String,
    /// 宏回写的其它 `key=value`（`ok/err/count/by/sel/cmd/ms` 这些保留键不算）。
    /// 键名约定就是条目里的块键，界面按同名块写回。
    pub outputs: BTreeMap<String, String>,
}

/// 一次 BOM 读取的原始结果（**未合并的树** —— 合并、算数量是纯逻辑，在 core 里）。
#[derive(Debug, Clone)]
pub struct BomSnapshot {
    /// 读到的是哪个产品（激活文档的文件名）。
    pub product: String,
    /// 产品树的直接子件（每个实例一个节点，同名多次出现就是多个节点）。
    pub nodes: Vec<carre_core::bom::RawNode>,
    pub warnings: Vec<String>,
}

/// 一次三维线束读取的原始结果（层级校验、长度汇总在 core 里）。
#[derive(Debug, Clone)]
pub struct Harness3DSnapshot {
    pub product: String,
    pub roots: Vec<carre_core::harness3d::RawNode>,
    pub warnings: Vec<String>,
}

/// 宏头里声明的一个参数 / 一个输出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroField {
    /// 宏里 `CATMain` 的形参名（`@out` 时是结果文件的键名）。
    pub name: String,
    /// 给人看的说明；没写就用名字顶上。
    pub label: String,
}

/// 宏自己声明的「接口」：几个参数、会回写哪些键。
///
/// 宏文件头写几行注释就行（不需要改宏逻辑）：
///
/// ```text
/// ' @param target 目标零件号
/// ' @param length 长度(mm)
/// ' @out 重量 单件重量
/// ' @out 孔数 孔位数量
/// ```
///
/// 不接收参数的宏写一行零参记号，避免被塞一个多余的实参：
///
/// ```text
/// ' @args 0
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroSchema {
    /// 声明过接口：执行时按声明的**个数与顺序**传参（可以为 0 个）。
    /// 没声明 = 老宏，按「最多一个 target」处理（多传一个参数 CATIA 会弹模态框）。
    pub declared: bool,
    pub params: Vec<MacroField>,
    pub outputs: Vec<MacroField>,
}

/// 解析宏头的 `@param` / `@out` 声明。纯文本解析，不碰 COM，方便测试。
pub fn parse_macro_schema(text: &str) -> MacroSchema {
    let mut schema = MacroSchema::default();
    for line in text.lines() {
        let Some((kind, rest)) = parse_directive(line) else {
            continue;
        };
        if kind == "args" {
            // `' @args 0`：明确声明「本宏不接收参数」。
            // 零参宏（`Sub CATMain()`）没有这个记号时会被当成老宏，
            // 前端可能按「最多一个 target」塞一个参数进去 —— VBScript 参数个数
            // 是严格的，多传一个 CATIA 会弹模态框，调用方就永远等不回来了。
            schema.declared = true;
            continue;
        }
        let mut parts = rest.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        let label = parts.next().unwrap_or("").trim();
        let field = MacroField {
            name: name.to_string(),
            label: if label.is_empty() {
                name.to_string()
            } else {
                label.to_string()
            },
        };
        let slot = if kind == "param" {
            &mut schema.params
        } else {
            &mut schema.outputs
        };
        // 同一个名字写两遍只认第一次：宏里重复声明属于笔误，别在界面上出现两行
        if !slot.iter().any(|item| item.name == field.name) {
            slot.push(field);
        }
    }
    // 只要声明过接口（参数、输出、或「零参」记号），执行时就**完全**按声明走：
    // 参数个数可以合法地为 0，不能再退回「最多一个 target」的老规则。
    schema.declared = schema.declared || !schema.params.is_empty() || !schema.outputs.is_empty();
    schema
}

/// 从一行注释里取出 `@param` / `@out` / `@args` 后面的内容。
///
/// VBScript 和 CATScript 的注释都是 `'`；`Rem` 也认（VBScript 的老写法）。
fn parse_directive(line: &str) -> Option<(&'static str, &str)> {
    let line = line.trim_start();
    let body = if let Some(rest) = line.strip_prefix('\'') {
        rest
    } else if line
        .get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case("rem "))
    {
        // `Rem` 后面跟空格才算注释，`Remark = 1` 不是
        line.get(4..)?
    } else {
        return None;
    };
    let body = body.trim_start();
    for (tag, kind) in [("@param", "param"), ("@out", "out"), ("@args", "args")] {
        if let Some(rest) = body.strip_prefix(tag) {
            // `@parameter` 不能当成 `@param`
            let separated = rest.chars().next().is_none_or(char::is_whitespace);
            if separated {
                return Some((kind, rest.trim_start()));
            }
        }
    }
    None
}

/// 宏文件 / 结果文件都可能是 ANSI（CATIA 的 FSO 写文件默认就是 ANSI，中文是 GBK），
/// 所以先按 UTF-8 读，读不通再按 GBK 解 —— 否则宏回写的中文值会变成乱码。
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            let (text, _, _) = encoding_rs::GBK.decode(bytes);
            text.into_owned()
        }
    }
}

/// CATIA 在不在。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatiaStatus {
    pub running: bool,
    pub message: String,
}

/// CATIA「文件系统宏库」认得的后缀。
///
/// 只有这两种：`.catvbs`（VBScript）和 `.CATScript`（CATScript）。Windows 上
/// 随手写的 `.vbs` **不是** CATIA 宏，`ExecuteScript` 会报 Unknown macro program，
/// 所以这里直接挡掉，免得用户以为放进去就能跑。
const MACRO_EXTS: &[&str] = &["catvbs", "catscript"];

/// 这个路径看起来是不是 CATIA 宏文件（后缀大小写不敏感）。
pub(crate) fn is_macro_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            MACRO_EXTS
                .iter()
                .any(|allowed| ext.eq_ignore_ascii_case(allowed))
        })
        .unwrap_or(false)
}

/// 结果文件里除「保留键」之外的键值，就是宏交回给条目的输出。
///
/// 保留键是这套机制自己用的协议字段（`ok=1`、`count=3`、`sel=1` 之类），
/// 它们不该被当成业务数据写回块 —— 否则条目里会冒出一个叫 `ok` 的块。
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(crate) fn collect_outputs(report: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    const RESERVED: &[&str] = &["ok", "err", "count", "by", "sel", "cmd", "ms"];
    report
        .iter()
        .filter(|(key, _)| {
            !RESERVED
                .iter()
                .any(|name| name.eq_ignore_ascii_case(key.trim()))
        })
        .map(|(key, value)| (key.trim().to_string(), value.clone()))
        .collect()
}

/// 找到要执行的宏，返回（库目录, 宏文件绝对路径）。
///
/// 只认**宏目录**里的文件：不把宏编进 exe、也不往数据目录里解一份。
/// 宏目录就是用户在「设置 → CATIA 宏」里配的那个（没配时退回脚本目录），
/// 改了宏文件当场生效，不用重新编译程序。
pub(crate) fn resolve_macro(script: &str) -> Result<(PathBuf, PathBuf), String> {
    if !is_macro_file(Path::new(script)) {
        return Err(format!(
            "不是 CATIA 宏文件：{script}\n\
             只认 .catvbs（VBScript）和 .CATScript（CATScript）—— 普通的 .vbs 不是 \
             CATIA 宏，改成 .catvbs 后缀就一样能跑。"
        ));
    }

    let dir = PathBuf::from(crate::commands::ui_extra::catia_macro_dir());
    let path = dir.join(script);
    if path.is_file() {
        return Ok((dir, path));
    }

    // 报错时把目录里现有的宏列出来：多数情况是名字拼错或拷错目录。
    let mut available: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|item| is_macro_file(item))
                .filter_map(|item| item.file_name()?.to_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    available.sort();
    let hint = if available.is_empty() {
        "宏目录里现在一个宏都没有。".to_string()
    } else {
        format!("宏目录里现有：{}", available.join("、"))
    };
    Err(format!(
        "宏文件不存在：{}\n{hint}\n\
         到「设置 → CATIA 宏」确认目录，或把宏文件拷进这个目录。",
        path.display()
    ))
}

/// 命令：CATIA 是否正在运行（设置页 / 块首屏用）。
///
/// **必须是 async**：Tauri 的同步 command 跑在主线程上，而 `ComScope` 会在
/// 当前线程调 `CoInitializeEx(COINIT_MULTITHREADED)` —— 主线程被 WebView2 要求是
/// STA，一旦在这里被改成 MTA，后续 WebView2 的操作就会崩（表现为「点一下界面就没了」）。
/// 所有碰 COM 的入口都必须进 `spawn_blocking`。
#[tauri::command]
pub async fn catia_status() -> CatiaStatus {
    tauri::async_runtime::spawn_blocking(imp::status)
        .await
        .unwrap_or_else(|err| CatiaStatus {
            running: false,
            message: format!("探测 CATIA 的后台线程异常：{err}"),
        })
}

/// 命令：跑一个 CATIA 宏。
///
/// `script` 是宏文件名（相对宏目录），`args` 按宏里 `@param` 的**声明顺序**传。
/// 没声明参数的宏只接受 0 或 1 个参数（VBScript 对参数个数是严格的，多传一个
/// CATIA 会弹模态框，调用方就永远等不回来）。
///
/// 走 `spawn_blocking`：COM 调用 + CATIA 里跑宏可能要几百毫秒到几秒，
/// 放在主线程会把窗口卡住（同步 command 就在主线程上跑）。
#[tauri::command]
pub async fn catia_center(script: String, args: Vec<String>) -> Result<CatiaCenterResult, String> {
    tauri::async_runtime::spawn_blocking(move || imp::center(&script, &args))
        .await
        .map_err(|e| format!("内部线程异常：{e}"))?
}

/// 读当前激活产品的件（BOM 清单块）。
///
/// `expand` = 是否钻到子装配里面（`false` 只看顶层一层）。
/// 同步 COM 调用 —— command 层必须把它放进 `spawn_blocking`。
pub fn read_bom(expand: bool) -> Result<BomSnapshot, String> {
    imp::read_bom(expand)
}

/// 读当前激活产品里的三维线束（几何线束 → 多分支 → 分支 → 束段）。
/// 同步 COM 调用 —— command 层必须把它放进 `spawn_blocking`。
pub fn read_harness3d() -> Result<Harness3DSnapshot, String> {
    imp::read_harness3d()
}

/// 读 CATIA 当前选择集里选中的分支 / 束段（点选读取）。
/// 同步 COM 调用 —— command 层必须把它放进 `spawn_blocking`。
pub fn read_harness3d_selected() -> Result<Harness3DSnapshot, String> {
    imp::read_harness3d_selected()
}

/// 命令：读宏头里声明的参数与输出（`' @param` / `' @out`）。
///
/// 纯文件读取，不碰 COM，所以是同步命令 —— 切宏时要立刻出参数表单，不该转后台。
#[tauri::command]
pub fn catia_macro_schema(script: String) -> Result<MacroSchema, String> {
    let (_dir, path) = resolve_macro(&script)?;
    let bytes =
        std::fs::read(&path).map_err(|err| format!("读宏文件失败（{}）：{err}", path.display()))?;
    Ok(parse_macro_schema(&decode_text(&bytes)))
}

// ---------------------------------------------------------------------------
// Windows 实现
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod imp {
    use std::collections::BTreeMap;
    use std::ffi::c_void;
    use std::path::Path;
    use std::time::Instant;

    use windows::core::{Interface, BSTR, GUID, HSTRING, PCWSTR};
    use windows::Win32::System::Com::{
        CLSIDFromProgID, CoInitializeEx, CoUninitialize, IDispatch, COINIT_MULTITHREADED,
        DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS,
    };
    use windows::Win32::System::Ole::{
        GetActiveObject, SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement,
    };
    use windows::Win32::System::Variant::{
        VARENUM, VARIANT, VT_ARRAY, VT_BSTR, VT_DISPATCH, VT_I4, VT_VARIANT,
    };

    use super::{BomSnapshot, CatiaCenterResult, CatiaStatus, Harness3DSnapshot};

    /// CATIA 的 ProgID。全大写 V5 就是这个。
    const PROGID: &str = "CATIA.Application";
    /// `catScriptLibraryTypeDirectory`：库名 = 目录，程序名 = 目录里的文件名。
    const CAT_SCRIPT_LIBRARY_TYPE_DIRECTORY: i32 = 1;
    /// 宏入口函数名（约定，和宏文件里一致）。
    const ENTRY: &str = "CATMain";
    /// 宏回写结果的固定落点（宏这侧用 FSO 的临时目录，正好也是 `%TEMP%`）。
    const RESULT_FILE: &str = "carre_catia_result.txt";
    /// 线程已经初始化过 COM（公寓模式不同）时 `CoInitializeEx` 的返回值。
    const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;

    mod bom;
    mod harness3d;

    /// 读当前激活产品的件（同步 COM，调用方负责放到后台线程）。
    pub fn read_bom(expand: bool) -> Result<BomSnapshot, String> {
        bom::read(expand)
    }

    /// 读当前激活产品里的三维线束（同步 COM，调用方负责放到后台线程）。
    pub fn read_harness3d() -> Result<Harness3DSnapshot, String> {
        harness3d::read()
    }

    /// 读 CATIA 当前选择集里选中的分支 / 束段（同步 COM，调用方负责放到后台线程）。
    pub fn read_harness3d_selected() -> Result<Harness3DSnapshot, String> {
        harness3d::read_selected()
    }

    pub fn status() -> CatiaStatus {
        let _scope = match ComScope::new() {
            Ok(scope) => scope,
            Err(err) => {
                return CatiaStatus {
                    running: false,
                    message: err,
                }
            }
        };
        match catia_app() {
            Ok(_) => CatiaStatus {
                running: true,
                message: "已连接运行中的 CATIA".to_string(),
            },
            Err(err) => CatiaStatus {
                running: false,
                message: err,
            },
        }
    }

    pub fn center(script: &str, args: &[String]) -> Result<CatiaCenterResult, String> {
        // 参数个数由前端按宏声明决定：宏没声明参数时面板只给一个「目标值」，
        // 空就是 0 个参数（`Sub CATMain()` 的老宏）。
        let script = script.trim();
        if script.is_empty() {
            return Err("没有选宏文件".to_string());
        }
        // 宏文件名必须是纯文件名：路径由「宏目录」决定，别让界面拼路径。
        if script.contains('/') || script.contains('\\') {
            return Err(format!("宏文件名不能带路径：{script}"));
        }
        let params: Vec<String> = args.iter().map(|text| text.trim().to_string()).collect();
        let target = params.first().cloned().unwrap_or_default();

        let (dir, macro_path) = super::resolve_macro(script)?;
        crate::log_info!(
            "CATIA 宏：{}（库目录 {}）",
            macro_path.display(),
            dir.display()
        );

        // 上一次的结果文件必须先删掉，否则「这次没写」会被当成「上次的结论」。
        let result_path = std::env::temp_dir().join(RESULT_FILE);
        let _ = std::fs::remove_file(&result_path);

        let started = Instant::now();
        let _scope = ComScope::new()?;
        let app = catia_app()?;
        crate::log_info!("已连上运行中的 CATIA（目标「{target}」）");
        let service = property_object(&app, "SystemService")?;
        // 硬崩溃（堆损坏 / access violation）不会写 crash.log，只会在这一行之后
        // 断了记录 —— 所以每个关键步骤都留一行，出问题能直接看出停在哪。
        crate::log_info!("准备 ExecuteScript（CATMain，参数 {} 个）", params.len());
        execute_script(&service, &dir, script, &params)?;
        crate::log_info!("ExecuteScript 返回，宏已执行完毕");

        // COM 调用返回 = 宏已经跑完（ExecuteScript 是同步的）。
        let report = read_report(&result_path);
        let _ = std::fs::remove_file(&result_path);
        // 除协议字段外，宏写什么键就带回来什么键（通常就是条目里的块键）
        let outputs = super::collect_outputs(&report);

        let elapsed_ms = report
            .get("ms")
            .and_then(|text| text.parse::<u64>().ok())
            .unwrap_or_else(|| started.elapsed().as_millis() as u64);
        let matched = report
            .get("count")
            .and_then(|text| text.parse::<usize>().ok())
            .unwrap_or(0);
        let by_field = report.get("by").cloned().unwrap_or_default();

        if report.is_empty() {
            // 宏不一定回写结果文件，那也不算失败：调用本身没报错，说明 CATIA
            // 已经把宏跑完了。只有约定「必须回写」的宏没写才是问题，而这是宏作者
            // 自己的约定，后端无从判断 —— 所以一律按「跑完了但没结论」报。
            return Ok(CatiaCenterResult {
                target: target.clone(),
                matched: 0,
                by_field: String::new(),
                elapsed_ms,
                outputs,
                message: format!(
                    "宏 {script} 已执行完成（{elapsed_ms} ms）。它没有回写结果文件，\
                     所以看不出有没有命中 —— 不写结果文件的宏这样是正常的。"
                ),
            });
        }
        // 只有宏自己写了 `ok` 才做成功判定：`ok` 是「定位宏」这套协议里的字段，
        // 通用宏（只回写业务数据）不该因为没写 `ok` 就被判成失败。
        // 宏自报「选中了几个」也必须校验（见 `check_report`）。
        check_report(&report, &target)?;

        // 居中用的是 StartCommand，三种命令名（内部 id 两种 + 本地化名）。
        // 三种都被拒时宏会写空 cmd：定位其实成功了，只是视图没动。
        let command = report.get("cmd").cloned().unwrap_or_default();
        let mut message = compose_message(script, &target, matched, &by_field, elapsed_ms);
        if report.contains_key("cmd") {
            if command.is_empty() {
                message
                    .push_str("；但居中命令一个都没被接受 —— 多半是装配设计工作台下不支持这个命令");
            } else if command != "Hdr" {
                message.push_str(&format!("；居中用的是备用命令（{command}）"));
            }
        }
        if !outputs.is_empty() {
            let list: Vec<String> = outputs
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect();
            message.push_str(&format!("；输出：{}", list.join("、")));
        }

        Ok(CatiaCenterResult {
            target,
            matched,
            by_field,
            elapsed_ms,
            message,
            outputs,
        })
    }

    /// 校验宏回写的结论：`ok` / `err` / `sel` 三个协议字段。
    ///
    /// 只有宏自己写了 `ok` 才判成败 —— 通用宏（只回写业务数据）不该因为没写 `ok`
    /// 就被当成失败。`sel` 必须校验：曾经出现过「宏说 ok、其实 Selection.Add 静默
    /// 失败」，界面上看起来定位成功、实际什么也没选。只在宏写了 `sel` 时才查。
    fn check_report(report: &BTreeMap<String, String>, target: &str) -> Result<(), String> {
        if let Some(flag) = report.get("ok") {
            if flag != "1" {
                let code = report.get("err").cloned().unwrap_or_default();
                return Err(match code.as_str() {
                    "empty_target" => "查找值为空".to_string(),
                    "no_active_document" => {
                        "CATIA 里没有打开的文档（先打开整车装配体）".to_string()
                    }
                    "no_selection_object" => "拿不到当前文档的 Selection".to_string(),
                    "not_found" => format!("没找到「{target}」：PartNumber 和 Name 都没命中"),
                    "item_failed" => "搜索结果取不回来（宏里 sel.Item(1) 失败）".to_string(),
                    "select_failed" => {
                        "搜到了，但没能把它留在选择集里（CATIA 拒绝了 Selection.Add）".to_string()
                    }
                    "" => "宏报告失败，但没给出原因码".to_string(),
                    other => format!("宏报告失败：{other}"),
                });
            }
        }

        let selected = report
            .get("sel")
            .and_then(|text| text.parse::<usize>().ok());
        if selected == Some(0) {
            return Err(format!(
                "宏跑完了，但「{target}」没留在 CATIA 的选择集里（Selection.Add 被拒）。\n\
                 手动在 CATIA 里选中它看看 —— 如果手动也选不上，说明命中的不是可选对象。"
            ));
        }
        Ok(())
    }

    /// 一句话结论。有的宏按 PartNumber 命中（`by` 有值），有的宏压根不搜索
    /// （通用宏）—— 后者不该被说成「已定位」，文案分开写。
    fn compose_message(
        script: &str,
        target: &str,
        matched: usize,
        by_field: &str,
        elapsed_ms: u64,
    ) -> String {
        if !by_field.is_empty() {
            format!("已定位「{target}」（按 {by_field}，命中 {matched} 个，用时 {elapsed_ms} ms）")
        } else if matched > 0 && target.is_empty() {
            // 通用宏写了 count= 就能说到「处理了几个对象」，比一句「跑完了」有用
            format!("宏 {script} 已执行完成（{elapsed_ms} ms，处理 {matched} 个对象）")
        } else if matched > 0 {
            format!(
                "宏 {script} 已执行完成（{elapsed_ms} ms，参数「{target}」，处理 {matched} 个对象）"
            )
        } else if target.is_empty() {
            format!("宏 {script} 已执行完成（{elapsed_ms} ms，未传参数）")
        } else {
            format!("宏 {script} 已执行完成（{elapsed_ms} ms，参数「{target}」）")
        }
    }

    // ------------------------------------------------------------------ COM

    /// COM 的一次性初始化。用 MTA：对方是 out-of-proc 的 exe 服务器，
    /// MTA 不需要消息泵，在异步线程池里最省事。
    struct ComScope {
        uninit: bool,
    }

    impl ComScope {
        fn new() -> Result<Self, String> {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr.is_ok() {
                Ok(Self { uninit: true })
            } else if hr.0 == RPC_E_CHANGED_MODE {
                // 这个线程已经初始化过（可能是 STA，比如主线程）—— 直接用。
                Ok(Self { uninit: false })
            } else {
                Err(format!("COM 初始化失败（0x{:08X}）", hr.0 as u32))
            }
        }
    }

    impl Drop for ComScope {
        fn drop(&mut self) {
            if self.uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    /// 取**已经在运行**的 CATIA.Application。
    fn catia_app() -> Result<IDispatch, String> {
        unsafe {
            let progid = HSTRING::from(PROGID);
            let clsid = CLSIDFromProgID(PCWSTR(progid.as_ptr()))
                .map_err(|e| format!("CATIA 没有注册到本机（CLSIDFromProgID 失败）：{e}"))?;
            let mut unknown = None;
            // 注意：GetActiveObject 找不到已运行实例时会失败，这正是我们要的行为
            // —— 不能退化成 CoCreateInstance，那会新开一个 CATIA。
            GetActiveObject(&clsid, None, &mut unknown).map_err(map_hresult)?;
            let unknown = unknown.ok_or_else(|| "CATIA 没有返回 COM 对象".to_string())?;
            unknown
                .cast::<IDispatch>()
                .map_err(|e| format!("CATIA.Application 不支持自动化接口：{e}"))
        }
    }

    /// 读一个返回对象的属性（`SystemService`，将来要读 `Documents` 也走这里）。
    fn property_object(disp: &IDispatch, name: &str) -> Result<IDispatch, String> {
        let dispid = dispid_of(disp, name)?;
        let null_iid = GUID::from_u128(0);
        let params = DISPPARAMS::default();
        let mut out = VARIANT::default();
        unsafe {
            disp.Invoke(
                dispid,
                &null_iid,
                0,
                DISPATCH_PROPERTYGET,
                &params,
                Some(&mut out),
                None,
                None,
            )
            .map_err(|e| format!("取 CATIA.{name} 失败：{e}"))?;
            let inner = &*out.Anonymous.Anonymous;
            if !inner.vt.contains(VT_DISPATCH) {
                return Err(format!("CATIA.{name} 不是自动化对象"));
            }
            // 先按引用取，再 clone：`pdispVal` 在 ManuallyDrop 里，
            // 直接 `.clone()` 会被解析成「把 Option 移出来」，编译不过。
            let dispatch: &Option<IDispatch> = &inner.Anonymous.pdispVal;
            dispatch
                .clone()
                .ok_or_else(|| format!("CATIA.{name} 是空的"))
        }
    }

    /// 名字 → DISPID（晚绑定，不依赖类型库 / 版本号）。
    fn dispid_of(disp: &IDispatch, name: &str) -> Result<i32, String> {
        let wide = HSTRING::from(name);
        let names = [PCWSTR(wide.as_ptr())];
        let null_iid = GUID::from_u128(0);
        let mut dispid = 0i32;
        unsafe {
            disp.GetIDsOfNames(&null_iid, names.as_ptr(), 1, 0, &mut dispid)
                .map_err(|e| format!("CATIA 对象里没有成员「{name}」：{e}"))?;
        }
        Ok(dispid)
    }

    /// 调 `SystemService.ExecuteScript(目录, 1, 宏文件, 函数名, 参数数组)`。
    fn execute_script(
        service: &IDispatch,
        dir: &Path,
        file: &str,
        args: &[String],
    ) -> Result<(), String> {
        let dispid = dispid_of(service, "ExecuteScript")?;

        // 参数数组：CATSafeArrayVariant，每个元素是一个 BSTR。
        let mut items: Vec<VARIANT> = args.iter().map(|text| var_bstr(text)).collect();
        // 注意：所有权在这里就交给 VARIANT 了，它析构时会 VariantClear →
        // SafeArrayDestroy。**绝对不能再自己 SafeArrayDestroy 一次**（见下方注释）。
        let array = var_variant_array(&mut items)?;

        let dir_text = dir.to_string_lossy().to_string();
        // IDispatch 的实参是**倒序**放的：rgvarg[0] 是最右边那个参数。
        let mut call_args = [
            array,
            var_bstr(ENTRY),
            var_bstr(file),
            var_i4(CAT_SCRIPT_LIBRARY_TYPE_DIRECTORY),
            var_bstr(&dir_text),
        ];
        let params = DISPPARAMS {
            rgvarg: call_args.as_mut_ptr(),
            rgdispidNamedArgs: std::ptr::null_mut(),
            cArgs: call_args.len() as u32,
            cNamedArgs: 0,
        };
        let null_iid = GUID::from_u128(0);
        let flags: DISPATCH_FLAGS = DISPATCH_METHOD;
        unsafe {
            service
                .Invoke(dispid, &null_iid, 0, flags, &params, None, None, None)
                .map_err(|e| format!("执行宏失败：{}", map_hresult(e)))?;
        }
        Ok(())
    }

    // -------------------------------------------------------- VARIANT 构造

    pub(super) fn var_bstr(text: &str) -> VARIANT {
        let mut value = VARIANT::default();
        unsafe {
            let inner = &mut *value.Anonymous.Anonymous;
            inner.vt = VT_BSTR;
            // 用 ManuallyDrop 包住：VARIANT 的 Drop（VariantClear）会按 vt 去
            // SysFreeString，所以 BSTR 的释放交给 COM，Rust 这边不能再放一次。
            inner.Anonymous.bstrVal = std::mem::ManuallyDrop::new(BSTR::from(text));
        }
        value
    }

    fn var_i4(number: i32) -> VARIANT {
        let mut value = VARIANT::default();
        unsafe {
            let inner = &mut *value.Anonymous.Anonymous;
            inner.vt = VT_I4;
            inner.Anonymous.lVal = number;
        }
        value
    }

    /// 把一组 VARIANT 装成 `VT_ARRAY | VT_VARIANT`。
    ///
    /// ## 所有权（踩过的坑，别再改回去）
    ///
    /// `windows` 的 `VARIANT` **自己实现了 `Drop`**（`extensions/.../Variant.rs`，
    /// 内部调 `VariantClear`）。所以只要 `parray` 被放进 VARIANT，数组的销毁就
    /// 归它管：`Drop` → `VariantClear` → `SafeArrayDestroy`。
    ///
    /// 之前这里额外套了一个 `SafeArrayGuard` 手动 `SafeArrayDestroy`，结果同一块
    /// 堆被释放两次 —— 进程直接以 `0xc0000374`（堆损坏）退出，Windows 事件日志里
    /// 只写「错误模块 ntdll.dll」，看不出是哪儿，表现就是「点一下窗口就没了」。
    ///
    /// 所以：**成功时返回的 VARIANT 独占 SAFEARRAY，调用方一律不要手动销毁**；
    /// 只有在中途失败、数组还没交给 VARIANT 时，才由这里自己 `SafeArrayDestroy`。
    fn var_variant_array(items: &mut [VARIANT]) -> Result<VARIANT, String> {
        unsafe {
            let array = SafeArrayCreateVector(VT_VARIANT, 0, items.len() as u32);
            if array.is_null() {
                return Err("创建 SAFEARRAY 失败".to_string());
            }
            for (index, item) in items.iter_mut().enumerate() {
                let at = index as i32;
                // SafeArrayPutElement 对 VT_VARIANT 元素会 VariantCopy 一份，
                // 数组自己持有副本，和 items 里的源对象互不相干。
                if let Err(err) =
                    SafeArrayPutElement(array, &at, item as *const VARIANT as *const c_void)
                {
                    // 还没包进 VARIANT，销毁责任还在本函数
                    let _ = SafeArrayDestroy(array);
                    return Err(format!("写 SAFEARRAY 失败：{err}"));
                }
            }
            let mut value = VARIANT::default();
            let inner = &mut *value.Anonymous.Anonymous;
            inner.vt = VARENUM(VT_ARRAY.0 | VT_VARIANT.0);
            inner.Anonymous.parray = array;
            Ok(value)
        }
    }

    // ---------------------------------------------------------------- 结果

    /// 读宏回写的 `key=value` 行；文件不在 / 读不出来就是空表。
    ///
    /// 按 ANSI（GBK）兼容解码：宏是 VBScript 用 FSO 写的，默认不是 UTF-8，
    /// 直接 `read_to_string` 遇到中文值会整个失败，结果就是「明明写了却什么都没回写」。
    fn read_report(path: &Path) -> BTreeMap<String, String> {
        let Ok(bytes) = std::fs::read(path) else {
            return BTreeMap::new();
        };
        super::decode_text(&bytes)
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
            .collect()
    }

    /// 把 COM 的错误码翻成人话 —— 原始 HRESULT 对用户没有意义。
    fn map_hresult(err: windows::core::Error) -> String {
        let code = err.code().0 as u32;
        let hint = match code {
            0x8004_01E3 => "CATIA 没有在运行（或者它是以别的权限级别 / 别的用户身份启动的）",
            0x8004_0154 => "本机没有注册 CATIA",
            0x8008_0005 => "CATIA 启动失败",
            0x8001_0001 => "CATIA 正忙（可能弹着对话框，先关掉它）",
            0x8001_010A => "CATIA 正忙，稍后重试",
            0x8001_0108 => "与 CATIA 的连接已断开（它可能已经被关掉了）",
            _ => "COM 调用失败",
        };
        format!("{hint}：{}（0x{code:08X}）", err.message())
    }

    #[cfg(test)]
    #[path = "../../catia_com_tests.rs"]
    mod tests;
}

#[cfg(not(windows))]
mod imp {
    use super::{CatiaCenterResult, CatiaStatus};

    pub fn status() -> CatiaStatus {
        CatiaStatus {
            running: false,
            message: "CATIA 直连只支持 Windows".to_string(),
        }
    }

    pub fn center(_script: &str, _args: &[String]) -> Result<CatiaCenterResult, String> {
        Err("CATIA 直连只支持 Windows".to_string())
    }

    pub fn read_bom(_expand: bool) -> Result<super::BomSnapshot, String> {
        Err("CATIA 直连只支持 Windows".to_string())
    }

    pub fn read_harness3d() -> Result<super::Harness3DSnapshot, String> {
        Err("CATIA 直连只支持 Windows".to_string())
    }

    pub fn read_harness3d_selected() -> Result<super::Harness3DSnapshot, String> {
        Err("CATIA 直连只支持 Windows".to_string())
    }
}

#[cfg(test)]
#[path = "catia_tests.rs"]
mod tests;

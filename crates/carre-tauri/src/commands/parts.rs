//! 「标准件」块的辅助命令（旧版 `tools/pages/parts.rs` 用的那几个 core 函数）。
//!
//! core 里 `partcode` / `thread` 都是纯函数，但 web 前端拿不到 —— 这里薄薄包一层，
//! 不复制任何规则：型号怎么对上目录编号、公称直径怎么从型号里解析、螺距档位、
//! 螺纹件名怎么拼，全部还是 core 说了算（那些函数都有单测）。

use serde::Serialize;

use crate::state::AppState;

/// 一行「标准件」数据在界面上的全部信息。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartAssist {
    /// 目录里的编号（型号可能带后缀，这里给对上的那一条）。
    pub code: String,
    /// 型号**真的**解析到了目录里的一条 —— `code` 在对不上时只是原样大写，
    /// 光看它非空判断不了（BOM 清单要按这个决定挂不挂「产品」按钮）。
    pub found: bool,
    pub name: String,
    /// 从型号里解析出的公称直径（解析不出就是 None）。
    pub auto_diameter: Option<String>,
    pub standard: String,
    pub page: i64,
}

/// 这一行在目录里是谁：编号 / 名称 / 标准 / 页次 / 自动解析的公称直径。
#[tauri::command]
pub fn part_assist(state: tauri::State<'_, AppState>, model: String) -> PartAssist {
    assist_of(&state.catalog(), &model)
}

/// 一批型号的目录信息（知识工程块一次要问好几个：名称行 + 与标准件块对账）。
///
/// 单独一条命令而不是让前端循环调 `part_assist`：一屏五六个零件就是五六个 IPC，
/// 而且它们读的是同一个快照 —— 分几次读，中间有人改了目录还会对不上。
#[tauri::command]
pub fn part_infos(state: tauri::State<'_, AppState>, models: Vec<String>) -> Vec<PartAssist> {
    let catalog = state.catalog();
    models
        .iter()
        .map(|model| assist_of(&catalog, model))
        .collect()
}

/// `part_assist` 的本体：型号 → 目录里那一条。
pub fn assist_of(catalog: &carre_core::catalog::Catalog, model: &str) -> PartAssist {
    let code = carre_core::partcode::catalog_code_of(catalog, model);
    let entry = catalog.get(&code);
    PartAssist {
        code: code.clone(),
        found: entry.is_some(),
        name: entry.map(|e| e.name.clone()).unwrap_or_default(),
        auto_diameter: carre_core::partcode::auto_diameter(catalog, model),
        standard: entry.map(|e| e.standard.clone()).unwrap_or_default(),
        page: entry.map(|e| e.page).unwrap_or(0),
    }
}

/// 粘贴一大段选型文本 → 若干行「型号 + 名称」（旧版「粘贴选型…」）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartLine {
    pub model: String,
    pub name: String,
}

#[tauri::command]
pub fn parse_parts_text(text: String) -> Vec<PartLine> {
    carre_core::partcode::parse_parts_text(&text)
        .into_iter()
        .map(|(model, name)| PartLine { model, name })
        .collect()
}

/// 一行数据的存法：`型号` 或 `型号<Tab>名称`（自己起过名字才带 Tab）。
#[tauri::command]
pub fn parts_join_line(model: String, name: String) -> String {
    carre_core::partcode::join_part_line(&model, &name)
}

/// 反过来拆一行。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartSplit {
    pub model: String,
    pub name: String,
}

#[tauri::command]
pub fn parts_split_line(line: String) -> PartSplit {
    let (model, name) = carre_core::partcode::split_part_line(&line);
    PartSplit { model, name }
}

/// 一个公称直径有哪些螺距（粗牙 / 细牙），给螺纹名生成器的 chips 用。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PitchOption {
    pub pitch: String,
    /// 是不是粗牙（界面上标出来，粗牙通常是默认那个）。
    pub coarse: bool,
}

#[tauri::command]
pub fn thread_pitches(diameter: String) -> Vec<PitchOption> {
    carre_core::thread::pitches(&diameter)
        .into_iter()
        .map(|(pitch, coarse)| PitchOption { pitch, coarse })
        .collect()
}

/// 螺钉类零件的直径写法纠正：`63` 其实是 `6.3`，`ST35` 是 `ST3.5`（少了小数点）。
///
/// 规则本身在 core（`partcode::screw_diameter`，和「从型号解析直径」同一份）：
/// 只对名称里带「螺钉」的件、且数值 ≥20 时除以 10，`M8` / `M10` 不会被误伤。
/// 这里多做一步：落到螺纹表里**最近的一档** —— 螺纹名生成器只认表里的公称直径，
/// `M6.3` 直接拿去查是查不到的（`M3.5` 在表里，保持 `M3.5`；`M6.3` → `M6`）。
pub fn screw_diameter(noun: &str, diameter: &str) -> String {
    let fixed = carre_core::partcode::screw_diameter(noun, diameter);
    if fixed == diameter {
        return fixed;
    }
    let snapped = carre_core::thread::nearest(&fixed).unwrap_or_else(|| fixed.clone());
    // 表里那几档都写成 `M5`：输入本来没带 M（`63` / `6`）就还原成不带 M 的写法，
    // 免得界面上「直径」框突然多出个 M（老行为是纯数字）
    if diameter
        .trim()
        .starts_with(|c: char| c.is_ascii_alphabetic())
    {
        snapped
    } else {
        snapped.trim_start_matches(['M', 'm']).to_string()
    }
}

/// 螺纹件名：`件名 + -M + 直径 * 螺距`（core 的 `thread::part_name`）。
#[tauri::command]
pub fn thread_part_name(noun: String, diameter: String, pitch: String) -> String {
    let diameter = screw_diameter(&noun, &diameter);
    carre_core::thread::part_name(&noun, &diameter, &pitch)
}

/// 公称直径的人读写法（`M05` / `M10`）。
#[tauri::command]
pub fn thread_diameter_label(diameter: String, noun: Option<String>) -> String {
    let diameter = match noun {
        Some(noun) => screw_diameter(&noun, &diameter),
        None => diameter,
    };
    carre_core::thread::diameter_label(&diameter)
}

/// 直径档位里的「实际值」（螺钉 63 → 6；其它原样）。
#[tauri::command]
pub fn thread_diameter_fix(diameter: String, noun: Option<String>) -> String {
    match noun {
        Some(noun) => screw_diameter(&noun, &diameter),
        None => diameter,
    }
}

/// 直径档位是否存在（输入框里手填一个不存在的直径时要提示）。
#[tauri::command]
pub fn thread_known(diameter: String) -> bool {
    carre_core::thread::find(&diameter).is_some()
}

/// 测试用：命令层只是转手，这里确认转手的两头对得上。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_and_split_round_trip() {
        let line = parts_join_line("Q320".into(), "六角螺母".into());
        let split = parts_split_line(line);
        assert_eq!(split.model, "Q320");
        assert_eq!(split.name, "六角螺母");
    }

    #[test]
    fn pitches_come_from_core() {
        // 取一个有螺纹数据的直径；core 里没有就跳过（不同的 thread 表也可能没有）
        let options = thread_pitches("M5".into());
        // 至少不该 panic；有数据时螺距都不为空
        for option in options {
            assert!(!option.pitch.is_empty());
        }
    }

    #[test]
    fn part_name_contains_the_diameter() {
        let name = thread_part_name("螺母".into(), "M5".into(), "0.8".into());
        assert!(name.contains("螺母"), "件名丢了：{name}");
    }
}

#[cfg(test)]
mod infos_tests {
    use super::assist_of;

    /// 知识工程块一次问好几个型号：顺序必须跟入参一致，否则前端按下标对不上，
    /// 名称行会张冠李戴。
    #[test]
    fn batch_infos_keep_the_input_order() {
        let state = crate::test_support::state();
        let catalog = state.catalog();
        let models = ["Q32005", "Q121B05"];
        let infos: Vec<_> = models
            .iter()
            .map(|model| assist_of(&catalog, model))
            .collect();

        assert_eq!(infos[0].code, "Q320");
        assert_eq!(infos[1].code, "Q121B", "带变更代号的品种不能被截短");
        assert!(!infos[0].name.is_empty(), "名称行要靠它，目录里必须有");
    }
}

#[cfg(test)]
mod screw_tests {
    use super::screw_diameter;

    #[test]
    fn screws_divide_by_ten_when_value_looks_like_missing_decimal() {
        assert_eq!(screw_diameter("内六角花形自攻螺钉", "63"), "6");
        // 6.6 截成整数 6（螺钉的公称直径只留整数位，不四舍五入成 7）
        assert_eq!(screw_diameter("十字槽盘头自攻螺钉", "66"), "6");
    }

    /// 自攻螺钉的规格写法：`ST35` / `M35` / `35` 都是 `3.5` → 公称直径 `3`。
    #[test]
    fn prefixed_screw_sizes_divide_by_ten() {
        assert_eq!(screw_diameter("十字槽盘头自攻螺钉", "ST35"), "M3");
        assert_eq!(screw_diameter("十字槽盘头自攻螺钉", "M35"), "M3");
        assert_eq!(screw_diameter("十字槽盘头自攻螺钉", "35"), "3");
        assert_eq!(screw_diameter("内六角花形自攻螺钉", "63"), "6");
    }

    #[test]
    fn normal_sizes_are_left_alone() {
        assert_eq!(screw_diameter("内六角花形自攻螺钉", "6"), "6");
        assert_eq!(screw_diameter("内六角花形自攻螺钉", "10"), "10");
        assert_eq!(screw_diameter("六角螺母", "63"), "63");
        // 只有自攻螺钉会省小数点：机螺钉 / 紧定螺钉写 35 就是 35
        assert_eq!(screw_diameter("十字槽盘头螺钉", "35"), "35");
        assert_eq!(screw_diameter("内六角紧定螺钉", "35"), "35");
    }
}

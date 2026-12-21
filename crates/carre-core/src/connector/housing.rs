//! 护套（`DJ` 分类 3 / 7）的拆段。
//!
//! 和端子是两套文法（端子分类 2/4/6/8），所以分文件：改一边不会碰到另一边。
//! 所有表（用途代号、配用代号、分类）都在父模块 `connector.rs` 里，这边只按位置切。
//!
//! 语法：`DJ` `[用途]` `分类` `孔数(2位)` `设计序号` `[变形]` `—` `插片宽` `—` `配用(2位)`
//!
//! 例：`DJ7011-6.3-21` = 1 孔、6.3 mm 插片宽、插座护套（母端）；
//!     `DJD704-1.8-11` = 灯用、4 孔、1.8 mm、插头护套（公端）。

use super::*;

// ─────────────────────────── 护套 ───────────────────────────
//
// `DJ` `[用途]` `分类` `孔数(2位)` `设计序号` `[变形]` `—` `插片宽` `—` `配用(2位)`
//
// 例：`DJ7011-6.3-21` = 1 孔、6.3 mm 插片宽、插座护套（母端）；
//     `DJD704-1.8-11` = 灯用、4 孔、1.8 mm、插头护套（公端）。

pub(super) fn parse_housing(mut out: Parsed, rest: &str) -> Parsed {
    let mut pieces = rest.splitn(3, '-');
    let head = pieces.next().unwrap_or("");
    let spec = pieces.next();
    let alloc = pieces.next();

    let chars: Vec<char> = head.chars().collect();
    let mut at = 0usize;

    read_application(&mut out, &chars, &mut at);
    if let Err(notes) = read_category(&mut out, &chars, &mut at) {
        return out.fail(notes);
    }
    read_pins_and_serial(&mut out, &chars, &mut at);

    let has_spec = read_spec(&mut out, spec);
    let has_alloc = read_alloc(&mut out, alloc);

    // ── 结论 ──
    let bad = out.segments.iter().filter(|segment| !segment.ok).count();
    out.confidence = if bad == 0 && has_spec && has_alloc {
        90
    } else if bad == 0 {
        65
    } else {
        55
    };
    out.kind = if bad == 0 {
        "housing".to_string()
    } else {
        "unknown".to_string()
    };
    out.title = title_of_housing(&out);
    out.spec_key = housing_key(&out);
    out
}

/// 用途代号（`DJ` `[用途]` …）：普通护套不写，写了的才有。命中与否都记一段。
fn read_application(out: &mut Parsed, chars: &[char], at: &mut usize) {
    let Some(c) = chars.first() else { return };
    if !c.is_ascii_alphabetic() {
        return;
    }
    let code = c.to_string();
    let name = lookup(APPLICATIONS, &code);
    out.segments.push(Segment::new(
        &code,
        "用途",
        name.unwrap_or(""),
        name.is_some(),
    ));
    if name.is_none() {
        out.notes
            .push(format!("用途代号「{code}」不在表里（Y/J/D/B/K/F）"));
    }
    *at = 1;
}

/// 分类号：护套只有 7（扁平）/ 3（圆柱形）。返回 `Err(说明)` 表示这条型号不是护套。
fn read_category(out: &mut Parsed, chars: &[char], at: &mut usize) -> Result<(), Vec<String>> {
    let Some(category) = chars.get(*at).map(|c| c.to_string()) else {
        return Err(vec![
            "「DJ」后面没有分类号：护套写成 DJ + 分类(7 扁平 / 3 圆柱) + 孔数两位 …".to_string(),
        ]);
    };
    let Some(category_name) = lookup(HOUSING_CATEGORIES, &category) else {
        out.segments
            .push(Segment::new(&category, "分类号", "", false));
        return Err(vec![format!(
            "分类号 {category} 不是护套的 7（扁平）/ 3（圆柱形）—— 端子的分类是 2/4/6/8，两套别混用"
        )]);
    };
    out.segments
        .push(Segment::new(&category, "分类号", category_name, true));
    *at += 1;
    Ok(())
}

/// 孔数（固定两位）+ 设计序号 + 变形代号，都是「按位置切」，所以放在一起。
fn read_pins_and_serial(out: &mut Parsed, chars: &[char], at: &mut usize) {
    let pins: String = chars.iter().skip(*at).take(2).collect();
    let pins_ok = pins.len() == 2 && pins.chars().all(|c| c.is_ascii_digit());
    if pins_ok {
        let count: u32 = pins.parse().unwrap_or(0);
        out.segments
            .push(Segment::new(&pins, "孔数", &format!("{count} 孔"), true));
        *at += 2;
    } else {
        out.segments.push(Segment::new(&pins, "孔数", "", false));
        out.notes
            .push("孔数是固定两位：01 = 1 孔，35 = 35 孔".to_string());
    }

    let rest_head: String = chars.iter().skip(*at).collect();
    let serial: String = rest_head
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if !serial.is_empty() {
        out.segments
            .push(Segment::new(&serial, "设计序号", "", true));
    }
    let deform: String = rest_head
        .chars()
        .skip(serial.chars().count())
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if !deform.is_empty() {
        out.segments
            .push(Segment::new(&deform, "变形代号", "", true));
        out.notes.push(format!(
            "「{deform}」按位置读作变形代号（A/B/C = 同孔数同规格的不同结构）—— 资料里没给这一位的图，拿一条实物核对一下"
        ));
    }
}

/// 插片宽度段。返回「这段有没有读到有效数值」（结论置信度要用）。
fn read_spec(out: &mut Parsed, spec: Option<&str>) -> bool {
    let Some(text) = spec.filter(|text| !text.is_empty()) else {
        out.notes.push(
            "没有插片宽度段：护套写成 `DJ7021-1.5-11`，第二段（1.5）就是插片宽度".to_string(),
        );
        return false;
    };
    match text.parse::<f64>() {
        Ok(mm) => {
            let series = tab_series(mm);
            out.segments.push(Segment::new(
                text,
                "规格",
                series
                    .map(|code| format!("{code} 系列"))
                    .unwrap_or_default()
                    .as_str(),
                true,
            ));
            true
        }
        Err(_) => {
            out.segments.push(Segment::new(text, "规格", "", false));
            out.notes.push(format!(
                "规格「{text}」不是数字：这一段是插片宽度（mm），例 6.3 / 1.5"
            ));
            false
        }
    }
}

/// 配用代号：1 位「插头/插座」+ 1 位「本体/附件」。返回「这段是否完整」。
fn read_alloc(out: &mut Parsed, alloc: Option<&str>) -> bool {
    let Some(text) = alloc else {
        out.notes.push(
            "没有配用代号段：`-11` 是插头护套、`-21` 是插座护套，缺了这段分不出公母".to_string(),
        );
        return false;
    };
    if !(text.len() >= 2 && text.chars().take(2).all(|c| c.is_ascii_digit())) {
        out.segments.push(Segment::new(text, "配用代号", "", false));
        out.notes
            .push("配用代号是两位数字，例 11（插头）/ 21（插座）".to_string());
        return false;
    }

    let first = &text[..1];
    let second = &text[1..2];
    let first_name = lookup(ALLOC1, first);
    out.segments.push(Segment::new(
        first,
        "配用代号①",
        first_name.unwrap_or(""),
        first_name.is_some(),
    ));
    if first_name.is_none() {
        out.notes.push(format!(
            "配用代号第一位「{first}」不在表里（1 插头 / 2 插座）"
        ));
    }

    let second_name = lookup(ALLOC2, second);
    out.segments.push(Segment::new(
        second,
        "配用代号②",
        second_name.unwrap_or(""),
        second_name.is_some(),
    ));
    if second_name.is_none() {
        out.notes.push(format!(
            "配用代号第二位「{second}」不在表里（0 组件 / 1 护套 / 2 端子锁 / 3 密封圈 / 4 密封塞 / 5 盖 / 6 受限件 / 7 侧板 / 8 支架）"
        ));
    } else if let Some(alt) = lookup(ALLOC2_ALT, second) {
        let name = second_name.unwrap_or("");
        out.notes.push(format!(
            "配用代号第二位 {second} 两份资料说法不同：这里按「{name}」，另一份写「{alt}」，用前核对"
        ));
    }
    if let Some(name) = second_name {
        if second != "1" {
            out.notes.push(format!(
                "配用第二位 {second} = {name}：这是护套的附件 / 组件，不是护套本体"
            ));
        }
    }
    if text.len() > 2 {
        out.notes.push(format!(
            "配用代号多出「{}」：正常只有两位（例 11 插头 / 21 插座）",
            &text[2..]
        ));
    }
    true
}

/// 一段里查「含义」与「原文」的小工具（结论与去重键都要用）。
fn meaning_of(parsed: &Parsed, field: &str) -> String {
    parsed
        .segments
        .iter()
        .find(|segment| segment.field == field)
        .map(|segment| segment.meaning.clone())
        .unwrap_or_default()
}

/// 护套结论：`扁平护套 · 1 孔 · 6.3 mm · 插座护套（母端）`。
fn title_of_housing(parsed: &Parsed) -> String {
    let mut parts: Vec<String> = Vec::new();
    let application = meaning_of(parsed, "用途");
    if !application.is_empty() {
        parts.push(format!("{application}用"));
    }
    let category = meaning_of(parsed, "分类号");
    if !category.is_empty() {
        parts.push(category);
    }
    let pins = text_of(parsed, "孔数");
    if !pins.is_empty() {
        let count: u32 = pins.parse().unwrap_or(0);
        parts.push(format!("{count} 孔"));
    }
    let spec = text_of(parsed, "规格");
    if !spec.is_empty() {
        parts.push(format!("{spec} mm"));
    }
    let alloc = format!(
        "{}{}",
        meaning_of(parsed, "配用代号①"),
        meaning_of(parsed, "配用代号②")
    );
    match alloc.as_str() {
        // 11 / 21 是最常用的两个组合，括号里给出公母，省得再查一遍表
        "插头护套" => parts.push("插头护套（公端）".to_string()),
        "插座护套" => parts.push("插座护套（母端）".to_string()),
        "" => {}
        _ => parts.push(alloc),
    }
    parts.join(" · ")
}

/// 护套去重键：分类 + 孔数 + 设计序号 + 插片宽 + 配用。
///
/// 用途代号**不进键**（`D` 只是说这批用在灯上，件还是同一个件）；
/// 缺孔数或插片宽时给空键，不许拿去合并。
fn housing_key(parsed: &Parsed) -> String {
    let pins = text_of(parsed, "孔数");
    let spec = text_of(parsed, "规格");
    if pins.is_empty() || spec.is_empty() {
        return String::new();
    }
    format!(
        "DJH-{}{}-{}-{}-{}{}",
        text_of(parsed, "分类号"),
        pins,
        text_of(parsed, "设计序号"),
        spec,
        text_of(parsed, "配用代号①"),
        text_of(parsed, "配用代号②"),
    )
}

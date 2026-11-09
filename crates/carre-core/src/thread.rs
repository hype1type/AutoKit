//! 公制普通螺纹的螺距表（粗牙 / 细牙），用来生成「螺母-M05*0.8」这样的名称。
//!
//! 数据来自 GB/T 193《普通螺纹 直径与螺距系列》的常用表：
//! - 粗牙一栏为空，表示这个公称直径不设粗牙（只有细牙系列里才有）；
//! - 细牙按「优选 → 次选」的先后排，带括号的 `(3)` 是非优选值 —— 照原表保留，
//!   挑的时候仍然能选到；原表里的上标脚注（1.25¹、1.5²）在录入时去掉了，
//!   那只是原书对某一档的说明，跟「这一档有哪些螺距」无关。
//!
//! 为什么内置一张表：车间报料写的是 `螺母-M05*0.8`，靠人记 M5 的粗牙是 0.8
//! 迟早记错（M5 是 0.8、M6 是 1.0、M8 是 1.25 —— 不是线性关系）。

/// 一档公称直径。
pub struct ThreadRow {
    /// `M5` / `M10` / `M1.5`……（带 M，原表写法）
    pub diameter: &'static str,
    /// 粗牙螺距；空串 = 这一档没有粗牙。
    pub coarse: &'static str,
    /// 细牙螺距，逗号分隔，按优选到次选；空串 = 没有细牙。
    pub fine: &'static str,
}

/// 全表（公称直径从小到大）。
pub const THREADS: &[ThreadRow] = &[
    ThreadRow {
        diameter: "M1",
        coarse: "0.25",
        fine: "0.2",
    },
    ThreadRow {
        diameter: "M1.1",
        coarse: "0.25",
        fine: "0.2",
    },
    ThreadRow {
        diameter: "M1.2",
        coarse: "0.25",
        fine: "0.2",
    },
    ThreadRow {
        diameter: "M1.4",
        coarse: "0.3",
        fine: "0.2",
    },
    ThreadRow {
        diameter: "M1.6",
        coarse: "0.35",
        fine: "0.2",
    },
    ThreadRow {
        diameter: "M1.8",
        coarse: "0.35",
        fine: "0.2",
    },
    ThreadRow {
        diameter: "M2",
        coarse: "0.4",
        fine: "0.25",
    },
    ThreadRow {
        diameter: "M2.2",
        coarse: "0.45",
        fine: "0.25",
    },
    ThreadRow {
        diameter: "M2.5",
        coarse: "0.45",
        fine: "0.35",
    },
    ThreadRow {
        diameter: "M3",
        coarse: "0.5",
        fine: "0.35",
    },
    ThreadRow {
        diameter: "M3.5",
        coarse: "0.6",
        fine: "0.35",
    },
    ThreadRow {
        diameter: "M4",
        coarse: "0.7",
        fine: "0.5",
    },
    ThreadRow {
        diameter: "M4.5",
        coarse: "0.75",
        fine: "0.5",
    },
    ThreadRow {
        diameter: "M5",
        coarse: "0.8",
        fine: "0.5",
    },
    ThreadRow {
        diameter: "M5.5",
        coarse: "",
        fine: "0.5",
    },
    ThreadRow {
        diameter: "M6",
        coarse: "1.0",
        fine: "0.75",
    },
    ThreadRow {
        diameter: "M7",
        coarse: "1.0",
        fine: "0.75",
    },
    ThreadRow {
        diameter: "M8",
        coarse: "1.25",
        fine: "1.0, 0.75",
    },
    ThreadRow {
        diameter: "M9",
        coarse: "1.25",
        fine: "1.0, 0.75",
    },
    ThreadRow {
        diameter: "M10",
        coarse: "1.5",
        fine: "1.25, 1.0, 0.75",
    },
    ThreadRow {
        diameter: "M11",
        coarse: "1.5",
        fine: "1.0, 0.75",
    },
    ThreadRow {
        diameter: "M12",
        coarse: "1.75",
        fine: "1.5, 1.25, 1.0",
    },
    ThreadRow {
        diameter: "M14",
        coarse: "2.0",
        fine: "1.5, 1.25, 1.0",
    },
    ThreadRow {
        diameter: "M15",
        coarse: "",
        fine: "1.5, 1.0",
    },
    ThreadRow {
        diameter: "M16",
        coarse: "2.0",
        fine: "1.5, 1.0",
    },
    ThreadRow {
        diameter: "M17",
        coarse: "",
        fine: "1.5, 1.0",
    },
    ThreadRow {
        diameter: "M18",
        coarse: "2.5",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M20",
        coarse: "2.5",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M22",
        coarse: "2.5",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M24",
        coarse: "3.0",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M25",
        coarse: "",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M26",
        coarse: "",
        fine: "1.5",
    },
    ThreadRow {
        diameter: "M27",
        coarse: "3.0",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M28",
        coarse: "",
        fine: "2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M30",
        coarse: "3.5",
        fine: "(3), 2.0, 1.5, 1.0",
    },
    ThreadRow {
        diameter: "M32",
        coarse: "3.5",
        fine: "2.0, 1.5",
    },
    ThreadRow {
        diameter: "M33",
        coarse: "",
        fine: "(3), 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M35",
        coarse: "",
        fine: "1.5",
    },
    ThreadRow {
        diameter: "M36",
        coarse: "4.0",
        fine: "3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M38",
        coarse: "",
        fine: "1.5",
    },
    ThreadRow {
        diameter: "M39",
        coarse: "4.0",
        fine: "3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M40",
        coarse: "",
        fine: "3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M42",
        coarse: "4.5",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M45",
        coarse: "4.5",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M48",
        coarse: "5.0",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M50",
        coarse: "",
        fine: "3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M52",
        coarse: "5.0",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M55",
        coarse: "",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M56",
        coarse: "5.5",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M58",
        coarse: "",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M60",
        coarse: "5.5",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M62",
        coarse: "",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M64",
        coarse: "6.0",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M65",
        coarse: "",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M68",
        coarse: "6.0",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M70",
        coarse: "6.0",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M72",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M75",
        coarse: "",
        fine: "4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M76",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M78",
        coarse: "",
        fine: "2.0",
    },
    ThreadRow {
        diameter: "M80",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0, 1.5",
    },
    ThreadRow {
        diameter: "M82",
        coarse: "",
        fine: "2.0",
    },
    ThreadRow {
        diameter: "M85",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M90",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M95",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M100",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M105",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M110",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M115",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M120",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M125",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M130",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M135",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M140",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M145",
        coarse: "",
        fine: "6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M150",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0, 2.0",
    },
    ThreadRow {
        diameter: "M155",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M160",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M165",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M170",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M175",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M180",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M185",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M190",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M195",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M200",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M205",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M210",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M215",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M220",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M225",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M230",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M235",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M240",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M245",
        coarse: "",
        fine: "6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M250",
        coarse: "",
        fine: "8.0, 6.0, 4.0, 3.0",
    },
    ThreadRow {
        diameter: "M255",
        coarse: "",
        fine: "6.0, 4.0",
    },
    ThreadRow {
        diameter: "M260",
        coarse: "",
        fine: "8.0, 6.0, 4.0",
    },
    ThreadRow {
        diameter: "M265",
        coarse: "",
        fine: "6.0, 4.0",
    },
    ThreadRow {
        diameter: "M270",
        coarse: "",
        fine: "8.0, 6.0, 4.0",
    },
    ThreadRow {
        diameter: "M275",
        coarse: "",
        fine: "6.0, 4.0",
    },
    ThreadRow {
        diameter: "M280",
        coarse: "",
        fine: "8.0, 6.0, 4.0",
    },
    ThreadRow {
        diameter: "M285",
        coarse: "",
        fine: "6.0, 4.0",
    },
    ThreadRow {
        diameter: "M290",
        coarse: "",
        fine: "8.0, 6.0, 4.0",
    },
    ThreadRow {
        diameter: "M295",
        coarse: "",
        fine: "6.0, 4.0",
    },
    ThreadRow {
        diameter: "M300",
        coarse: "",
        fine: "8.0, 6.0, 4.0",
    },
];

/// 按公称直径找一行。认 `M5` / `m5` / `5` / `M05` / `M5.0` 几种写法。
pub fn find(diameter: &str) -> Option<&'static ThreadRow> {
    let want = normalize_diameter(diameter)?;
    THREADS
        .iter()
        .find(|row| normalize_diameter(row.diameter).as_deref() == Some(want.as_str()))
}

/// 表里最接近的一档直径（`M6.3` → `M6`、`M3.5` → `M3.5`）。
///
/// 用途：自攻螺钉的规格是 `ST3.5` / `ST6.3`，而螺纹名生成器只认螺纹表里的
/// 公称直径 —— 直接拿 `6.3` 去查是查不到的，得先落到最近的一档。
/// 等距时取小的（`6.5` → `6`），和人对「就近选小一档更安全」的直觉一致。
pub fn nearest(diameter: &str) -> Option<String> {
    let text = diameter.trim().trim_start_matches(['M', 'm']).trim();
    let want: f64 = text.parse().ok()?;
    // (差多少, 那一档的数值, 原始写法)
    let mut best: Option<(f64, f64, String)> = None;
    for row in THREADS {
        let Some(value) = normalize_diameter(row.diameter).and_then(|t| t.parse::<f64>().ok())
        else {
            continue;
        };
        let gap = (value - want).abs();
        let take = match &best {
            None => true,
            Some((best_gap, best_value, _)) => {
                // 等距时取小的（`6.5` → `6`）
                gap < *best_gap - 1e-9 || ((gap - *best_gap).abs() < 1e-9 && value < *best_value)
            }
        };
        if take {
            best = Some((gap, value, row.diameter.to_string()));
        }
    }
    best.map(|(_, _, text)| text)
}

/// 公称直径的规范写法：去掉 M、按数值比较（`M05` = `5` = `m5`）。
fn normalize_diameter(text: &str) -> Option<String> {
    let text = text.trim().trim_start_matches(['M', 'm']).trim();
    if text.is_empty() {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    Some(format_number(value))
}

/// 数字的最短写法：`5.0` → `5`，`1.50` → `1.5`。
fn format_number(value: f64) -> String {
    let mut text = format!("{value}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}

/// 一档直径的全部螺距（粗牙在前，细牙按优先级在后）：`(螺距, 是否粗牙)`。
pub fn pitches(diameter: &str) -> Vec<(String, bool)> {
    let Some(row) = find(diameter) else {
        return Vec::new();
    };
    let mut out: Vec<(String, bool)> = Vec::new();
    if !row.coarse.is_empty() {
        out.push((row.coarse.to_string(), true));
    }
    for pitch in fine_pitches(row) {
        out.push((pitch, false));
    }
    out
}

/// 细牙螺距（去掉括号标记，按优先级排）。
pub fn fine_pitches(row: &ThreadRow) -> Vec<String> {
    row.fine
        .split(',')
        .map(|item| item.trim().replace(['(', ')'], ""))
        .filter(|item| !item.is_empty())
        .collect()
}

/// 这个直径有没有粗牙。
pub fn has_coarse(diameter: &str) -> bool {
    find(diameter)
        .map(|row| !row.coarse.is_empty())
        .unwrap_or(false)
}

/// 「M05」这种写法：整数部分不足 2 位补 0（车间报料的口径），带小数的原样。
///
/// 表里查不到的直径也照样拼出来 —— 手册外的规格是存在的，不能因为查不到就
/// 把用户输的东西丢掉。
pub fn diameter_label(diameter: &str) -> String {
    let Some(row) = find(diameter) else {
        let text = diameter.trim().to_uppercase();
        return if text.starts_with('M') {
            text
        } else {
            format!("M{text}")
        };
    };
    let raw = row.diameter.trim_start_matches(['M', 'm']);
    if raw.contains('.') {
        format!("M{raw}")
    } else {
        format!("M{:0>2}", raw)
    }
}

/// 螺纹标记：`M05*0.8`（公称直径 + 螺距）。
pub fn designation(diameter: &str, pitch: &str) -> String {
    let pitch = pitch.trim();
    if pitch.is_empty() {
        diameter_label(diameter)
    } else {
        format!("{}*{}", diameter_label(diameter), pitch)
    }
}

/// 完整名称：`螺母-M05*0.8`。件名留空就只给螺纹标记。
pub fn part_name(noun: &str, diameter: &str, pitch: &str) -> String {
    let noun = noun.trim().trim_end_matches(['-', '—', '·']);
    let mark = designation(diameter, pitch);
    if noun.is_empty() {
        mark
    } else {
        format!("{noun}-{mark}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 表本身要能查：M5 粗牙 0.8、M8 粗牙 1.25（这两个记错最常见）。
    #[test]
    fn common_coarse_pitches_are_right() {
        assert!(has_coarse("M5"));
        assert_eq!(pitches("M5")[0].0, "0.8");
        assert_eq!(pitches("M8")[0].0, "1.25");
        assert_eq!(pitches("M10")[0].0, "1.5");
        // M5.5 / M15 这些只有细牙
        assert!(!has_coarse("M5.5"));
        assert!(!pitches("M5.5").is_empty());
        assert!(!has_coarse("M15"));
    }

    /// 认几种写法：带不带 M、大小写、M05 补零写法。
    #[test]
    fn diameter_forms_are_accepted() {
        assert!(find("M5").is_some());
        assert!(find("m5").is_some());
        assert!(find("5").is_some());
        assert!(find("M05").is_some());
        assert!(find("M5.0").is_some());
        assert!(find("M4.9").is_none());
    }

    /// 细牙里的括号与脚注不能漏进名称里。
    #[test]
    fn fine_pitches_are_clean() {
        let fine = fine_pitches(find("M30").unwrap());
        assert_eq!(fine, vec!["3", "2.0", "1.5", "1.0"], "{fine:?}");
        assert_eq!(fine_pitches(find("M35").unwrap()), vec!["1.5"]);
    }

    /// 名称：`螺母-M05*0.8`；不填件名只给标记；M10 不补成 M010。
    #[test]
    fn names_read_like_the_shop_floor() {
        assert_eq!(part_name("螺母", "M5", "0.8"), "螺母-M05*0.8");
        assert_eq!(part_name("螺母", "M10", "1.5"), "螺母-M10*1.5");
        assert_eq!(part_name("", "M5", "0.8"), "M05*0.8");
        assert_eq!(part_name("螺栓-", "M6", "1.0"), "螺栓-M06*1.0");
        assert_eq!(designation("M5", ""), "M05");
        // 表里没有的直径也照样能写出来
        assert_eq!(part_name("垫圈", "M7.5", "0.5"), "垫圈-M7.5*0.5");
    }
}

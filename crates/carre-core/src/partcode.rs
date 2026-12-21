//! 标准件编号 / 选型文本的解析（不含界面）。
//!
//! 这些规则原本写在 `carre-app` 的「标准件」块里 —— 挑零件时要靠它们把
//! `Q3241016TF61` 这种完整型号落到目录编号 `Q324` 上、再从型号尾巴认出
//! 公称直径 `M10`。放在 UI 层时只能靠点界面验证，现在搬到这里，规则有单测
//! 钉着，导入导出之类的地方也能直接复用。
//!
//! 依赖方向：只用到 `catalog` / `parser` / `specs`，不碰界面。

use crate::catalog::Catalog;

/// 一行拆成（型号, 名称）。只有型号时名称是空串。
///
/// 分隔符用 Tab：型号里不会出现 Tab，而空格在「型号 名称」这种粘贴文本里
/// **是**分隔符 —— 存的时候必须换成不会有歧义的那个。
pub fn split_part_line(line: &str) -> (String, String) {
    let line = line.trim();
    match line.split_once('\t') {
        Some((model, name)) => (model.trim().to_string(), name.trim().to_string()),
        None => (line.to_string(), String::new()),
    }
}

/// 一行拼回存储形式。
pub fn join_part_line(model: &str, name: &str) -> String {
    let model = model.trim();
    let name = name.trim();
    if name.is_empty() {
        model.to_string()
    } else {
        format!("{model}\t{name}")
    }
}

/// 「这一行的型号」对应的目录编号。
///
/// 型号可能带规格、机械性能、表面处理（`Q3241016TF61`），也可能是企业代号写法
/// （`YQ3241016TF61`）。取**能在目录里查到的最长前缀** —— `Q324` 命中就停，
/// 再长一位（`Q3241`）目录里没有。
///
/// 企业代号那一种是「Q 前面还多一个字母」，所以去不掉前缀时再从第一个 `Q`
/// 起头找一遍：`YQ3241016TF61` → `Q324`。不然点「查看」只会得到一句
/// 「对照表里没有 YQ3241016TF61 这一条」。
pub fn catalog_code_of(catalog: &Catalog, model: &str) -> String {
    let upper = model.trim().to_uppercase();
    if upper.is_empty() {
        return String::new();
    }
    if let Some(hit) = longest_prefix(catalog, &upper) {
        return hit;
    }
    // 企业代号：Q 出现在第 2、3 个字母上就从那里重新找
    let chars: Vec<char> = upper.chars().collect();
    for start in 1..chars.len().min(3) {
        if chars[start] != 'Q' {
            continue;
        }
        let tail: String = chars[start..].iter().collect();
        if let Some(hit) = longest_prefix(catalog, &tail) {
            return hit;
        }
    }
    upper
}

/// 在目录里查得到的最长前缀（含整串），找不到返回 `None`。
fn longest_prefix(catalog: &Catalog, text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for len in (4..=chars.len()).rev() {
        let prefix: String = chars[..len].iter().collect();
        if catalog.get(&prefix).is_some() {
            return Some(prefix);
        }
    }
    None
}

/// 从标准件型号里解析**公称直径**：`Q3240510T13F61` → `M5`。
///
/// 两条路，先准后糙：
/// 1. 规格数据里有「尺寸」表时，按尺寸规格代号找到那一行，读「螺纹规格」列
///    （`M5` / `(M14)` 这种本来就是直径写法，最靠得住）；
/// 2. 没有表（螺栓类大多没有）就退回编号本身的规则：尺寸规格代号 = 直径两位
///    ＋ 长度两位（不带宽度的件只有直径两位），`1016` → M10、`0510` → M5。
///
/// 认不出来（代号不是 2 位 / 4 位数字、或者目录里根本没这个编号）就返回
/// `None` —— 宁可留空让人自己填，也不猜一个错直径。
pub fn auto_diameter(catalog: &Catalog, model: &str) -> Option<String> {
    let model = model.trim();
    if model.is_empty() {
        return None;
    }
    let code = catalog_code_of(catalog, model);
    // 名称用来判断「是不是螺钉」：自攻螺钉的规格代号少了小数点（`35` = `3.5`）
    let mut noun = catalog
        .get(&code)
        .map(|e| e.name.clone())
        .unwrap_or_default();
    let parsed = crate::parser::parse_code(model, Some(catalog));
    let mut size = parsed.get("尺寸规格代号").trim().to_string();
    if size.is_empty() {
        // 目录里查不到时 `parse_code` 会判错，这里自己从型号尾巴上取数字段
        size = size_code_after(model, &code);
    }
    if size.is_empty() {
        // 目录里没有的写法：型号本身就是规格（`ST35` = 自攻螺钉 ST3.5）
        let upper = model.to_uppercase();
        if let Some(rest) = upper.strip_prefix("ST") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 2 {
                size = digits;
                if noun.is_empty() {
                    noun = "自攻螺钉".to_string();
                }
            }
        }
    }
    if size.is_empty() {
        return None;
    }

    if let Some(part) = crate::specs::get_specs().get(&code) {
        if let Some(table) = crate::specs::part_size_table(part) {
            if let Some(row) = crate::specs::match_row(table, &size) {
                for (key, header) in crate::specs::columns(table) {
                    let is_thread = key.eq_ignore_ascii_case("D")
                        || key.eq_ignore_ascii_case("d")
                        || header.contains("螺纹规格")
                        || header.contains("公称直径");
                    if !is_thread {
                        continue;
                    }
                    let value = row.get(&key).and_then(|v| v.as_str()).unwrap_or_default();
                    if let Some(dia) = normalize_diameter(value) {
                        return Some(screw_diameter(&noun, &dia));
                    }
                }
            }
        }
    }

    // 自攻螺钉：规格代号 `35` / `3513` 里的直径是 `3.5`，不是 `M35`
    diameter_from_size_code(&size).map(|dia| screw_diameter(&noun, &dia))
}

/// 型号去掉目录编号后，尾部第一段连续数字（跳过 `B` 这种变更代号）。
fn size_code_after(model: &str, code: &str) -> String {
    let upper = model.trim().to_uppercase();
    let code = code.trim().to_uppercase();
    let rest = upper.strip_prefix(&code).unwrap_or("");
    rest.trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect()
}

/// `M5` / `m5` / `(M14)` / `M5×1.5` / `5` → `M5` `M5` `M14` `M5` `M5`。
fn normalize_diameter(text: &str) -> Option<String> {
    let text = text.trim().trim_matches(['(', ')', '（', '）', ' ']);
    if text.is_empty() {
        return None;
    }
    let body = text.trim_start_matches(['M', 'm']);
    let digits: String = body
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if digits.is_empty() {
        return None;
    }
    Some(format!("M{digits}"))
}

/// 自攻螺钉的直径写法纠正：`35` 其实是 `3.5`，公称直径只留整数位 `3`。
///
/// 为什么**只认自攻螺钉**：把小数点省掉是自攻螺钉的编号习惯（`ST3.5` 写成 `ST35`）；
/// 机螺钉 / 紧定螺钉写 `35` 就是 `35`，螺栓、螺母的两位代号本来就是直径（`10` = M10），
/// 都不该被除以 10。判据是名称里带「自攻」—— 目录里的写法有 `六角法兰面自钻自攻螺钉`、
/// `六角头自攻锁紧螺钉`、`十字槽盘头自攻螺钉和平垫圈组合件` 三种，都算；唯一要排除的是
/// `平垫圈 用于自攻螺钉和垫圈组合件` 这种**垫圈自己**（名字里带「自攻螺钉」但它是垫圈）。
/// 阈值再取 20 —— 自攻螺钉的真实公称直径都在 10 以下，出现 20 以上肯定是丢了小数点，
/// 这样 `M8` / `M10` 不会被误伤成 `M0.8` / `M1.0`。带前缀的写法（`M35` / `ST35`）也认。
///
/// 小数位按车间报料的口径**截掉**（不是四舍五入）：`ST35` → `3`、不会变成 `4`；
/// 本来就是小数的写法（`M3.5`、`4.8`）不走这一步，原样留着。
pub fn screw_diameter(noun: &str, diameter: &str) -> String {
    let noun = noun.trim();
    let is_washer = noun.starts_with("平垫圈") || noun.starts_with("弹簧垫圈");
    if is_washer || !noun.contains("自攻") {
        return diameter.to_string();
    }
    let raw = diameter.trim();
    // 前缀可能是 M / ST / S…：一律剥掉再解析，输出按**输入的写法**还原
    let body = raw.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let had_prefix = body.len() != raw.len();
    let Ok(value) = body.trim().parse::<f64>() else {
        return diameter.to_string();
    };
    if value < 20.0 {
        return diameter.to_string();
    }
    let text = format!("{:.0}", (value / 10.0).trunc());
    if had_prefix {
        format!("M{text}")
    } else {
        text
    }
}

/// 尺寸规格代号 → 直径：`1016` → M10、`0510` → M5、`10` → M10。
fn diameter_from_size_code(size: &str) -> Option<String> {
    let digits: String = size.chars().filter(|c| c.is_ascii_digit()).collect();
    let dia = match digits.len() {
        // 不带宽度的件（螺母、垫圈）：两位就是直径
        2 => digits.as_str(),
        // 带宽度：直径两位 ＋ 长度两位
        4 => &digits[..2],
        _ => return None,
    };
    let value: u32 = dia.parse().ok()?;
    if value == 0 {
        return None;
    }
    Some(format!("M{value}"))
}

/// 把一段「选型文本」拆成若干（型号, 名称）。
///
/// 认这几种写法（都是从「选型夹 / 复制清单」粘过来的常见样子）：
///
/// ```text
/// Q3241016TF61 六角法兰面螺栓
/// YQ3241016TF61    六角法兰面螺栓      ← Tab 分隔（Excel 两列）
/// Q3241016TF61
/// ```
///
/// 空行、纯数字（数量/序号）、太短的（`Q`、`M5`）一律跳过，不往块里塞垃圾。
pub fn parse_parts_text(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim().trim_matches(['"', '\'', ',', ';', '，', '；']);
        if line.is_empty() {
            continue;
        }
        let (model, name) = match line.split_once('\t') {
            Some((model, name)) => (model.trim().to_string(), name.trim().to_string()),
            None => match line.split_once(char::is_whitespace) {
                Some((model, name)) => (model.trim().to_string(), name.trim().to_string()),
                None => (line.to_string(), String::new()),
            },
        };
        let model = crate::parser::normalize_code(&model);
        // 型号一定以字母打头（特征代号），纯数字是数量
        if model.is_empty() || !model.chars().any(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        if model.chars().count() < 4 {
            continue;
        }
        if out.iter().any(|(seen, _)| seen == &model) {
            continue;
        }
        out.push((model, name));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 自攻螺钉：`ST35` 的直径是 `3.5` → 公称直径只留整数位 `3`，不是 `M35`。
    /// （目录里查不到 ST 系列也要认。）
    #[test]
    fn tapping_screw_models_take_integer_diameter() {
        let catalog = Catalog::default();
        assert_eq!(auto_diameter(&catalog, "ST35").as_deref(), Some("M3"));
        assert_eq!(auto_diameter(&catalog, "ST63").as_deref(), Some("M6"));
        // 不是 ST 打头的照旧（型号里没有尺寸代号就还是 None）
        assert_eq!(auto_diameter(&catalog, "ABC"), None);
    }

    /// 只有自攻螺钉走 ÷10：机螺钉 / 紧定螺钉 / 螺母的两位代号就是它自己。
    #[test]
    fn only_tapping_screws_divide_by_ten() {
        assert_eq!(screw_diameter("十字槽盘头自攻螺钉", "35"), "3");
        assert_eq!(screw_diameter("自攻锁紧螺钉", "ST35"), "M3");
        // 目录里那三种自攻写法：自钻自攻、自攻锁紧、自攻螺钉组合件
        assert_eq!(screw_diameter("六角法兰面自钻自攻螺钉", "35"), "3");
        assert_eq!(screw_diameter("六角头自攻锁紧螺钉", "35"), "3");
        assert_eq!(
            screw_diameter("十字槽盘头自攻螺钉和平垫圈组合件", "35"),
            "3"
        );
        // 垫圈自己（名字里带「自攻螺钉」）不是螺钉
        assert_eq!(
            screw_diameter("平垫圈 用于自攻螺钉和垫圈组合件", "35"),
            "35"
        );
        // 机螺钉 / 紧定螺钉 / 螺母写 35 就是 35
        assert_eq!(screw_diameter("十字槽盘头螺钉", "35"), "35");
        assert_eq!(screw_diameter("内六角紧定螺钉", "63"), "63");
        assert_eq!(screw_diameter("六角螺母", "63"), "63");
        // 已经是小数的写法不截：3.5 在 20 以下
        assert_eq!(screw_diameter("十字槽盘头自攻螺钉", "M3.5"), "M3.5");
    }

    /// 存储形式：只有型号时不带 Tab；带名字时用 Tab 分开（空格留给粘贴文本）。
    #[test]
    fn line_roundtrip() {
        assert_eq!(join_part_line("Q324", ""), "Q324");
        assert_eq!(join_part_line("Q324", " 六角螺母 "), "Q324\t六角螺母");
        assert_eq!(
            split_part_line("Q324\t六角螺母"),
            ("Q324".to_string(), "六角螺母".to_string())
        );
        // 老数据（纯编号）也要拆得开
        assert_eq!(
            split_part_line("  Q320 "),
            ("Q320".to_string(), String::new())
        );
    }

    /// 选型文本解析：Tab 两列、空格分隔、只有型号；垃圾行要丢掉。
    #[test]
    fn parses_selection_text() {
        let text =
            "Q3241016TF61\t六角法兰面螺栓\nYQ3241016T13F61 六角法兰面螺栓\n\nQ320\n2\nM5\n数量 3\n";
        let rows = parse_parts_text(text);
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(rows[0].0, "Q3241016TF61");
        assert_eq!(rows[0].1, "六角法兰面螺栓");
        assert_eq!(rows[1].0, "YQ3241016T13F61");
        assert_eq!(rows[1].1, "六角法兰面螺栓");
        // 只有型号：名称留空，显示时现查目录
        assert_eq!(rows[2], ("Q320".to_string(), String::new()));
    }

    /// 完整型号 / 企业代号写法都要能落到目录里那条编号上。
    ///
    /// 之前只按「这一整串在不在目录里」查：`Q3241016TF61` 查不到，
    /// 点「查看」就是一句「对照表里没有」。
    #[test]
    fn resolves_full_model_to_catalog_code() {
        let dir = std::env::temp_dir().join(format!("carre-code-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("standard_parts.json");
        std::fs::write(
            &path,
            r#"{"条目":[{"代号":"Q324","产品名称":"六角法兰面承面带齿螺母","采用标准":"QC/T 864","备注":"","页次":250}]}"#,
        )
        .unwrap();
        let catalog = Catalog::load(&path);
        assert_eq!(catalog_code_of(&catalog, "Q324"), "Q324");
        assert_eq!(catalog_code_of(&catalog, "Q3241016TF61"), "Q324");
        // 企业代号：Q 前面多一个字母
        assert_eq!(catalog_code_of(&catalog, "YQ3241016TF61"), "Q324");
        // 小写、带空格也认
        assert_eq!(catalog_code_of(&catalog, " q3241016t13f61 "), "Q324");
        // 认不出来就原样回去，交给调用方报错
        assert_eq!(catalog_code_of(&catalog, "Q999"), "Q999");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 同一个型号粘两遍只留一条；模型统一大写、去空格。
    #[test]
    fn paste_dedupes_and_normalizes() {
        let rows = parse_parts_text("q3241016 螺母\nQ3241016 螺母\nQ3241016\n");
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].0, "Q3241016");
        // 第一行带了名字就留着（后两行同一个型号被去重掉）
        assert_eq!(rows[0].1, "螺母");
    }

    /// 尺寸规格代号 → 公称直径：两位是直径（螺母类），四位是直径两位＋长度两位。
    #[test]
    fn diameter_from_size_code_rules() {
        assert_eq!(diameter_from_size_code("1016").as_deref(), Some("M10"));
        assert_eq!(diameter_from_size_code("0510").as_deref(), Some("M5"));
        assert_eq!(diameter_from_size_code("10").as_deref(), Some("M10"));
        assert_eq!(diameter_from_size_code("05").as_deref(), Some("M5"));
        // 认不出来就别猜：三位 / 六位、或者 0
        assert_eq!(diameter_from_size_code("100"), None);
        assert_eq!(diameter_from_size_code("000000"), None);
        assert_eq!(diameter_from_size_code("00"), None);
    }

    /// 规格表里的直径写法都归一成 `M数字`。
    #[test]
    fn normalizes_diameter_text() {
        assert_eq!(normalize_diameter("M5").as_deref(), Some("M5"));
        assert_eq!(normalize_diameter("m6").as_deref(), Some("M6"));
        assert_eq!(normalize_diameter("(M14)").as_deref(), Some("M14"));
        assert_eq!(normalize_diameter("M5×1.5").as_deref(), Some("M5"));
        assert_eq!(normalize_diameter("5").as_deref(), Some("M5"));
        assert_eq!(normalize_diameter("—"), None);
    }

    /// 型号 → 公称直径：`Q3240510T13F61`（M5×10）要解析出 M5，
    /// 没带宽度的 `Q324` 返回 None（留空让人自己填）。
    #[test]
    fn auto_diameter_from_model() {
        let dir = std::env::temp_dir().join(format!("carre-dia-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("standard_parts.json");
        std::fs::write(
            &path,
            r#"{"条目":[{"代号":"Q324","产品名称":"六角法兰面承面带齿螺母","采用标准":"QC/T 864","备注":"","页次":250}]}"#,
        )
        .unwrap();
        let catalog = Catalog::load(&path);
        assert_eq!(
            auto_diameter(&catalog, "Q3240510T13F61").as_deref(),
            Some("M5")
        );
        assert_eq!(
            auto_diameter(&catalog, "Q3241016T13F61").as_deref(),
            Some("M10")
        );
        assert_eq!(auto_diameter(&catalog, "Q324"), None);
        assert_eq!(auto_diameter(&catalog, ""), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! BOM 清单：把 CATIA 产品**顶层一层**的实例，按零件号合并成一张数量表。
//!
//! 规则只有一条值得记住：**按零件号合并，数量 = 该零件号出现的实例数**。
//! 产品结构里没有「数量」字段（重复件就是多个实例 `Q32005.1` / `Q32005.2`），
//! 所以数量不能从别处读，只能数。
//!
//! 三条兜底，都是为了让「对不上」看得见而不是被悄悄吞掉：
//!   * 零件号为空 → 退回实例名（去掉末尾的 `.2`）。空零件号如果也参与合并，
//!     十个没填编号的件会被合成一行，数量看着还「合理」，没人能发现。
//!   * 同零件号出现两种名称 → 保留第一次那个，另记一条警告。同名不同件比缺名字危险。
//!   * 名称是编号 / 实例名 / 文件名 / `Part1` 这种回填值 → 当成**没有名称**，
//!     交给界面去标准件目录里找（见 `usable_name`）。

/// 产品树里的一个实例（一条 = 装配里出现一次）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// 实例名：CATIA 树里那一行，如 `Q32005.1`。
    pub instance: String,
    /// 零件号（`Product.PartNumber`）。
    pub part_number: String,
    /// 名称（`Product.Nomenclature`，可能为空）。
    pub name: String,
}

/// 合并后的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub part_number: String,
    pub name: String,
    pub quantity: usize,
    /// 这一行由哪些实例合来的（界面悬停显示，不单独占一列）。
    pub instances: Vec<String>,
}

/// 按零件号合并。返回（行，警告）。
///
/// 行序 = **首次出现的顺序**，不重新排序：图纸上的 BOM 就是按装配顺序编的，
/// 按字母序重排反而要重新对号。
pub fn merge(instances: &[Instance]) -> (Vec<Row>, Vec<String>) {
    let mut rows: Vec<Row> = Vec::new();
    // 零件号（小写）→ rows 下标；只在「真零件号」上建索引，无名件各占一行
    let mut index: Vec<(String, usize)> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut unnamed = 0usize;

    for item in instances {
        let instance = item.instance.trim();
        let raw_number = item.part_number.trim();
        let key = if raw_number.is_empty() {
            let fallback = instance_no_suffix(instance);
            if fallback.is_empty() {
                unnamed += 1;
                // 空键不合并：每个无名件单独一行，宁可重复也不要把它们攒成一行
                String::new()
            } else {
                fallback
            }
        } else {
            raw_number.to_string()
        };
        let name = name_of(item, instance, raw_number);

        let found = if key.is_empty() {
            None
        } else {
            let lower = key.to_lowercase();
            index
                .iter()
                .find(|(seen, _)| *seen == lower)
                .map(|(_, at)| *at)
        };

        if let Some(at) = found {
            let row = &mut rows[at];
            row.quantity += 1;
            if !instance.is_empty() {
                row.instances.push(instance.to_string());
            }
            if row.name.is_empty() && !name.is_empty() {
                row.name = name.to_string();
            } else if !row.name.is_empty() && !name.is_empty() && row.name != name {
                let note = format!(
                    "零件号 {} 出现了两种名称：「{}」/「{}」（按前者显示）",
                    row.part_number, row.name, name
                );
                if !warnings.contains(&note) {
                    warnings.push(note);
                }
            }
        } else {
            if !key.is_empty() {
                index.push((key.to_lowercase(), rows.len()));
            }
            rows.push(Row {
                part_number: key,
                name: name.to_string(),
                quantity: 1,
                instances: if instance.is_empty() {
                    Vec::new()
                } else {
                    vec![instance.to_string()]
                },
            });
        }
    }

    if unnamed > 0 {
        warnings.push(format!(
            "有 {unnamed} 个实例既没有零件号、实例名也取不到，已各占一行，没有合并"
        ));
    }
    (rows, warnings)
}

/// 这一行的名称：**CATIA 树里的实例名优先**。
///
/// 用户实测要的是「树里那一行写着什么」：给零件起名 `支架`、实例就叫 `支架.1`，
/// 去掉末尾 `.N` 正是他要的名字。`Nomenclature` / `描述` 是第二、三顺位 ——
/// 标准件的实例名就是编号（`Q32005.1`），会被过滤掉，于是落到后面，
/// 最后交给界面去标准件目录里补。
fn name_of(item: &Instance, instance: &str, part_number: &str) -> String {
    [instance_no_suffix(instance), item.name.trim().to_string()]
        .iter()
        .map(|candidate| usable_name(candidate, part_number, instance))
        .find(|candidate| !candidate.is_empty())
        .unwrap_or_default()
}

/// 这个「名称」能不能当名称显示。
///
/// CATIA 的 `Nomenclature` 平时是空的，但也常被回填成**编号**、**实例名原文**或
/// **文件名**（`Q32005` / `Q32005.1` / `Q32005.CATPart`），装配里没改过名的件
/// 还会叫 `Part1`、`Product12`。这些拿去当名称只会误导人 —— 一律当成
/// 「没有名称」（返回空串），让界面去标准件目录里找真名。
///
/// 注意 `支架.1` 去掉序号后的 `支架` **是**合法名称（那是人在 CATIA 里起的名字），
/// 所以只挡「与实例名原文完全相同」的那种。
///
/// 读 CATIA 和合并时都过这一道：读的时候用来在几个候选字段里挑，
/// 合并时兜住手工改过的旧数据（重复应用结果不变，幂等）。
pub fn usable_name(name: &str, part_number: &str, instance: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return String::new();
    }
    let lower = name.to_lowercase();
    let number = part_number.trim().to_lowercase();
    let instance = instance.trim().to_lowercase();

    // 名称就是编号本身（或编号 + 扩展名）：是回填值，不是名称
    if !number.is_empty()
        && (lower == number
            || lower == format!("{number}.catpart")
            || lower == format!("{number}.catproduct"))
    {
        return String::new();
    }
    // 名称就是实例名原文（`Q32005.1`）：回填值。
    // **去掉 `.N` 之后的不算** —— `支架.1` → `支架` 正是要显示的名称。
    if !instance.is_empty() && lower == instance {
        return String::new();
    }
    // 文件名当名称（`支架.CATPart`）
    if lower.ends_with(".catpart") || lower.ends_with(".catproduct") {
        return String::new();
    }
    if is_default_name(&lower) {
        return String::new();
    }
    name.to_string()
}

/// `Part1` / `Product12` / `Body3`：CATIA 新建时给的默认名，没改过就长这样。
fn is_default_name(lower: &str) -> bool {
    ["part", "product", "body"].iter().any(|stem| {
        lower
            .strip_prefix(stem)
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
    })
}

/// `Q32005.2` → `Q32005`。只吃末尾的「点 + 数字」，别把编号里的点当分隔。
fn instance_no_suffix(instance: &str) -> String {
    let trimmed = instance.trim();
    match trimmed.rsplit_once('.') {
        Some((head, tail)) if !head.is_empty() && !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) => {
            head.to_string()
        }
        _ => trimmed.to_string(),
    }
}

#[cfg(test)]
#[path = "bom_tests.rs"]
mod tests;

//! BOM 清单：把 CATIA 产品**顶层一层**的实例，按零件号合并成一张数量表。
//!
//! 规则只有一条值得记住：**按零件号合并，数量 = 该零件号出现的实例数**。
//! 产品结构里没有「数量」字段（重复件就是多个实例 `Q32005.1` / `Q32005.2`），
//! 所以数量不能从别处读，只能数。
//!
//! 两条兜底，都是为了让「对不上」看得见而不是被悄悄吞掉：
//!   * 零件号为空 → 退回实例名（去掉末尾的 `.2`）。空零件号如果也参与合并，
//!     十个没填编号的件会被合成一行，数量看着还「合理」，没人能发现。
//!   * 同零件号出现两种名称 → 保留第一次那个，另记一条警告。同名不同件比缺名字危险。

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
        let name = item.name.trim();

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

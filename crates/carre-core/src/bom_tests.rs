use super::*;

fn inst(instance: &str, part_number: &str, name: &str) -> Instance {
    Instance {
        instance: instance.to_string(),
        part_number: part_number.to_string(),
        name: name.to_string(),
    }
}

/// 同一个零件号出现两次 → 一行、数量 2、实例名都留着。
#[test]
fn merges_by_part_number_and_counts() {
    let list = vec![
        inst("Q32005.1", "Q32005", "六角螺栓"),
        inst("Q32010.1", "Q32010", "垫圈"),
        inst("Q32005.2", "Q32005", "六角螺栓"),
    ];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].part_number, "Q32005");
    assert_eq!(rows[0].quantity, 2);
    assert_eq!(rows[0].instances, vec!["Q32005.1", "Q32005.2"]);
    assert_eq!(rows[1].quantity, 1);
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 行序按首次出现，不按零件号重排（图纸 BOM 就是装配顺序）。
#[test]
fn keeps_first_seen_order() {
    let list = vec![
        inst("b.1", "Q9", ""),
        inst("a.1", "Q1", ""),
        inst("b.2", "Q9", ""),
    ];
    let (rows, _) = merge(&list);
    assert_eq!(
        rows.iter().map(|row| row.part_number.as_str()).collect::<Vec<_>>(),
        vec!["Q9", "Q1"]
    );
}

/// 零件号为空：退回实例名去掉 `.N`，不能把一堆无名件并成一行。
#[test]
fn empty_part_number_falls_back_to_instance_name() {
    let list = vec![
        inst("支架.1", "", ""),
        inst("支架.2", "", ""),
        inst("垫片.1", "", ""),
    ];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].part_number, "支架");
    assert_eq!(rows[0].quantity, 2);
    assert_eq!(rows[1].part_number, "垫片");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 连实例名都没有：各占一行，并记一条警告（宁可重复，也不要悄悄合成一行）。
#[test]
fn nameless_instances_are_not_merged() {
    let list = vec![inst("", "", ""), inst("", "", "")];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].quantity, 1);
    assert_eq!(rows[1].quantity, 1);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("2 个实例"), "{}", warnings[0]);
}

/// 同零件号两种名称：按先出现的显示，另给一条警告。
#[test]
fn conflicting_names_are_reported_once() {
    let list = vec![
        inst("Q1.1", "Q1", "螺栓"),
        inst("Q1.2", "Q1", "垫圈"),
        inst("Q1.3", "Q1", "螺母"),
    ];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "螺栓");
    assert_eq!(rows[0].quantity, 3);
    assert_eq!(warnings.len(), 2);
}

/// 先出现的名字为空时，用后面那个补上（不是一直空着）。
#[test]
fn fills_a_late_name() {
    let list = vec![inst("Q1.1", "Q1", ""), inst("Q1.2", "Q1", "螺栓")];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows[0].name, "螺栓");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 大小写当成同一个零件号（CATIA 里 `q32005` / `Q32005` 是手误，但确实会出现）。
#[test]
fn part_numbers_ignore_case() {
    let list = vec![inst("a.1", "q32005", ""), inst("a.2", "Q32005", "")];
    let (rows, _) = merge(&list);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].quantity, 2);
    // 显示用第一次见到的写法
    assert_eq!(rows[0].part_number, "q32005");
}

/// 编号里的点不当分隔：`Q3.2005.2` 只削掉最后那一段。
#[test]
fn strips_only_the_trailing_index() {
    assert_eq!(instance_no_suffix("Q3.2005.2"), "Q3.2005");
    assert_eq!(instance_no_suffix("Q32005"), "Q32005");
    assert_eq!(instance_no_suffix("支架.10"), "支架");
}

/// 空清单不是错：返回空行，不报警告。
#[test]
fn empty_input_is_empty_output() {
    let (rows, warnings) = merge(&[]);
    assert!(rows.is_empty());
    assert!(warnings.is_empty());
}

/// 名称是编号 / 实例名 / 文件名回填值时，当成没名称（界面再去目录里找）。
///
/// 这是实测踩到的：CATIA 的「名称」字段常被回填成零件号，表里两列一模一样，
/// 看着像读错了。
#[test]
fn backfilled_names_are_dropped() {
    assert_eq!(usable_name("Q32005", "Q32005", "Q32005.1"), "");
    assert_eq!(usable_name("q32005", "Q32005", "q32005.1"), "");
    assert_eq!(usable_name("Q32005.1", "Q32005", "Q32005.1"), "");
    assert_eq!(usable_name("Q32005.CATPart", "Q32005", "Q32005.1"), "");
    assert_eq!(usable_name("支架.CATPart", "", "支架.1"), "");
    assert_eq!(usable_name("Part1", "Q1", "Q1.1"), "");
    assert_eq!(usable_name("Product12", "", ""), "");
}

/// 真名称照留：带数字、带空格、中西文混排都行；看着像默认名的 `PartA` 也不算丢。
#[test]
fn real_names_survive() {
    assert_eq!(usable_name("六角法兰面螺栓", "Q32005", "Q32005.1"), "六角法兰面螺栓");
    assert_eq!(usable_name("  平垫圈  ", "Q32010", ""), "平垫圈");
    assert_eq!(usable_name("PartA 支架", "Q1", "Q1.1"), "PartA 支架");
    assert_eq!(usable_name("M6 螺母", "Q1", "Q1.1"), "M6 螺母");
}

/// 合并后会兜住旧数据里的回填名称（老条目里存的就是错的）。
#[test]
fn merge_drops_backfilled_names() {
    let list = vec![inst("Q1.1", "Q1", "Q1"), inst("Q1.2", "Q1", "Q1")];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "");
    // 两边都被清成空，不算「两种名称」
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 名称取 **CATIA 树里的实例名**去掉末尾 `.N`（用户要的就是树里那一行）。
#[test]
fn name_comes_from_the_instance_name() {
    let list = vec![inst("支架.1", "Q90001", ""), inst("支架.2", "Q90001", "")];
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].name, "支架");
    assert_eq!(rows[0].quantity, 2);
}

/// 实例名优先于 `Nomenclature`（后者常被回填成别的东西）。
#[test]
fn instance_name_wins_over_nomenclature() {
    let list = vec![inst("支架.1", "Q90001", "Q90001")];
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].name, "支架");
}

/// 标准件的实例名就是编号：去掉 `.1` 只剩 `Q32005`，不能当名称用。
#[test]
fn standard_part_instance_name_is_not_a_name() {
    let list = vec![inst("Q32005.1", "Q32005", ""), inst("Q32005.2", "Q32005", "")];
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].name, "");
}

/// 实例名是默认的 `Part1.1` 时也不当名称。
#[test]
fn default_instance_name_is_not_a_name() {
    let list = vec![inst("Part1.1", "Q1", "")];
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].name, "");
}

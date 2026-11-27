use super::*;

fn inst(instance: &str, part_number: &str) -> Instance {
    Instance::new(instance, part_number, false)
}

/// 装配（下面还有子件）：合计零件数时不算它。
fn asm(instance: &str, part_number: &str) -> Instance {
    Instance::new(instance, part_number, true)
}

/// 同一个零件号出现两次 → 一行、数量 2、实例名都留着。
#[test]
fn merges_by_part_number_and_counts() {
    let list = vec![
        inst("Q32005.1", "Q32005"),
        inst("Q32010.1", "Q32010"),
        inst("Q32005.2", "Q32005"),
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
    let list = vec![inst("b.1", "Q9"), inst("a.1", "Q1"), inst("b.2", "Q9")];
    let (rows, _) = merge(&list);
    assert_eq!(
        rows.iter().map(|row| row.part_number.as_str()).collect::<Vec<_>>(),
        vec!["Q9", "Q1"]
    );
}

/// 零件号为空：退回实例名去掉 `.N`，不能把一堆无名件并成一行。
#[test]
fn empty_part_number_falls_back_to_instance_name() {
    let list = vec![inst("支架.1", ""), inst("支架.2", ""), inst("垫片.1", "")];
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
    let list = vec![inst("", ""), inst("", "")];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].quantity, 1);
    assert_eq!(rows[1].quantity, 1);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("2 个实例"), "{}", warnings[0]);
}

/// 同零件号出现两个不同实例名（去序号后不同）：按先出现的显示，另给警告。
#[test]
fn conflicting_names_are_reported_once() {
    let list = vec![
        inst("螺栓.1", "Q1"),
        inst("垫圈.1", "Q1"),
        inst("螺母.1", "Q1"),
    ];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "螺栓");
    assert_eq!(rows[0].quantity, 3);
    assert_eq!(warnings.len(), 2);
}

/// 先出现的实例名取不到时，用后面那个补上（不是一直空着）。
#[test]
fn fills_a_late_name() {
    let list = vec![inst("", "Q1"), inst("Q1.1", "Q1")];
    let (rows, warnings) = merge(&list);
    assert_eq!(rows[0].name, "Q1");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 大小写当成同一个零件号（CATIA 里 `q32005` / `Q32005` 是手误，但确实会出现）。
#[test]
fn part_numbers_ignore_case() {
    let list = vec![inst("a.1", "q32005"), inst("a.2", "Q32005")];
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

/// 名称就是 **CATIA 树里的实例名**去掉末尾 `.N`（用户要的就是树里那一行）。
#[test]
fn name_comes_from_the_instance_name() {
    let list = vec![inst("支架.1", "Q90001"), inst("支架.2", "Q90001")];
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].name, "支架");
    assert_eq!(rows[0].quantity, 2);
}

/// 不做「真假名称」判断：`Part1.1` 也照原样当名称（它可能真是树里的名字）。
#[test]
fn no_name_filtering_at_all() {
    let list = vec![inst("Part1.1", "Q1"), inst("Q32005.1", "Q32005")];
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].name, "Part1");
    assert_eq!(rows[1].name, "Q32005");
}

/// 装配标记会带到合并结果上：同一行既有装配又当零件出现时，仍算装配。
#[test]
fn assembly_flag_is_carried_to_the_row() {
    let list = vec![asm("支架总成.1", "Q100"), asm("支架总成.2", "Q100")];
    let (rows, _) = merge(&list);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].quantity, 2);
    assert!(rows[0].assembly);
}

/// 零件行不能被装配标记污染：只有装配自己那几行是 assembly。
#[test]
fn plain_parts_are_not_assemblies() {
    let list = vec![asm("总成.1", "Q100"), inst("螺栓.1", "Q200")];
    let (rows, _) = merge(&list);
    assert!(rows[0].assembly);
    assert!(!rows[1].assembly);
}

/// 展开子件后数量就是实例数之和：父件出现 2 次、每次 3 个螺栓 → 6 个。
/// （逐实例遍历自然成立，这里用「6 条实例」模拟展开结果，钉住数字不会被改动。）
#[test]
fn expanded_children_are_summed() {
    let mut list = vec![asm("支架.1", "Q100"), asm("支架.2", "Q100")];
    for _ in 0..6 {
        list.push(inst("螺栓.1", "Q200"));
    }
    let (rows, _) = merge(&list);
    assert_eq!(rows[0].part_number, "Q100");
    assert_eq!(rows[0].quantity, 2);
    assert_eq!(rows[1].part_number, "Q200");
    assert_eq!(rows[1].quantity, 6);
}

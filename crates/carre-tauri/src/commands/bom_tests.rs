use super::*;
use carre_core::bom::Instance;

fn inst(instance: &str, part_number: &str) -> Instance {
    Instance::new(instance, part_number, false)
}

/// 装配（下面还有子件）：合计零件数时不算它。
fn asm(instance: &str, part_number: &str) -> Instance {
    Instance::new(instance, part_number, true)
}

/// 读阶段 + 合并阶段的警告都要带上，顺序是「先读后并」。
#[test]
fn keeps_both_kinds_of_warnings_in_order() {
    let list = vec![
        inst("螺栓.1", "Q1"),
        inst("螺母.1", "Q1"),
    ];
    let read = merge_read("总成.CATProduct".into(), &list, vec!["有 1 个实例读不出来".into()]);
    assert_eq!(read.product, "总成.CATProduct");
    assert_eq!(read.warnings.len(), 2);
    assert_eq!(read.warnings[0], "有 1 个实例读不出来");
    assert!(read.warnings[1].contains("两种名称"), "{}", read.warnings[1]);
}

/// 合并后数量与实例名都保留：悬停要看得出「这 2 件是哪两个实例」。
#[test]
fn row_keeps_quantity_and_instances() {
    let list = vec![
        inst("Q1.1", "Q1"),
        inst("Q1.2", "Q1"),
        inst("Q2.1", "Q2"),
    ];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert_eq!(read.rows.len(), 2);
    assert_eq!(read.rows[0].part_number, "Q1");
    assert_eq!(read.rows[0].quantity, 2);
    assert_eq!(read.rows[0].instances, vec!["Q1.1", "Q1.2"]);
    assert_eq!(read.rows[1].quantity, 1);
}

/// 空产品不是错误：返回空表（界面显示「这个产品下面没有件」）。
#[test]
fn empty_product_is_not_an_error() {
    let read = merge_read("空.CATProduct".into(), &[], Vec::new());
    assert!(read.rows.is_empty());
    assert!(read.warnings.is_empty());
}

/// 装配标记要透传给界面（界面据此标「装配」、合计零件数时跳过）。
#[test]
fn assembly_flag_reaches_the_wire() {
    let list = vec![asm("支架总成.1", "Q100"), inst("螺栓.1", "Q200")];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert!(read.rows[0].assembly);
    assert!(!read.rows[1].assembly);
}

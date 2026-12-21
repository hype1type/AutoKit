use super::*;
use carre_core::bom::RawNode;

fn part(instance: &str, part_number: &str) -> RawNode {
    RawNode::part(instance, part_number)
}

fn asm(instance: &str, part_number: &str, children: Vec<RawNode>) -> RawNode {
    RawNode::assembly(instance, part_number, children)
}

/// 读阶段 + 合并阶段的警告都要带上，顺序是「先读后并」。
#[test]
fn keeps_both_kinds_of_warnings_in_order() {
    let list = vec![part("螺栓.1", "Q1"), part("螺母.1", "Q1")];
    let read = merge_read(
        "总成.CATProduct".into(),
        &list,
        vec!["有 1 个实例读不出来".into()],
    );
    assert_eq!(read.product, "总成.CATProduct");
    assert_eq!(read.warnings.len(), 2);
    assert_eq!(read.warnings[0], "有 1 个实例读不出来");
    // 1.30.1（1290ff7）起文案改成「有多个名称，已合并显示」，断言跟着走
    assert!(
        read.warnings[1].contains("多个名称"),
        "{}",
        read.warnings[1]
    );
}

/// 汇总表：数量与实例名都保留（悬停要看得出「这 2 件是哪两个实例」）。
#[test]
fn rows_keep_quantity_and_instances() {
    let list = vec![part("Q1.1", "Q1"), part("Q1.2", "Q1"), part("Q2.1", "Q2")];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert_eq!(read.rows.len(), 2);
    assert_eq!(read.rows[0].part_number, "Q1");
    assert_eq!(read.rows[0].quantity, 2);
    assert_eq!(read.rows[0].instances, vec!["Q1.1", "Q1.2"]);
    assert_eq!(read.rows[1].quantity, 1);
}

/// 空产品不是错误：返回空表和空树（界面显示「这个产品下面没有件」）。
#[test]
fn empty_product_is_not_an_error() {
    let read = merge_read("空.CATProduct".into(), &[], Vec::new());
    assert!(read.tree.is_empty());
    assert!(read.rows.is_empty());
    assert!(read.warnings.is_empty());
}

/// 装配标记要透传给界面（界面据此标「装配」、合计零件数时跳过）。
#[test]
fn assembly_flag_reaches_the_wire() {
    let list = vec![
        asm("支架总成.1", "Q100", vec![part("螺栓.1", "Q200")]),
        part("垫片.1", "Q300"),
    ];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert!(read.tree[0].assembly);
    assert!(!read.tree[1].assembly);
}

/// 树要有层级，且**本层 / 累计两个数都过线**：
/// A 装 2 个 B，B 里 3 个螺栓 → B 行 2/2，螺栓行 3/6。
#[test]
fn tree_carries_layer_and_total_quantities() {
    let bolts = || {
        vec![
            part("螺栓.1", "Q1"),
            part("螺栓.2", "Q1"),
            part("螺栓.3", "Q1"),
        ]
    };
    let list = vec![asm(
        "总成.1",
        "A",
        vec![asm("分总成.1", "B", bolts()), asm("分总成.2", "B", bolts())],
    )];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert_eq!(read.tree.len(), 1);
    let b = &read.tree[0].children[0];
    assert_eq!(b.part_number, "B");
    assert_eq!(b.quantity, 2);
    assert_eq!(b.total, 2);
    let bolt = &b.children[0];
    assert_eq!(bolt.part_number, "Q1");
    assert_eq!(bolt.quantity, 3);
    assert_eq!(bolt.total, 6);
}

/// 不同装配体下同样的件在**树里分开**，在**汇总表里合并**。
#[test]
fn tree_stays_apart_while_rows_merge() {
    let list = vec![
        asm(
            "支架总成.1",
            "A1",
            vec![part("螺栓.1", "Q1"), part("螺栓.2", "Q1")],
        ),
        asm("门总成.1", "A2", vec![part("螺栓.1", "Q1")]),
    ];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert_eq!(read.tree[0].children[0].quantity, 2);
    assert_eq!(read.tree[1].children[0].quantity, 1);
    let bolt = read
        .rows
        .iter()
        .find(|row| row.part_number == "Q1")
        .unwrap();
    assert_eq!(bolt.quantity, 3);
}

/// 编号为空的行：零件号**留空**（界面显示「—」），名称照旧是实例名。
///
/// 这是用户反复反馈的那条：编号列里绝不能出现「支架」这种名字。
#[test]
fn empty_part_number_stays_empty_on_the_wire() {
    let list = vec![part("支架.1", ""), part("螺栓.1", "Q1")];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert_eq!(read.tree[0].part_number, "");
    assert_eq!(read.tree[0].name, "支架");
    assert_eq!(read.rows[0].part_number, "");
    assert_eq!(read.rows[0].name, "支架");
    assert_eq!(read.rows[1].part_number, "Q1");
}

// ---------------------------------------------------------------- 路径页

/// 树节点的路径要过线（界面按它画路径页）。
#[test]
fn paths_reach_the_wire() {
    let list = vec![
        RawNode::part("Q1.1", "Q1").with_path(r"D:/PJ/A/Q1.CATPart"),
        RawNode::part("Q2.1", "Q2"),
    ];
    let read = merge_read("总成.CATProduct".into(), &list, Vec::new());
    assert_eq!(read.tree[0].paths, vec![r"D:/PJ/A/Q1.CATPart"]);
    // 读不到路径 = 空数组（界面靠长度判「有没有」，空串会被当成有）
    assert!(read.tree[1].paths.is_empty());
}

/// 「打开文件夹」的校验：空 / 相对路径要说清原因，不拿工作目录去猜。
#[test]
fn folder_of_rejects_empty_and_relative() {
    for bad in ["", "   "] {
        assert!(folder_of(bad).unwrap_err().contains("没有路径"), "{bad:?}");
    }
    let relative = folder_of(r"PJ\A\Q1.CATPart").unwrap_err();
    assert!(relative.contains("绝对路径"), "{relative}");
}

/// 够不到上级文件夹的路径（盘符根）不能硬开。
#[test]
fn folder_of_needs_a_parent() {
    assert!(folder_of(r"D:/").is_err());
}

/// 文件夹不在了要直说 —— 路径页的意义就是让人看到这个，别退化成「点了没反应」。
#[test]
fn folder_of_reports_a_missing_folder() {
    let missing = r"D:/CarRe/__no_such_dir__/Q1.CATPart";
    let err = folder_of(missing).unwrap_err();
    assert!(err.contains("文件夹不在了"), "{err}");
}

/// 正常路径（文件在不在都行）→ 上面那一层文件夹。
#[test]
fn folder_of_takes_the_folder_even_if_the_file_is_gone() {
    let dir = std::env::temp_dir();
    let file = dir.join("carre_no_such_part.CATPart");
    let got = folder_of(file.to_string_lossy().as_ref()).unwrap();
    // `Temp` 这些目录在 Windows 上可能是 8.3 短名，用规范化的尾路径比对
    assert_eq!(
        got.file_name().unwrap().to_string_lossy().to_lowercase(),
        dir.file_name().unwrap().to_string_lossy().to_lowercase()
    );
}

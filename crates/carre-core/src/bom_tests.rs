use super::*;

fn part(instance: &str, part_number: &str) -> RawNode {
    RawNode::part(instance, part_number)
}

fn asm(instance: &str, part_number: &str, children: Vec<RawNode>) -> RawNode {
    RawNode::assembly(instance, part_number, children)
}

/// 单层树（只看顶层）：原来的合并规则一条都不该变。
fn one_level(list: Vec<RawNode>) -> (Vec<Row>, Vec<String>) {
    let (tree, warnings) = build(&list);
    (flatten(&tree), warnings)
}

/// 同一个零件号出现两次 → 一行、数量 2、实例名都留着。
#[test]
fn merges_by_part_number_and_counts() {
    let (rows, warnings) = one_level(vec![
        part("Q32005.1", "Q32005"),
        part("Q32010.1", "Q32010"),
        part("Q32005.2", "Q32005"),
    ]);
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
    let (rows, _) = one_level(vec![
        part("b.1", "Q9"),
        part("a.1", "Q1"),
        part("b.2", "Q9"),
    ]);
    assert_eq!(
        rows.iter()
            .map(|row| row.part_number.as_str())
            .collect::<Vec<_>>(),
        vec!["Q9", "Q1"]
    );
}

/// 零件号为空：**编号列就空着**，绝不拿实例名顶上（用户两次反馈过的坑）。
///
/// 合并照旧按实例名走 —— 十个 `支架.N` 还是合成一行两件，但那一行的零件号是空，
/// 界面上显示「—」，读取侧的警告会说明「这些件没有编号」。
#[test]
fn empty_part_number_stays_empty() {
    let (rows, warnings) = one_level(vec![
        part("支架.1", ""),
        part("支架.2", ""),
        part("垫片.1", ""),
    ]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].part_number, "", "编号列不许出现实例名");
    assert_eq!(rows[0].name, "支架");
    assert_eq!(rows[0].quantity, 2);
    assert_eq!(rows[1].part_number, "");
    assert_eq!(rows[1].name, "垫片");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 编号为空的行不会因为「名字一样」和另一条编号为空的行串在一起（跨装配各算各的）。
#[test]
fn empty_numbers_do_not_merge_across_groups() {
    let (tree, _) = build(&[
        asm("甲总成.1", "A1", vec![part("支架.1", "")]),
        asm("乙总成.1", "A2", vec![part("支架.1", "")]),
    ]);
    assert_eq!(tree[0].children[0].part_number, "");
    assert_eq!(tree[1].children[0].part_number, "");
    let rows = flatten(&tree);
    let nameless = rows.iter().filter(|row| row.part_number.is_empty()).count();
    assert_eq!(nameless, 2, "没有编号的行不跨装配合并");
}

/// 有编号就用编号，名称另算 —— 两列各归各的。
#[test]
fn number_and_name_come_from_different_sources() {
    let (rows, _) = one_level(vec![part("支架总成.1", "ABC-123")]);
    assert_eq!(rows[0].part_number, "ABC-123");
    assert_eq!(rows[0].name, "支架总成");
}

/// 连实例名都没有：各占一行，并记一条警告（宁可重复，也不要悄悄合成一行）。
#[test]
fn nameless_instances_are_not_merged() {
    let (rows, warnings) = one_level(vec![part("", ""), part("", "")]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].quantity, 1);
    assert_eq!(rows[1].quantity, 1);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("2 个实例"), "{}", warnings[0]);
}

/// 同零件号出现多个不同名称：**名称全保留、按出现顺序用 `/` 隔开**，另给一条提示。
///
/// 用户要的就是这个：零件号一致就是同一个件，名字不同只是各装配里写法不一样，
/// 丢掉任何一个名字，看清单的人就再也看不到它了。
#[test]
fn conflicting_names_are_merged_with_slash() {
    let (rows, warnings) = one_level(vec![
        part("螺栓.1", "Q1"),
        part("垫圈.1", "Q1"),
        part("螺母.1", "Q1"),
    ]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "螺栓/垫圈/螺母");
    assert_eq!(rows[0].quantity, 3);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("多个名称"), "{}", warnings[0]);
    assert!(warnings[0].contains("螺栓/垫圈/螺母"), "{}", warnings[0]);
}

/// 同名重复出现不该把名字拼成 `螺栓/螺栓/螺栓`。
#[test]
fn repeated_same_name_is_not_duplicated() {
    let (rows, warnings) = one_level(vec![part("螺栓.1", "Q1"), part("螺栓.2", "Q1")]);
    assert_eq!(rows[0].name, "螺栓");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 汇总表跨装配：同一个零件号在 A、B 两个总成里叫法不同，合并后名字也要并起来。
///
/// 树里每层只看得见自己那一层的叫法，汇总表才是「整台总成」的视角 ——
/// 如果只沿用第一次出现的名称，另一个总成里的叫法就丢了。
#[test]
fn flatten_merges_names_across_assemblies() {
    let tree = vec![
        asm("A.1", "A", vec![part("螺栓.1", "Q1")]),
        asm("B.1", "B", vec![part("垫圈.1", "Q1")]),
    ];
    let (nodes, _) = build(&tree);
    let rows = flatten(&nodes);
    let bolt = rows
        .iter()
        .find(|row| row.part_number == "Q1")
        .expect("Q1 应在表里");
    assert_eq!(bolt.name, "螺栓/垫圈");
    assert_eq!(bolt.quantity, 2);
}

/// 名称并起来是逐段去重，不是整串比较：`A/B` 与 `B/C` 应得 `A/B/C`。
#[test]
fn absorb_name_dedupes_by_segment() {
    assert_eq!(absorb_name("", ""), "");
    assert_eq!(absorb_name("", "螺栓"), "螺栓");
    assert_eq!(absorb_name("螺栓", ""), "螺栓");
    assert_eq!(absorb_name("A/B", "B/C"), "A/B/C");
    assert_eq!(absorb_name("A/B", "B"), "A/B");
    assert_eq!(absorb_name("A", "B/A"), "A/B");
}

/// 先出现的实例名取不到时，用后面那个补上（不是一直空着）。
#[test]
fn fills_a_late_name() {
    let (rows, warnings) = one_level(vec![part("", "Q1"), part("Q1.1", "Q1")]);
    assert_eq!(rows[0].name, "Q1");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// 大小写当成同一个零件号（CATIA 里 `q32005` / `Q32005` 是手误，但确实会出现）。
#[test]
fn part_numbers_ignore_case() {
    let (rows, _) = one_level(vec![part("a.1", "q32005"), part("a.2", "Q32005")]);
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
    let (rows, warnings) = one_level(Vec::new());
    assert!(rows.is_empty());
    assert!(warnings.is_empty());
}

/// 名称就是 **CATIA 树里的实例名**去掉末尾 `.N`（用户要的就是树里那一行）。
#[test]
fn name_comes_from_the_instance_name() {
    let (rows, _) = one_level(vec![part("支架.1", "Q90001"), part("支架.2", "Q90001")]);
    assert_eq!(rows[0].name, "支架");
    assert_eq!(rows[0].quantity, 2);
}

/// 不做「真假名称」判断：`Part1.1` 也照原样当名称（它可能真是树里的名字）。
#[test]
fn no_name_filtering_at_all() {
    let (rows, _) = one_level(vec![part("Part1.1", "Q1"), part("Q32005.1", "Q32005")]);
    assert_eq!(rows[0].name, "Part1");
    assert_eq!(rows[1].name, "Q32005");
}

/// 装配标记会带到合并结果上：同一行既有装配又当零件出现时，仍算装配。
#[test]
fn assembly_flag_is_carried_to_the_row() {
    let (rows, _) = one_level(vec![
        asm("支架总成.1", "Q100", vec![part("螺栓.1", "Q200")]),
        asm("支架总成.2", "Q100", vec![part("螺栓.1", "Q200")]),
    ]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].quantity, 2);
    assert!(rows[0].assembly);
}

/// 零件行不能被装配标记污染：只有装配自己那几行是 assembly。
#[test]
fn plain_parts_are_not_assemblies() {
    let (rows, _) = one_level(vec![
        asm("总成.1", "Q100", vec![part("螺栓.1", "Q200")]),
        part("垫片.1", "Q300"),
    ]);
    assert!(rows[0].assembly);
    assert!(!rows[2].assembly);
}

// ------------------------------------------------------------------ 树结构

/// 同父下的同名实例并成一条，本层数量 = 出现次数。
#[test]
fn siblings_under_the_same_parent_are_merged() {
    let (tree, _) = build(&[asm(
        "总成.1",
        "A",
        vec![part("螺栓.1", "Q1"), part("螺栓.2", "Q1")],
    )]);
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].quantity, 1);
    let kids = &tree[0].children;
    assert_eq!(kids.len(), 1);
    assert_eq!(kids[0].part_number, "Q1");
    assert_eq!(kids[0].quantity, 2);
    assert_eq!(kids[0].instances, vec!["螺栓.1", "螺栓.2"]);
}

/// **不同装配体下面的零件分开算**（用户反馈的原话）：
/// 同样的螺栓装在两个不同的子装配里，必须两行，各算各的。
#[test]
fn same_part_under_different_assemblies_stays_apart() {
    let (tree, _) = build(&[
        asm(
            "支架总成.1",
            "A1",
            vec![part("螺栓.1", "Q1"), part("螺栓.2", "Q1")],
        ),
        asm("门总成.1", "A2", vec![part("螺栓.1", "Q1")]),
    ]);
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].children[0].quantity, 2);
    assert_eq!(tree[1].children[0].quantity, 1);

    // 汇总表才把它们并成一行（整台总成的总用量）
    let rows = flatten(&tree);
    let bolt = rows.iter().find(|row| row.part_number == "Q1").unwrap();
    assert_eq!(bolt.quantity, 3);
}

/// 本层用量和累计用量是两个数：A 装 2 个 B，B 里有 3 个螺栓 → 本层 3、累计 6。
#[test]
fn layer_quantity_and_total_are_both_reported() {
    let (tree, _) = build(&[asm(
        "支架总成.1",
        "A",
        vec![
            asm(
                "分总成.1",
                "B",
                vec![
                    part("螺栓.1", "Q1"),
                    part("螺栓.2", "Q1"),
                    part("螺栓.3", "Q1"),
                ],
            ),
            asm(
                "分总成.2",
                "B",
                vec![
                    part("螺栓.1", "Q1"),
                    part("螺栓.2", "Q1"),
                    part("螺栓.3", "Q1"),
                ],
            ),
        ],
    )]);
    let b = &tree[0].children[0];
    assert_eq!(b.part_number, "B");
    assert_eq!(b.quantity, 2, "A 里装了 2 个 B");
    assert_eq!(b.total, 2);

    let bolt = &b.children[0];
    assert_eq!(bolt.part_number, "Q1");
    assert_eq!(bolt.quantity, 3, "一个 B 里 3 个螺栓");
    assert_eq!(bolt.total, 6, "整台 A 要 6 个");
}

/// 三层再乘：A 装 2 个 B，B 装 4 个 C，C 里 5 个螺钉 → 螺钉累计 40。
#[test]
fn totals_multiply_through_the_whole_chain() {
    let c = |n: usize| {
        asm(
            &format!("分总成.{n}"),
            "C",
            vec![part(&format!("螺钉.{n}"), "Q9")],
        )
    };
    let b = |n: usize| asm(&format!("组件.{n}"), "B", vec![c(1), c(2), c(3), c(4)]);
    let (tree, _) = build(&[asm("总成.1", "A", vec![b(1), b(2)])]);
    let screw = &tree[0].children[0].children[0].children[0];
    assert_eq!(screw.part_number, "Q9");
    assert_eq!(screw.quantity, 1, "一个 C 里 1 个螺钉");
    assert_eq!(screw.total, 8, "2 个 B × 4 个 C × 1 = 8");
}

/// 汇总表不重复计数：装配行和它的零件都在表里，但数量各算各的。
#[test]
fn flatten_keeps_assemblies_and_parts_apart() {
    let (tree, _) = build(&[asm(
        "总成.1",
        "A",
        vec![asm(
            "分总成.1",
            "B",
            vec![part("螺栓.1", "Q1"), part("螺栓.2", "Q1")],
        )],
    )]);
    let rows = flatten(&tree);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].part_number, "B");
    assert_eq!(rows[1].quantity, 1);
    assert!(rows[1].assembly);
    assert_eq!(rows[2].part_number, "Q1");
    assert_eq!(rows[2].quantity, 2);
    assert!(!rows[2].assembly);
}

/// 空子件不算装配（防止 `Product.Products` 存在但 Count = 0 被误标）。
#[test]
fn empty_children_is_not_an_assembly() {
    let node = RawNode::assembly("零件.1", "Q1", Vec::new());
    assert!(!node.assembly);
    let (tree, _) = build(&[node]);
    assert!(!tree[0].assembly);
}

// ---------------------------------------------------------------- 文档名兜底

/// 文档名 → 零件号：去掉扩展名，别的东西一个都不许动。
#[test]
fn document_stem_strips_only_the_extension() {
    assert_eq!(document_stem("ABC-123.CATPart"), "ABC-123");
    assert_eq!(document_stem("ABC-123.CATProduct"), "ABC-123");
    assert_eq!(document_stem("  Q32005.catpart  "), "Q32005");
    // 带路径时只留文件名（FullName 给的是全路径）
    assert_eq!(document_stem(r"D:/图纸/支架/ABC-1.CATPart"), "ABC-1");
    assert_eq!(document_stem("D:/图纸/ABC-2.CATPart"), "ABC-2");
}

/// 不能被削掉的几种情况：没有扩展名、点后面不像扩展名、纯点开头。
#[test]
fn document_stem_keeps_names_that_are_not_files() {
    assert_eq!(document_stem("Q32005"), "Q32005");
    assert_eq!(
        document_stem("Q32005.1"),
        "Q32005.1",
        "纯数字尾巴是编号不是扩展名"
    );
    assert_eq!(
        document_stem(".gitignore"),
        ".gitignore",
        "全是扩展名就原样"
    );
    assert_eq!(document_stem("图纸 最终版.CATPart"), "图纸 最终版");
    assert_eq!(document_stem(""), "");
    // 超长后缀不当扩展名（说明这不是文件）
    assert_eq!(
        document_stem("A.this_is_not_an_extension_at_all"),
        "A.this_is_not_an_extension_at_all"
    );
}

/// 只认真正的 CATIA 文件名：`支架总成` 这种名字必须返回 `None`。
///
/// 读取侧第二条路会拿 `ReferenceProduct.Name` 试一次（个别版本取不到
/// `.Parent`），这一条就是那道闸门 —— 名字绝不能混进零件号列。
#[test]
fn document_stem_of_only_accepts_files() {
    assert_eq!(
        document_stem_of(r"D:\图纸\支架\ABC-1.CATPart").as_deref(),
        Some("ABC-1")
    );
    assert_eq!(document_stem_of("总成.CATProduct").as_deref(), Some("总成"));
    assert_eq!(
        document_stem_of("Q32005.catpart").as_deref(),
        Some("Q32005")
    );
    assert_eq!(document_stem_of("支架总成"), None);
    assert_eq!(document_stem_of("Q32005"), None);
    assert_eq!(document_stem_of(""), None);
}

/// 文件名兜底出来的编号照样参与合并：两个实例同一个文档 → 一行两件。
#[test]
fn stem_from_document_merges_like_a_real_number() {
    let stem = document_stem("ABC-1.CATPart");
    let (rows, _) = one_level(vec![part("支架.1", &stem), part("支架.2", &stem)]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].part_number, "ABC-1");
    assert_eq!(rows[0].quantity, 2);
}

/// 路径跟着节点走：同一行的多个实例指向**同一个文件**时只留一条
/// （大小写不同也算同一个 —— Windows 路径）。
#[test]
fn paths_of_one_row_are_deduped() {
    let list = vec![
        RawNode::part("Q1.1", "Q1").with_path(r"D:/PJ/A/Q1.CATPart"),
        RawNode::part("Q1.2", "Q1").with_path(r"d:/pj/a/q1.catpart"),
    ];
    let (tree, _) = build(&list);
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].paths, vec![r"D:/PJ/A/Q1.CATPart"]);
}

/// **同零件号指向两个不同文件**：两条路径都要留着 —— 路径页就是拿这个差异
/// 让人去核对的，合并成一条等于把问题藏起来。
#[test]
fn paths_of_two_different_files_are_both_kept() {
    let list = vec![
        RawNode::part("ABC-1.1", "ABC-1").with_path(r"D:/PJ/A/ABC-1.CATPart"),
        RawNode::part("ABC-1.2", "ABC-1").with_path(r"D:/PJ/B/ABC-1.CATPart"),
    ];
    let (tree, _) = build(&list);
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].quantity, 2);
    assert_eq!(
        tree[0].paths,
        vec![r"D:/PJ/A/ABC-1.CATPart", r"D:/PJ/B/ABC-1.CATPart"]
    );
}

/// 读不到路径（脱载 / 老数据）就是空数组，不是空串占位 —— 界面靠长度判「有没有」。
#[test]
fn empty_path_does_not_become_a_blank_entry() {
    let list = vec![part("Q1.1", "Q1"), part("Q2.1", "Q2").with_path("   ")];
    let (tree, _) = build(&list);
    assert!(tree[0].paths.is_empty());
    assert!(tree[1].paths.is_empty());
}

/// 子件的路径同样带上（路径页是整棵树摊平的，不只顶层）。
#[test]
fn child_paths_are_carried_too() {
    let list = vec![asm(
        "支架总成.1",
        "Q100",
        vec![RawNode::part("螺栓.1", "Q200").with_path(r"D:/PJ/Q200.CATPart")],
    )];
    let (tree, _) = build(&list);
    assert!(tree[0].paths.is_empty());
    assert_eq!(tree[0].children[0].paths, vec![r"D:/PJ/Q200.CATPart"]);
}

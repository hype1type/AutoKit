//! `block.rs` 的用例。
//!
//! 单独一个文件只为体积（`block.rs` 顶到行数上限）。用 `#[path]` 挂回去，
//! 仍然是 `block::tests::*`，`cargo test -p carre-core block::` 照样一次跑完。

use super::*;
use serde_json::json;

    /// 认不出的类型原样保留：不许被静默改写成「文字」。
    #[test]
    fn unknown_kind_round_trips_verbatim() {
        let raw = "\"富文本\"";
        let kind: BlockKind = serde_json::from_str(raw).unwrap();
        assert_eq!(kind, BlockKind::Unknown("富文本".to_string()));
        assert!(!kind.is_known());
        assert_eq!(serde_json::to_string(&kind).unwrap(), raw);
    }

    #[test]
    fn empty_kind_reads_as_text() {
        let kind: BlockKind = serde_json::from_str("\"\"").unwrap();
        assert_eq!(kind, BlockKind::Text);
    }

    /// 数组值读成「甲、乙」：列表里一行显示得下。
    #[test]
    fn arrays_join_for_display() {
        let value = json!(["a.png", "b.png"]);
        assert_eq!(as_text(Some(&value)), "a.png、b.png");
        assert_eq!(as_texts(Some(&value)).len(), 2);
    }

    /// 0 不是空，空数组才是空 —— 必填判断靠它。
    #[test]
    fn zero_is_not_empty() {
        assert!(!is_empty_value(Some(&json!(0))));
        assert!(is_empty_value(Some(&json!([]))));
        assert!(is_empty_value(Some(&json!("   "))));
        assert!(!is_empty_value(Some(&json!({"a": 1}))));
    }

    /// 字符串里的数字也算数值（老数据常是手填的）。
    #[test]
    fn whole_numbers_print_without_decimal_point() {
        // 表里 13.5 与 16 混排时，别出现「16.0」
        assert_eq!(as_text(Some(&json!(16.0))), "16");
        assert_eq!(as_text(Some(&json!(13.5))), "13.5");
        assert_eq!(as_text(Some(&json!(16))), "16");
    }

    #[test]
    fn numbers_from_strings() {
        assert_eq!(as_number(Some(&json!("12.5"))), Some(12.5));
        assert_eq!(as_number(Some(&json!(8))), Some(8.0));
        assert_eq!(as_number(Some(&json!("由工艺控制"))), None);
    }

    /// 键是 JSON 落点：空、带空格、带点的都不收。
    #[test]
    fn key_rules() {
        assert!(BlockDef::check_key("标准号").is_ok());
        assert!(BlockDef::check_key("").is_err());
        assert!(BlockDef::check_key(" 标准号 ").is_err());
        assert!(BlockDef::check_key("标准.号").is_err());
        assert!(BlockDef::check_key("标准/号").is_err());
    }

    /// 排版块（小标题 / 分隔线）不录入数据；其余都要。
    #[test]
    fn layout_blocks_have_no_value() {
        assert!(!BlockKind::parse("小标题").is_input());
        assert!(!BlockKind::parse("分隔线").is_input());
        assert!(BlockKind::parse("图片").is_input());
        assert!(BlockKind::parse("").is_input());
    }

    /// `BLOCK_KINDS` 里每一项都必须认得出、且写回去名字不变。
    ///
    /// 这条是防「常量漏了某个类型」的硬护栏：以前 `BLOCK_KINDS` 停在 `Parts` 之前，
    /// 模板编辑器里就加不出标准件块，命令层只好再手抄一份白名单去补。
    #[test]
    fn every_listed_kind_round_trips() {
        for name in BLOCK_KINDS {
            let kind = BlockKind::parse(name);
            assert!(kind.is_known(), "BLOCK_KINDS 里的「{name}」解析不出来");
            assert_eq!(kind.as_str(), *name, "「{name}」写回去换了名字");
            assert_eq!(
                serde_json::to_string(&kind).unwrap(),
                format!("\"{name}\""),
                "「{name}」存成文件不是这个名字"
            );
        }
    }

    /// 反过来：每种认得的类型都必须出现在 `BLOCK_KINDS` 里（不能只加枚举不加清单）。
    #[test]
    fn block_kinds_covers_every_known_variant() {
        let all = [
            BlockKind::Text,
            BlockKind::LongText,
            BlockKind::Number,
            BlockKind::Date,
            BlockKind::Select,
            BlockKind::Link,
            BlockKind::Image,
            BlockKind::Attach,
            BlockKind::Parts,
            BlockKind::Tags,
            BlockKind::Group(GroupPreset::Plain),
            BlockKind::Group(GroupPreset::Select),
            BlockKind::Group(GroupPreset::Schematic),
            BlockKind::Group(GroupPreset::Harness),
            BlockKind::Table,
            BlockKind::Ref,
            BlockKind::Judge,
            BlockKind::Copy,
            BlockKind::Script,
            BlockKind::CatiaMacro,
            BlockKind::Kb,
            BlockKind::Bom,
            BlockKind::Heading,
            BlockKind::Divider,
        ];
        let mut canonical: Vec<&str> = all.iter().map(|kind| kind.as_str()).collect();
        canonical.sort();
        canonical.dedup();
        let mut listed: Vec<&str> = BLOCK_KINDS.to_vec();
        listed.sort();
        assert_eq!(
            canonical, listed,
            "BLOCK_KINDS 和枚举能写出的类型名必须一一对应：{BLOCK_KINDS:?}"
        );
    }

    /// 三套预设必须自带子块，且子块键在组内唯一、都是录入型。
    ///
    /// 预设是「加一块」时直接落进模板的内容，脏了就是每一页都脏。
    #[test]
    fn group_presets_are_sane() {
        for preset in [
            GroupPreset::Select,
            GroupPreset::Schematic,
            GroupPreset::Harness,
        ] {
            let subs = preset.sub_blocks();
            assert!(!subs.is_empty(), "预设「{}」一个字段都没有", preset.as_str());
            let mut keys: Vec<&str> = Vec::new();
            for sub in &subs {
                assert!(
                    BlockDef::check_key(&sub.key).is_ok(),
                    "预设「{}」里的键「{}」不合法",
                    preset.as_str(),
                    sub.key
                );
                assert!(
                    sub.kind.is_group_child(),
                    "预设「{}」里的「{}」是「{}」，组里放不下",
                    preset.as_str(),
                    sub.key,
                    sub.kind.as_str()
                );
                assert!(!keys.contains(&sub.key.as_str()), "键「{}」重了", sub.key);
                keys.push(sub.key.as_str());
            }
        }
        assert!(GroupPreset::Plain.sub_blocks().is_empty(), "通用分组出厂应是空的");
    }

    /// 组合块 / 表格 / 交叉引用都是录入块：占数据键，不是排版块。
    #[test]
    fn composite_kinds_are_inputs() {
        for name in ["组合块", "表格", "交叉引用"] {
            let kind = BlockKind::parse(name);
            assert!(kind.is_known(), "「{name}」解析不出来");
            assert_eq!(kind.as_str(), name, "「{name}」写回去换了名字");
            assert!(kind.is_input(), "「{name}」有数据落点，不能当排版块");
            assert!(!kind.is_action(), "「{name}」不是动作按钮");
            assert!(!kind.is_text_value(), "「{name}」的值不是一段文字");
        }
        // 旧的选型 / 原理图 / 线束 / 分组类型还能打开老模板，写回统一成组合块
        for old in ["选型", "原理图", "线束", "分组"] {
            let kind = BlockKind::parse(old);
            assert!(kind.is_known(), "旧类型「{old}」要能读");
            assert_eq!(kind.as_str(), "组合块", "「{old}」写回要归一成组合块");
        }
        // 只有录入型能进组
        assert!(BlockKind::Text.is_group_child());
        assert!(BlockKind::Attach.is_group_child());
        assert!(!BlockKind::Group(GroupPreset::Plain).is_group_child());
        assert!(!BlockKind::Table.is_group_child());
        assert!(!BlockKind::Image.is_group_child());
    }

    /// 组的子块存进模板要能原样读回来（不然「加一套字段」保存一次就丢）。
    ///
    /// 旧版本用「选型」等预设名存过模板：子块一个不能丢，但保存后类型归一成组合块。
    #[test]
    fn group_subs_round_trip() {
        let mut block = BlockDef::new("组合块", BlockKind::Group(GroupPreset::Select));
        block.sub = GroupPreset::Select.sub_blocks();
        let json = serde_json::to_string(&block).unwrap();
        assert!(json.contains("\"组合块\""), "类型名要写回组合块：{json}");
        let back: BlockDef = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind, BlockKind::Group(GroupPreset::Plain));
        assert_eq!(back.sub.len(), block.sub.len());
        assert_eq!(back.sub[0].key, "件号");
        assert_eq!(back.sub[0].label, "件号");
    }

    /// 动作块：界面上是按钮，不是输入框；但照样占数据键。
    #[test]
    fn action_kinds_are_marked() {        for name in ["判断", "复制", "脚本", "CATIA宏", "知识工程", "BOM清单"] {
            let kind = BlockKind::parse(name);
            assert!(kind.is_action(), "「{name}」应该算动作块");
            assert!(kind.is_input(), "「{name}」占数据键，不能当排版块");
        }
        assert!(!BlockKind::parse("文字").is_action());
        assert!(!BlockKind::parse("标准件").is_action());
    }

    /// 对齐 / 字号存成中文，人改文件时读得懂；认不出的按默认值。
    #[test]
    fn layout_enums_round_trip() {
        assert_eq!(serde_json::to_string(&Align::Center).unwrap(), "\"中\"");
        assert_eq!(Align::parse("右对齐"), Align::Right);
        assert_eq!(Align::parse("乱写"), Align::Left);
        assert_eq!(serde_json::to_string(&FontScale::Large).unwrap(), "\"大\"");
        assert_eq!(FontScale::parse("小字"), FontScale::Small);
        assert_eq!(FontScale::parse(""), FontScale::Normal);
    }

    /// 新块按类型带默认排版：小标题又大又粗又整栏，数值靠右。
    #[test]
    fn layout_defaults_follow_kind() {
        let heading = BlockDef::new("分节", BlockKind::Heading).with_layout_defaults();
        assert!(heading.bold);
        assert_eq!(heading.size, FontScale::Large);
        assert_eq!(heading.width, BlockWidth::FULL);

        let number = BlockDef::new("厚度", BlockKind::Number).with_layout_defaults();
        assert_eq!(number.align, Align::Right);
        // 数值默认还是半栏：两列并排看尺寸表更省地方
        assert_eq!(number.width, BlockWidth::HALF);
    }

    /// 占宽写回磁盘时，半 / 整两档**仍然写老词**。
    ///
    /// 这条是「升级不用迁移」的护栏：存量模板里只有 `"半栏"` 和 `"整栏"`，
    /// 序列化后必须一个字节都不变，否则用户回滚到老版本会打不开模板。
    /// 谁把 6 / 12 改成写数字，这里立刻红。
    #[test]
    fn width_keeps_old_spelling_on_disk() {
        assert_eq!(
            serde_json::to_string(&BlockWidth::HALF).unwrap(),
            "\"半栏\""
        );
        assert_eq!(
            serde_json::to_string(&BlockWidth::FULL).unwrap(),
            "\"整栏\""
        );
        // 只有非标准档才写新词；老版本读不懂也是退成半栏，不会整个模板报错
        assert_eq!(
            serde_json::to_string(&BlockWidth::new(7)).unwrap(),
            "\"7栏\""
        );
    }

    /// 读的时候三种写法都认：老词、带「栏」的新词、裸数字。
    #[test]
    fn width_accepts_old_new_and_numeric() {
        for (raw, cols) in [
            ("\"半栏\"", 6),
            ("\"整栏\"", 12),
            ("\"全宽\"", 12), // 更老的别名还认
            ("\"整行\"", 12),
            ("\"7栏\"", 7),
            ("\"9\"", 9),
            ("9", 9),
            ("12", 12),
        ] {
            let width: BlockWidth = serde_json::from_str(raw).unwrap();
            assert_eq!(width.cols(), cols, "{raw} 应该读成 {cols} 栏");
        }
    }

    /// 越界值夹进 3..=12：手改文件写 0 或 40 不许把栅格撑破。
    #[test]
    fn width_clamps_into_grid() {
        assert_eq!(BlockWidth::new(0).cols(), BlockWidth::MIN);
        assert_eq!(BlockWidth::new(1).cols(), BlockWidth::MIN);
        assert_eq!(BlockWidth::new(40).cols(), BlockWidth::COLUMNS);
        assert_eq!(
            serde_json::from_str::<BlockWidth>("99").unwrap().cols(),
            12
        );
        // 认不出的文字退回半栏 —— 和升级前的兜底一致，行为不突变
        assert_eq!(BlockWidth::parse("奇宽").cols(), 6);
    }

    /// 半 / 整两档的语义没变：老代码拿 `is_full` 当分界线，仍然成立。
    #[test]
    fn half_and_full_keep_their_meaning() {
        assert!(!BlockWidth::HALF.is_full());
        assert!(BlockWidth::FULL.is_full());
        assert_eq!(BlockWidth::default(), BlockWidth::HALF);
        // 半栏正好是栅格的一半，整栏正好铺满
        assert_eq!(BlockWidth::HALF.cols(), BlockWidth::COLUMNS / 2);
        assert_eq!(BlockWidth::FULL.cols(), BlockWidth::COLUMNS);
    }

    /// 附件默认整栏（一行一个文件，半栏放不下），并且值按列表读。
    #[test]
    fn attachment_defaults_are_full_width_and_listed() {
        let attach = BlockDef::new("图纸", BlockKind::Attach).with_layout_defaults();
        assert_eq!(attach.width, BlockWidth::FULL);
        assert!(attach.kind.is_list());
        assert!(attach.is_input());
        assert!(!attach.kind.is_action());
        // 别名：手写模板写「文件」也认
        assert_eq!(BlockKind::parse("文件"), BlockKind::Attach);
        assert_eq!(BlockKind::parse("files"), BlockKind::Attach);
    }

    /// 附件块的「怎么管文件」存在选项第一位；没配的按链接（不复制）。
    #[test]
    fn attach_mode_reads_first_option() {
        assert_eq!(AttachMode::of(&BlockDef::new("图纸", BlockKind::Attach)), AttachMode::Link);
        let mut copied = BlockDef::new("图纸", BlockKind::Attach);
        copied.options = vec!["复制".to_string()];
        assert_eq!(AttachMode::of(&copied), AttachMode::Copy);

        assert_eq!(AttachMode::parse("链接"), AttachMode::Link);
        assert_eq!(AttachMode::parse("拷贝"), AttachMode::Copy);
        assert_eq!(AttachMode::parse("乱写"), AttachMode::Link);
        assert_eq!(AttachMode::parse("").as_str(), "链接");
        assert_eq!(AttachMode::Copy.as_str(), "复制");
    }

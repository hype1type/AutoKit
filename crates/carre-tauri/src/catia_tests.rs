    use super::{collect_outputs, decode_text, is_macro_file, parse_macro_schema};
    use std::collections::BTreeMap;

    /// 后缀白名单：CATIA 的文件系统宏库只认这两种。`ext` 是 `.vbs` 时必须挡住，
    /// 否则用户以为自己放进去了，实际 CATIA 报 Unknown macro program。
    #[test]
    fn macro_extensions_are_limited_to_catia_kinds() {
        use std::path::Path;
        assert!(is_macro_file(Path::new("SearchAndCenter.catvbs")));
        assert!(is_macro_file(Path::new("SearchAndCenter.CATVBS")));
        assert!(is_macro_file(Path::new("MyMacro.CATScript")));
        assert!(is_macro_file(Path::new("my_macro.catscript")));
        assert!(!is_macro_file(Path::new("recorded.vbs")));
        assert!(!is_macro_file(Path::new("script.py")));
        assert!(!is_macro_file(Path::new("noext")));
    }

    /// 宏头声明是「接口」：参数按声明顺序传，输出按名字写回块。
    #[test]
    fn macro_header_declares_params_and_outputs() {
        let text = "' @param target 目标零件号\n\
                    ' @param length 长度(mm)\n\
                    ' @out 重量 单件重量\n\
                    ' @out 孔数\n\
                    Sub CATMain(target, length)\n\
                    End Sub\n";
        let schema = parse_macro_schema(text);
        assert!(schema.declared);
        let names: Vec<&str> = schema.params.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["target", "length"]);
        assert_eq!(schema.params[1].label, "长度(mm)");
        // 没写说明就用名字顶上，界面上不会是空行
        assert_eq!(schema.outputs[1].label, "孔数");
        assert_eq!(schema.outputs[0].name, "重量");
    }

    /// 没有任何声明的老宏 = 不是「声明过」，前端才不会硬塞参数进去
    /// （多传一个参数 VBScript 会报错，CATIA 弹模态框，调用方永远等不回来）。
    #[test]
    fn macro_without_header_is_not_declared() {
        let schema = parse_macro_schema("Sub CATMain(target)\n  ' 普通注释\nEnd Sub\n");
        assert!(!schema.declared);
        assert!(schema.params.is_empty());
        assert!(schema.outputs.is_empty());
    }

    /// 零参宏（`Sub CATMain()`）靠 `@args 0` 表明「接口已声明、参数就是 0 个」，
    /// 前端据此传空数组；否则会退回老规则塞一个 target，CATIA 直接报参数个数错。
    #[test]
    fn zero_param_macro_is_declared_without_params() {
        let text = "' @args 0\n\
                    ' @out 隐藏数 被隐藏的对象数\n\
                    Sub CATMain()\n\
                    End Sub\n";
        let schema = parse_macro_schema(text);
        assert!(schema.declared);
        assert!(schema.params.is_empty());
        assert_eq!(schema.outputs.len(), 1);
        // 只有 @out 也算声明过：输出声明本身就在说明接口
        let only_out = parse_macro_schema("' @out path 导出路径\nSub CATMain()\nEnd Sub\n");
        assert!(only_out.declared);
    }

    #[test]
    fn macro_header_ignores_near_misses() {
        // `@parameter` 不是 `@param`；重复声明只认第一次；`Remark = 1` 不是注释
        let text = "' @parameter target 不是参数\n\
                    ' @param  a   一\n\
                    ' @param a 重复\n\
                    Remark = 1\n";
        let schema = parse_macro_schema(text);
        assert_eq!(schema.params.len(), 1);
        assert_eq!(schema.params[0].name, "a");
        assert_eq!(schema.params[0].label, "一");
    }

    /// 协议字段不进 outputs，否则条目里会多出 `ok`、`count` 这种块。
    #[test]
    fn protocol_keys_are_not_outputs() {
        let mut report = BTreeMap::new();
        for (key, value) in [
            ("ok", "1"),
            ("count", "3"),
            ("sel", "1"),
            ("ms", "120"),
            ("重量", "1.24"),
            ("孔数", "4"),
        ] {
            report.insert(key.to_string(), value.to_string());
        }
        let outputs = collect_outputs(&report);
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs.get("重量").map(String::as_str), Some("1.24"));
        assert!(!outputs.contains_key("ok"));
    }

    /// 宏用 FSO 写文件默认是 ANSI，中文按 GBK 存 —— 按 UTF-8 死读会整份丢。
    #[test]
    fn report_decoding_falls_back_to_gbk() {
        // "重量=1.24" 的 GBK 字节
        let bytes = [0xD6, 0xD8, 0xC1, 0xBF, b'=', b'1', b'.', b'2', b'4'];
        assert_eq!(decode_text(&bytes), "重量=1.24");
        // UTF-8 带 BOM 也要读得出来
        let with_bom = [b"\xEF\xBB\xBF".as_slice(), "孔数=4".as_bytes()].concat();
        assert_eq!(decode_text(&with_bom), "孔数=4");
    }

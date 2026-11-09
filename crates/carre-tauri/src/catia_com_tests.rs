    use super::*;

    /// 回归：`VT_ARRAY | VT_VARIANT` 的 VARIANT 会由 windows 的 `Drop`
    /// （`VariantClear`）销毁里面的 SAFEARRAY。历史上这里同时挂了一个
    /// `SafeArrayGuard` 手动销毁，同一块堆释放两次 → 进程以 `0xc0000374`
    /// 退出（界面上就是「点一下窗口就没了」，日志里什么都没有）。
    ///
    /// 这个用例只要不把测试进程搞崩，就说明所有权只有一个主人。
    #[test]
    fn variant_array_is_freed_exactly_once() {
        let mut items = vec![var_bstr("Part2"), var_i4(1)];
        let array = var_variant_array(&mut items).expect("装数组失败");
        unsafe {
            let inner = &*array.Anonymous.Anonymous;
            assert_eq!(inner.vt.0, VT_ARRAY.0 | VT_VARIANT.0);
            assert!(!inner.Anonymous.parray.is_null());
        }
        drop(array); // ← 触发 VariantClear → SafeArrayDestroy（只此一次）
        drop(items);
    }

    #[test]
    fn variant_array_with_no_items() {
        let mut items: Vec<VARIANT> = Vec::new();
        let array = var_variant_array(&mut items).expect("空数组应该也能装");
        unsafe {
            let inner = &*array.Anonymous.Anonymous;
            assert_eq!(inner.vt.0, VT_ARRAY.0 | VT_VARIANT.0);
        }
        drop(array);
    }

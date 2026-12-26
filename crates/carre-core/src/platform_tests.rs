use super::*;

#[test]
fn android_scope_matches_the_agreed_mobile_mode() {
    let caps = PlatformCapabilities::for_platform(PlatformKind::Android);
    assert_eq!(caps.platform, PlatformKind::Android);
    assert_eq!(caps.standard_parts, AccessMode::ReadWrite);
    assert!(!caps.standard_parts_readonly());
    assert_eq!(caps.electrical, AccessMode::ReadWrite);
    assert!(caps.electrical_editable());
    assert!(!caps.data_tools, "安卓不提供数据工具");
    assert!(!caps.multi_window, "安卓不提供独立窗口");
    assert!(caps.custom_data_root, "安卓也支持自定义数据根目录");
    assert!(!caps.catia);
    assert!(!caps.python_kb);
    assert!(!caps.native_print);
    assert!(!caps.folder_reveal);
    assert!(!caps.clipboard_image);
    assert!(!caps.image_crop, "安卓不提供标准件图片框选裁剪");
    assert!(!caps.desktop_window);
}

#[test]
fn windows_keeps_the_full_desktop_scope() {
    let caps = PlatformCapabilities::for_platform(PlatformKind::Windows);
    assert_eq!(caps.platform, PlatformKind::Windows);
    assert_eq!(caps.standard_parts, AccessMode::ReadWrite);
    assert_eq!(caps.electrical, AccessMode::ReadWrite);
    assert!(caps.data_tools);
    assert!(caps.multi_window);
    assert!(caps.custom_data_root);
    assert!(caps.catia);
    assert!(caps.python_kb);
    assert!(caps.native_print);
    assert!(caps.folder_reveal);
    assert!(caps.clipboard_image);
    assert!(caps.image_crop);
    assert!(caps.desktop_window);
}

#[test]
fn capabilities_serialize_for_the_frontend() {
    let value = serde_json::to_value(PlatformCapabilities::for_platform(PlatformKind::Android))
        .expect("能力表应能序列化");
    assert_eq!(value["platform"], "android");
    assert_eq!(value["standardParts"], "readWrite");
    assert_eq!(value["electrical"], "readWrite");
    assert_eq!(value["dataTools"], false);
    assert_eq!(value["multiWindow"], false);
    assert_eq!(value["customDataRoot"], true);
    assert_eq!(value["imageCrop"], false);
}

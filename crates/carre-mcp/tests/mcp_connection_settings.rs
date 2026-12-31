use std::time::{SystemTime, UNIX_EPOCH};

use carre_mcp::settings;

fn temp_root(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "autokit-mcp-connection-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn connection_port_and_token_stay_fixed_until_explicitly_regenerated() {
    let root = temp_root("fixed");
    assert!(carre_core::paths::init_with(&root));

    // 第一次启用前还没有 Token，端口已经是默认固定端口
    assert_eq!(settings::configured_port(), settings::DEFAULT_PORT);
    assert_eq!(settings::stored_token(), None);

    let (first_port, first_token) = settings::ensure_connection().unwrap();
    assert_eq!(first_port, settings::DEFAULT_PORT);
    assert_eq!(first_token.len(), 64);

    // 再次读取（模拟重启应用/重新启用服务）必须完全一致
    let (again_port, again_token) = settings::ensure_connection().unwrap();
    assert_eq!(again_port, first_port);
    assert_eq!(again_token, first_token);
    assert_eq!(settings::stored_token().as_deref(), Some(first_token.as_str()));

    // 端口被显式重新生成后保存，Token 保持不变
    let new_port = settings::DEFAULT_PORT + 1;
    settings::save_port(new_port).unwrap();
    assert_eq!(settings::configured_port(), new_port);
    let (after_port, after_token) = settings::ensure_connection().unwrap();
    assert_eq!(after_port, new_port);
    assert_eq!(after_token, first_token);

    // Token 被显式重新生成后保存，端口保持不变
    let new_token = settings::rotate_token().unwrap();
    assert_ne!(new_token, first_token);
    assert_eq!(settings::configured_port(), new_port);
    assert_eq!(settings::stored_token().as_deref(), Some(new_token.as_str()));

    // 切换受控写入开关不能覆盖已经保存的端口和 Token
    settings::set_writes_enabled(true).unwrap();
    assert_eq!(settings::configured_port(), new_port);
    assert_eq!(settings::stored_token().as_deref(), Some(new_token.as_str()));

    let _ = std::fs::remove_dir_all(&root);
}

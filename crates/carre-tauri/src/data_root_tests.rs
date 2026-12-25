use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "autokit-data-root-{tag}-{}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("建测试目录");
    dir
}

#[test]
fn missing_bootstrap_means_default_root() {
    let config_dir = temp_dir("missing");
    assert_eq!(read_config(&config_dir).unwrap(), None);
    assert_eq!(configured_root(&config_dir), None);
    let _ = std::fs::remove_dir_all(&config_dir);
}

#[test]
fn root_round_trips_through_bootstrap_json() {
    let config_dir = temp_dir("roundtrip");
    let root = normalize_temp_root(temp_dir("root"));
    let path = write_root(&config_dir, &root).expect("写配置");
    assert_eq!(path, config_dir.join(BOOTSTRAP_FILE));
    assert_eq!(
        read_config(&config_dir).unwrap().unwrap().data_root,
        Some(root.display().to_string())
    );
    assert_eq!(configured_root(&config_dir), Some(root.clone()));
    let _ = std::fs::remove_dir_all(&config_dir);
    let _ = std::fs::remove_dir_all(&root);
}

fn normalize_temp_root(dir: PathBuf) -> PathBuf {
    // validate_root 会创建写探针；测试里直接用它返回的路径，保持行为一致。
    validate_root(&dir.display().to_string()).expect("校验测试根目录")
}

#[test]
fn broken_bootstrap_is_reported_and_treated_as_unconfigured() {
    let config_dir = temp_dir("broken");
    std::fs::write(config_dir.join(BOOTSTRAP_FILE), "{not json").unwrap();
    assert!(read_config(&config_dir).is_err());
    assert_eq!(configured_root(&config_dir), None);
    let _ = std::fs::remove_dir_all(&config_dir);
}

#[test]
fn relative_or_file_roots_are_rejected() {
    assert!(validate_root("").is_err());
    assert!(validate_root("relative/path").is_err());
    let dir = temp_dir("file-root");
    let file = dir.join("not-a-dir.txt");
    std::fs::write(&file, "x").unwrap();
    assert!(validate_root(&file.display().to_string()).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn validate_root_creates_missing_directory_and_write_probe() {
    let base = temp_dir("create");
    let root = base.join("new-root");
    assert!(!root.exists());
    let got = validate_root(&root.display().to_string()).expect("应创建并校验");
    assert_eq!(got, root);
    assert!(root.is_dir());
    assert!(root.join(".autokit-write-test").is_file());
    let _ = std::fs::remove_dir_all(&base);
}

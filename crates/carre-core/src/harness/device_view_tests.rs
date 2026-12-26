//! 器件引脚绑定的批量读取测试。

use super::*;
use crate::harness::{NodeKind, Pin, PinState, PinSet};
use std::collections::BTreeMap;
use std::path::PathBuf;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let stamp = format!(
            "{}-{}",
            tag,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let path = std::env::temp_dir().join(format!("carre-device-view-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn connector(id: &str, code: &str) -> Connector {
    Connector {
        id: id.to_string(),
        code: code.to_string(),
        cavities: 2,
        ..Connector::default()
    }
}

fn pin(no: &str, device: &str, port: &str, signal: &str, kind: &str) -> Pin {
    Pin {
        no: no.to_string(),
        state: PinState::Used.as_str().to_string(),
        signal: signal.to_string(),
        kind: kind.to_string(),
        device_id: device.to_string(),
        device_port: port.to_string(),
        ..Pin::default()
    }
}

fn pin_set(connector: &str, pins: Vec<Pin>) -> PinSet {
    let mut configs = BTreeMap::new();
    configs.insert(PinSet::DEFAULT_CONFIG.to_string(), pins);
    PinSet {
        connector: connector.to_string(),
        configs,
    }
}

#[test]
fn device_bindings_many_reads_each_connector_once_and_splits_by_device() {
    let dir = TempDir::new("bindings");
    let mut harness = Harness::new("h-0001", "HX-0101");
    harness.path = Some(dir.0.clone());
    harness.connectors = vec![connector("c-0001", "C01"), connector("c-0002", "C02")];
    harness.nodes.push(Node {
        id: "n-0001".to_string(),
        kind: NodeKind::Connector.as_str().to_string(),
        connector: String::new(),
        name: "并接点1".to_string(),
        remark: String::new(),
        coord: String::new(),
    });
    harness
        .save_pins(&pin_set(
            "c-0001",
            vec![
                pin("1", "d-1", "1", "KL30", "电源"),
                pin("2", "d-2", "2", "SIG", ""),
                pin("3", "", "", "SPARE", ""),
            ],
        ))
        .expect("存 c-0001 孔位");
    harness
        .save_pins(&pin_set(
            "c-0002",
            vec![pin("1", "d-2", "1", "GND", "接地")],
        ))
        .expect("存 c-0002 孔位");
    harness
        .save_wires(&[
            Wire {
                id: "w-0001".to_string(),
                no: "W1".to_string(),
                from_connector: "c-0001".to_string(),
                from_pin: "1".to_string(),
                to_connector: "c-0002".to_string(),
                to_pin: "1".to_string(),
                wire: Some(75),
                color: "红".to_string(),
                ..Wire::default()
            },
            Wire {
                id: "w-0002".to_string(),
                no: "W2".to_string(),
                from_connector: "c-0001".to_string(),
                from_pin: "2".to_string(),
                from_node: "n-0001".to_string(),
                to_node: "n-0001".to_string(),
                wire: Some(50),
                color: "白".to_string(),
                ..Wire::default()
            },
        ])
        .expect("存导线");
    let harnesses = vec![harness];

    let all = device_bindings_many(
        &harnesses,
        &[" d-1 ".to_string(), "d-2".to_string(), "d-missing".to_string()],
    );
    assert!(!all.contains_key("d-missing"), "没有绑定的器件不生成空列表");

    let first = &all["d-1"];
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].port, "1");
    assert_eq!(first[0].harness_code, "HX-0101");
    assert_eq!(first[0].connector_code, "C01");
    assert_eq!(first[0].pin, "1");
    assert_eq!(first[0].signal, "KL30");
    assert_eq!(first[0].wire_no, "W1");
    assert_eq!(first[0].wire_gauge, Some(75));
    assert_eq!(first[0].peer, "C02 · 孔 1");

    let second = &all["d-2"];
    assert_eq!(second.len(), 2, "两个接插件上的端口都要收进来");
    assert_eq!(
        second
            .iter()
            .map(|item| (item.port.as_str(), item.connector_code.as_str(), item.peer.as_str()))
            .collect::<Vec<_>>(),
        vec![("1", "C02", "C01 · 孔 1"), ("2", "C01", "并接点 并接点1")]
    );
    assert_eq!(second[0].wire_gauge, Some(75));
    assert_eq!(second[1].wire_gauge, Some(50));
}

#[test]
fn device_bindings_handles_empty_inputs() {
    let harnesses = vec![Harness::new("h-0001", "HX-0101")];
    assert!(device_bindings(&harnesses, "  ").is_empty());
    assert!(device_bindings_many(&harnesses, &[]).is_empty());
    assert!(device_bindings_many(&harnesses, &["d-1".to_string()]).is_empty());
}
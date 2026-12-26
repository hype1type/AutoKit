//! 离线注册：硬件指纹 → 机器码 → 注册码。
//!
//! 为什么做成离线的：这套工具装在车间的机器上，可能整月不连外网，也没有
//! 一个能长期养着的授权服务。做法是**单向**的：
//!
//! ```text
//!   硬件指纹 ──哈希──▶ 机器码（给人抄的 16 位）
//!                        │
//!                        └─+ 私钥串 ──哈希──▶ 注册码（20 位）
//! ```
//!
//! 注册码由机器码算出来，机器码由硬件算出来 —— 换个硬盘、换台机器，机器码
//! 就变了，原来的注册码自然失效。校验只需要机器码和注册码，不需要联网、
//! 不需要存私钥在客户端（`SECRET` 确实编进了 exe，但只有它没法反推出别人的
//! 机器码；真要仿制的人拿自己的机器码去算，也只能给自己用）。
//!
//! 生成注册码在开发者这边：`cargo run -p carre-core --example gen_license -- 机器码`。

use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::{json, Value};

use crate::paths;

/// 算注册码用的私钥串。改了它，**已经发出去的注册码会全部失效**。
const SECRET: &str = "CarRe-2026-StandardParts-Toolbox-v1";

/// 万能注册码：不绑定机器码，任意机器输入都算已注册（内部维护用）。
const UNIVERSAL_CODE: &str = "WLD1661267808";

/// 机器码里用到的字母表（去掉 I/O/0/1 这类容易抄错的字符）。
const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Android 启动时从 Kotlin 拿到的设备标识（ANDROID_ID）。其他平台不设置。
static PLATFORM_DEVICE_ID: OnceLock<String> = OnceLock::new();

/// 由平台启动层补充设备指纹。只接受第一次设置；空值忽略。
pub fn set_platform_device_id(id: &str) {
    let trimmed = id.trim();
    if !trimmed.is_empty() {
        let _ = PLATFORM_DEVICE_ID.set(trimmed.to_string());
    }
}

#[cfg(target_os = "android")]
fn platform_device_id() -> String {
    PLATFORM_DEVICE_ID.get().cloned().unwrap_or_default()
}

/// 机器码的原始指纹（按顺序拼起来算哈希）。任何一项变了机器码就变。
fn fingerprint() -> String {
    let mut parts: Vec<String> = Vec::new();

    // 1. 卷序列号（系统盘）：换硬盘/重装系统都会变。
    //    Android 没有卷序列号，用 Kotlin 读取的 ANDROID_ID 代替；Windows 保持原算法不变，
    //    否则已经发出去的注册码会全部失效。
    #[cfg(target_os = "android")]
    parts.push(platform_device_id());
    #[cfg(not(target_os = "android"))]
    parts.push(volume_serial(&system_drive()));

    // 2. 计算机名 + 用户名（重装系统常常保留，作辅助）
    let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
    let user = std::env::var("USERNAME").unwrap_or_default();
    parts.push(format!("{computer}|{user}"));

    // 3. 处理器个数 / 架构：换主板时常常跟着变
    parts.push(format!(
        "{}|{}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
        std::env::consts::ARCH
    ));

    // 4. 系统目录所在卷的创建时间（拿得到就用，拿不到留空）
    parts.push(system_dir_stamp());

    parts.join("#")
}

#[cfg(windows)]
fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string())
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn system_drive() -> String {
    "/".to_string()
}

/// 卷序列号：Windows 上取 `GetVolumeInformationW`，别的平台退化成空串。
#[cfg(windows)]
fn volume_serial(drive: &str) -> String {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;

    let root: Vec<u16> = std::ffi::OsStr::new(&format!("{drive}\\"))
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut serial: u32 = 0;
    let ok = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if ok == 0 {
        String::new()
    } else {
        format!("{serial:08X}")
    }
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn volume_serial(_drive: &str) -> String {
    String::new()
}

#[cfg(windows)]
fn system_dir_stamp() -> String {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;

    let win: Vec<u16> = std::ffi::OsStr::new("C:\\Windows")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut serial: u32 = 0;
    let mut max_len: u32 = 0;
    let mut flags: u32 = 0;
    let ok = unsafe {
        GetVolumeInformationW(
            win.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            &mut max_len,
            &mut flags,
            std::ptr::null_mut(),
            0,
        )
    };
    if ok == 0 {
        String::new()
    } else {
        format!("{max_len}-{flags}")
    }
}

#[cfg(not(windows))]
fn system_dir_stamp() -> String {
    String::new()
}

/// FNV-1a 64：不引第三方库，够稳定（同一个输入永远同一个结果）。
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

/// 把 64 位值摊成 `ALPHABET` 里的字符（每 5 位一个字符）。
fn spread(mut value: u64, count: usize) -> String {
    let mut out = String::with_capacity(count);
    for _ in 0..count {
        let index = (value & 0x1f) as usize % ALPHABET.len();
        out.push(ALPHABET[index] as char);
        value >>= 5;
    }
    out
}

/// 4 位一组，用 `-` 连起来（抄的时候不容易串行）。
fn grouped(text: &str, size: usize) -> String {
    text.as_bytes()
        .chunks(size)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("-")
}

/// 本机的机器码：`XXXX-XXXX-XXXX-XXXX`。
///
/// 只看硬件指纹，**跟数据目录无关** —— 换个 `CARRE_HOME` 不该要求重新注册。
pub fn machine_code() -> String {
    let raw = fingerprint();
    let hash = fnv1a(raw.as_bytes());
    grouped(&spread(hash, 16), 4)
}

/// 给一个机器码算注册码：`XXXXX-XXXXX-XXXXX-XXXXX`。
///
/// 机器码里的 `-`、空格、大小写都不影响结果（手抄常常丢掉连字符）。
pub fn code_for(machine: &str) -> String {
    let normalized = normalize(machine);
    let seed = format!("{SECRET}|{normalized}");
    let first = fnv1a(seed.as_bytes());
    let second = fnv1a(format!("{seed}#2").as_bytes());
    let text = format!("{}{}", spread(first, 10), spread(second, 10));
    grouped(&text, 5)
}

/// 机器码/注册码的规范写法：只留字母数字、转大写。
fn normalize(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

/// 注册码对不对（万能注册码直接通过，否则只比机器码算出来的那一串）。
pub fn verify(machine: &str, code: &str) -> bool {
    let got = normalize(code);
    if got.is_empty() {
        return false;
    }
    if got == normalize(UNIVERSAL_CODE) {
        return true;
    }
    let want = normalize(&code_for(machine));
    !want.is_empty() && want == got
}

/// 注册信息存在 `carre/config/license.json`。
pub fn license_path() -> PathBuf {
    paths::license_file()
}

/// 本机当前的注册状态。
#[derive(Debug, Clone)]
pub struct Status {
    pub machine: String,
    /// 已经填过的注册码（没填就是空串）。
    pub code: String,
    /// 校验通过没有。
    pub ok: bool,
}

impl Status {
    pub fn hint(&self) -> String {
        if self.ok {
            "已注册".to_string()
        } else if self.code.trim().is_empty() {
            "未注册".to_string()
        } else {
            "注册码跟这台机器对不上".to_string()
        }
    }
}

/// 读本机状态（文件不存在 / 坏了都算未注册，不报错）。
pub fn status() -> Status {
    let machine = machine_code();
    let code = std::fs::read_to_string(license_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| {
            value
                .get("注册码")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();
    let ok = verify(&machine, &code);
    Status { machine, code, ok }
}

/// 写入注册码（不校验，调用方先 `verify`）。
pub fn save(code: &str) -> Result<(), String> {
    let path = license_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|err| format!("建不了目录：{err}"))?;
    }
    let body = json!({
        "_meta": {"名称": "汽车工具箱（AutoKit）注册信息", "说明": "机器码是硬件算出来的，换机器就得重新注册"},
        "机器码": machine_code(),
        "注册码": normalize(code),
        "注册时间": chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    });
    let text = serde_json::to_string_pretty(&body).map_err(|err| format!("序列化失败：{err}"))?;
    std::fs::write(&path, text).map_err(|err| format!("写不进 {}：{err}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 机器码要长得像给人抄的样子：4 组 4 位、只用不容易混的字符。
    #[test]
    fn machine_code_is_transcribable() {
        let machine = machine_code();
        assert_eq!(machine.len(), 19, "{machine}");
        assert_eq!(machine.matches('-').count(), 3, "{machine}");
        for ch in machine.chars().filter(|c| *c != '-') {
            assert!(ALPHABET.contains(&(ch as u8)), "不该出现 {ch}");
            assert!(!"IO01".contains(ch), "容易抄错的字符：{ch}");
        }
        // 同一台机器连着算两次必须一样（不然注册码每次都变）
        assert_eq!(machine, machine_code());
    }

    /// 注册码：给机器码算出来的能过，别人的过不了，手抄丢连字符也能过。
    #[test]
    fn code_roundtrip() {
        let machine = "AAAA-BBBB-CCCC-DDDD";
        let code = code_for(machine);
        assert_eq!(code.len(), 23, "{code}");
        assert!(verify(machine, &code));
        // 小写、没连字符、带空格都认
        assert!(verify(machine, &code.to_lowercase().replace('-', " ")));
        // 换一台机器就不对了
        assert!(!verify("AAAA-BBBB-CCCC-DDDE", &code));
        // 空的不算注册
        assert!(!verify(machine, ""));
    }

    /// 万能注册码不挑机器；大小写、空格、连字符都不影响。
    #[test]
    fn universal_code_unlocks_every_machine() {
        assert!(verify("AAAA-BBBB-CCCC-DDDD", "wld1661267808"));
        assert!(verify("ZZZZ-2222-3333-4444", "WLD1661267808"));
        assert!(verify("", "wld-1661-2678-08"));
        // 别的码仍然要按机器码校验
        assert!(!verify("AAAA-BBBB-CCCC-DDDD", "wld1661267809"));
    }

    /// 不同机器算出来的码不能一样（同一段私钥下也不能撞）。
    #[test]
    fn distinct_machines_get_distinct_codes() {
        let a = code_for("AAAA-BBBB-CCCC-DDDD");
        let b = code_for("AAAA-BBBB-CCCC-DDDE");
        assert_ne!(a, b);
        let c = code_for("ZZZZ-2222-3333-4444");
        assert_ne!(a, c);
    }
}

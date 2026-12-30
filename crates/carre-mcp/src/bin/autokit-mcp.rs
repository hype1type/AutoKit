//! AutoKit MCP 独立进程（Windows / 桌面 stdio；默认只读，可开启受控写入）。
//!
//! 用法：
//!   autokit-mcp [--data-root <DIR>]
//!   autokit-mcp --doctor [--data-root <DIR>]
//!   autokit-mcp --version
//!
//! stdout 在默认模式下只输出 JSON-RPC（每行一条），日志/诊断走 stderr 或 --doctor 的 stdout。

use std::io::{self, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use carre_core::platform::PlatformCapabilities;
use carre_mcp::service::ServiceError;
use carre_mcp::{serve_stdio, workspace, Service, SERVER_NAME, SERVER_VERSION};

struct Cli {
    data_root: Option<PathBuf>,
    doctor: bool,
    version: bool,
    help: bool,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Cli, String> {
    let mut cli = Cli {
        data_root: None,
        doctor: false,
        version: false,
        help: false,
    };
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--data-root" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--data-root 后面需要一个目录路径".to_string())?;
                if value.trim().is_empty() {
                    return Err("--data-root 不能为空".to_string());
                }
                cli.data_root = Some(PathBuf::from(value));
            }
            "--doctor" => cli.doctor = true,
            "--version" | "-V" => cli.version = true,
            "--help" | "-h" => cli.help = true,
            other if other.starts_with("--data-root=") => {
                let value = other.trim_start_matches("--data-root=");
                if value.trim().is_empty() {
                    return Err("--data-root 不能为空".to_string());
                }
                cli.data_root = Some(PathBuf::from(value));
            }
            other => return Err(format!("未知参数：{other}")),
        }
    }
    Ok(cli)
}

fn print_help() {
    println!(
        "{SERVER_NAME} {SERVER_VERSION} — AutoKit 汽车工具箱 MCP 服务\n\n\
         USAGE:\n  autokit-mcp [--data-root <DIR>]\n  autokit-mcp --doctor [--data-root <DIR>]\n\n\
         OPTIONS:\n  --data-root <DIR>  指定 AutoKit 数据根（未传则读 bootstrap.json / CARRE_HOME）\n  --doctor           输出诊断 JSON（不启动 MCP）\n  --version, -V      显示版本\n  --help, -h         显示本帮助\n\n\
         默认以 MCP stdio 模式运行：stdout 仅输出 JSON-RPC 行，诊断日志走 stderr。"
    );
}

fn doctor_json(service: &Service, explicit: Option<&PathBuf>, bootstrap: &Option<PathBuf>) -> serde_json::Value {
    let mut info = service.server_info();
    let db_check = carre_core::db::check_ready_readonly();
    info["ok"] = serde_json::Value::Bool(db_check.is_ok());
    info["bootstrapFile"] = bootstrap
        .as_ref()
        .map(|path| serde_json::Value::String(path.display().to_string()))
        .unwrap_or(serde_json::Value::Null);
    info["explicitDataRoot"] = explicit
        .as_ref()
        .map(|path| serde_json::Value::String(path.display().to_string()))
        .unwrap_or(serde_json::Value::Null);
    info["dbFile"] = serde_json::Value::String(carre_core::db::db_file().display().to_string());
    if let Some(err) = db_check.err() {
        info["database"]["message"] = serde_json::Value::String(err);
    }
    info
}

fn main() -> ExitCode {
    let cli = match parse_args(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("autokit-mcp: {err}");
            return ExitCode::from(2);
        }
    };
    if cli.help {
        print_help();
        return ExitCode::SUCCESS;
    }
    if cli.version {
        println!("{SERVER_NAME} {SERVER_VERSION}");
        return ExitCode::SUCCESS;
    }
    let (applied_root, bootstrap) = match workspace::resolve_and_apply(cli.data_root.as_deref()) {
        Ok(result) => result,
        Err(err) => {
            eprintln!("autokit-mcp: {err}");
            return ExitCode::from(2);
        }
    };
    let service = Service::new(PlatformCapabilities::current());
    if cli.doctor {
        let value = doctor_json(&service, applied_root.as_ref(), &bootstrap);
        println!(
            "{}",
            serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
        );
        return if value["ok"].as_bool() == Some(true) {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }
    let write_enabled = service.writes_enabled();
    eprintln!(
        "{SERVER_NAME} {SERVER_VERSION} ready (platform={:?}, dataRoot={}, readOnly={})",
        PlatformCapabilities::current().platform,
        carre_core::paths::base_dir().display(),
        !write_enabled
    );
    if let Err(err) = carre_core::db::check_ready_readonly() {
        eprintln!("autokit-mcp: 数据尚未就绪（工具调用会返回 DATA_NOT_READY）：{err}");
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let mut writer = BufWriter::new(stdout.lock());
    match serve_stdio(&service, reader, &mut writer) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(io::stderr(), "autokit-mcp: stdio 读写失败：{err}");
            ExitCode::from(1)
        }
    }
}

#[allow(dead_code)]
fn _service_error_is_send(_: ServiceError) {}

//! Android 薄桥：权限、目录选择和设备标识。
//!
//! Kotlin 端只做系统 API 的薄封装（`AutokitPlugin.kt`），业务仍全部在 Rust/core。
//! 桌面端注册同一个 Tauri 插件但什么都不做，相关命令只会在 Android 界面被调用。

#[cfg(target_os = "android")]
use serde::Deserialize;

#[cfg(target_os = "android")]
pub struct AndroidBridge<R: tauri::Runtime>(tauri::plugin::PluginHandle<R>);

/// 注册 Android 本地插件；桌面端为空实现。
pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("autokit")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle = _api
                    .register_android_plugin("com.carre.toolbox", "AutokitPlugin")
                    .map_err(|e| format!("注册 Android 本地插件失败：{e}"))?;
                _app.manage(AndroidBridge(handle));
            }
            Ok(())
        })
        .build()
}

#[cfg(target_os = "android")]
fn bridge<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<&AndroidBridge<R>, String> {
    use tauri::Manager;
    app.try_state::<AndroidBridge<R>>()
        .map(|state| state.inner())
        .ok_or_else(|| "Android 本地插件尚未初始化".to_string())
}

/// Android 17+ 本地网络权限是否已授予。更低版本或非 Android 端不需要该权限，返回 `true`。
#[cfg(target_os = "android")]
pub async fn local_network_granted<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Response {
        granted: bool,
    }
    let res: Response = bridge(app)?
        .0
        .run_mobile_plugin_async("localNetworkGranted", ())
        .await
        .map_err(|e| e.to_string())?;
    Ok(res.granted)
}

/// 弹出系统授权框申请本地网络权限（Android 17+ 的 `ACCESS_LOCAL_NETWORK`），返回最终是否已授权。
#[cfg(target_os = "android")]
pub async fn request_local_network<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Response {
        granted: bool,
    }
    let res: Response = bridge(app)?
        .0
        .run_mobile_plugin_async("requestLocalNetworkAccess", ())
        .await
        .map_err(|e| e.to_string())?;
    Ok(res.granted)
}

/// 是否已授予“所有文件访问权限”（Android 11+）。
#[cfg(target_os = "android")]
pub async fn all_files_granted<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Response {
        granted: bool,
    }
    let res: Response = bridge(app)?
        .0
        .run_mobile_plugin_async("allFilesAccessGranted", ())
        .await
        .map_err(|e| e.to_string())?;
    Ok(res.granted)
}

/// 打开系统“所有文件访问权限”页面。用户授权并返回后，再次调用查询即可。
#[cfg(target_os = "android")]
pub async fn request_all_files<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), String> {
    let _: serde_json::Value = bridge(app)?
        .0
        .run_mobile_plugin_async("requestAllFilesAccess", ())
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 调起安卓端实时扫码页（CameraX 预览 + 逐帧解二维码），识别成功返回地址文本；
/// 用户取消或未识别返回 `None`。
#[cfg(target_os = "android")]
pub async fn live_scan_qr<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        text: Option<String>,
    }
    let res: Response = bridge(app)?
        .0
        .run_mobile_plugin_async("scanQrLive", ())
        .await
        .map_err(|e| e.to_string())?;
    Ok(res.text.filter(|t| !t.trim().is_empty()))
}

/// 调起系统目录选择器并返回真实文件系统路径；用户取消返回 `None`。
#[cfg(target_os = "android")]
pub async fn pick_directory<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        path: Option<String>,
    }
    let res: Response = bridge(app)?
        .0
        .run_mobile_plugin_async("pickDirectory", ())
        .await
        .map_err(|e| e.to_string())?;
    Ok(res.path)
}

/// 把系统选择器返回的 `content://` 文件复制到应用私有目录，返回可交给 `std::fs` 的真实路径。
#[cfg(target_os = "android")]
pub async fn stage_content_uri<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    uri: &str,
) -> Result<String, String> {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize)]
    struct Request<'a> {
        uri: &'a str,
    }
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        path: Option<String>,
    }
    let res: Response = bridge(app)?
        .0
        .run_mobile_plugin_async("stageContentUri", Request { uri })
        .await
        .map_err(|e| e.to_string())?;
    res.path
        .filter(|path| !path.trim().is_empty())
        .ok_or_else(|| "没有拿到导入后的文件路径".to_string())
}

/// 把字节写到 Android SAF 返回的 `content://` 文档 URI。
///
/// Kotlin 侧从临时文件流式复制到 `ContentResolver` 输出流，避免把大段 base64
/// 再经一次移动桥 JSON 传过去；临时文件放在应用 cacheDir，结束后立刻删除。
#[cfg(target_os = "android")]
pub async fn write_content_uri<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    uri: &str,
    bytes: &[u8],
) -> Result<usize, String> {
    use serde::{Deserialize, Serialize};
    use tauri::Manager;

    #[derive(Serialize)]
    struct Request<'a> {
        uri: &'a str,
        path: String,
    }
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        bytes: Option<usize>,
    }

    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("取不到缓存目录：{e}"))?;
    std::fs::create_dir_all(&cache).map_err(|e| format!("建缓存目录失败：{e}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = cache.join(format!("carre-export-{}-{stamp}.tmp", std::process::id()));
    std::fs::write(&temp, bytes).map_err(|e| format!("写导出临时文件失败：{e}"))?;
    let path = temp.to_string_lossy().to_string();
    let result: Result<Response, String> = bridge(app)?
        .0
        .run_mobile_plugin_async("copyFileToUri", Request { uri, path })
        .await
        .map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&temp);
    let res = result?;
    Ok(res.bytes.unwrap_or(bytes.len()))
}

/// 读取 Kotlin 在启动初期写入的应用私有设备标识，用于 Android 机器码。
#[cfg(target_os = "android")]
pub fn read_device_id<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().ok()?;
    let text = std::fs::read_to_string(dir.join("autokit-device-id")).ok()?;
    let trimmed = text.trim().to_string();
    (!trimmed.is_empty()).then_some(trimmed)
}

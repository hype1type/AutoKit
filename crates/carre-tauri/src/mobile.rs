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

/// 读取 Kotlin 在启动初期写入的应用私有设备标识，用于 Android 机器码。
#[cfg(target_os = "android")]
pub fn read_device_id<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().ok()?;
    let text = std::fs::read_to_string(dir.join("autokit-device-id")).ok()?;
    let trimmed = text.trim().to_string();
    (!trimmed.is_empty()).then_some(trimmed)
}

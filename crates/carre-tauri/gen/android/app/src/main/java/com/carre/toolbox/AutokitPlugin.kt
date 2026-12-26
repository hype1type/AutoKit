package com.carre.toolbox

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.DocumentsContract
import android.provider.Settings
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONObject
import java.io.File

/**
 * 汽车工具箱（AutoKit）Android 薄桥：
 * - 所有文件访问权限查询 / 申请（Android 11+ MANAGE_EXTERNAL_STORAGE）
 * - 系统目录选择器，把 SAF tree URI 还原成真实文件系统路径（core 继续用 std::fs）
 *
 * 业务规则不在这里实现。
 */
@TauriPlugin
class AutokitPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun allFilesAccessGranted(invoke: Invoke) {
    invoke.resolve(JSObject().put("granted", Environment.isExternalStorageManager()))
  }

  @Command
  fun requestAllFilesAccess(invoke: Invoke) {
    try {
      val intent = Intent(
        Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
        Uri.parse("package:${activity.packageName}")
      )
      activity.startActivity(intent)
      invoke.resolve(JSObject().put("opened", true))
    } catch (ex: Exception) {
      try {
        activity.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        invoke.resolve(JSObject().put("opened", true))
      } catch (fallback: Exception) {
        invoke.reject(fallback.message ?: "打不开所有文件访问权限设置")
      }
    }
  }

  @Command
  fun pickDirectory(invoke: Invoke) {
    if (!Environment.isExternalStorageManager()) {
      invoke.reject("请先允许汽车工具箱访问所有文件，再选择数据根目录")
      return
    }
    try {
      val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
        addFlags(
          Intent.FLAG_GRANT_READ_URI_PERMISSION or
            Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
            Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
        )
      }
      startActivityForResult(invoke, intent, "directoryPickerResult")
    } catch (ex: Exception) {
      invoke.reject(ex.message ?: "打不开系统目录选择器")
    }
  }

  @ActivityCallback
  fun directoryPickerResult(invoke: Invoke, result: ActivityResult) {
    if (result.resultCode != Activity.RESULT_OK) {
      invoke.resolve(cancelled())
      return
    }
    val uri = result.data?.data
    if (uri == null) {
      invoke.resolve(cancelled())
      return
    }
    try {
      activity.contentResolver.takePersistableUriPermission(
        uri,
        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
      )
    } catch (_: Exception) {
      // 某些文件管理器不支持持久化授权；是否可写由 Rust 的 validate_root 实测。
    }
    val path = resolveTreeUri(uri)
    if (path == null) {
      invoke.reject("只能选择设备内部存储或存储卡上的目录（无法把该位置转换成真实路径）")
      return
    }
    invoke.resolve(JSObject().put("path", path))
  }

  private fun cancelled(): JSObject {
    val result = JSObject()
    result.put("path", JSONObject.NULL)
    return result
  }

  /** 把 DocumentsUI 返回的树 URI 还原成 /storage/... 真实路径；不支持的卷返回 null。 */
  private fun resolveTreeUri(uri: Uri): String? {
    val docId = try {
      DocumentsContract.getTreeDocumentId(uri)
    } catch (_: Exception) {
      return null
    }
    val volumeId = docId.substringBefore(':', "").lowercase()
    val relative = docId.substringAfter(':', "")
    val base = if (volumeId.isEmpty() || volumeId == "primary") {
      Environment.getExternalStorageDirectory().absolutePath
    } else {
      val sm = activity.getSystemService(Context.STORAGE_SERVICE) as? StorageManager ?: return null
      sm.storageVolumes
        .firstOrNull { it.uuid?.equals(volumeId, ignoreCase = true) == true }
        ?.directory?.absolutePath
    } ?: return null

    return try {
      val baseFile = File(base).canonicalFile
      val target = if (relative.isEmpty()) baseFile else File(baseFile, relative).canonicalFile
      val basePath = baseFile.path.trimEnd(File.separatorChar)
      if (target.path != basePath && !target.path.startsWith(basePath + File.separatorChar)) {
        null
      } else {
        target.path
      }
    } catch (_: Exception) {
      null
    }
  }
}

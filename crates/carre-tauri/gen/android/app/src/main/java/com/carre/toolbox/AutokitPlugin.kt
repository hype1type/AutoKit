package com.carre.toolbox

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.provider.Settings
import androidx.activity.result.ActivityResult
import androidx.core.content.ContextCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/**
 * 汽车工具箱（AutoKit）Android 薄桥：
 * - 所有文件访问权限查询 / 申请（Android 11+ MANAGE_EXTERNAL_STORAGE）
 * - 本地网络权限查询 / 申请（Android 17+ ACCESS_LOCAL_NETWORK，局域网双端同步必需）
 * - 系统目录选择器，把 SAF tree URI 还原成真实文件系统路径（core 继续用 std::fs）
 *
 * 业务规则不在这里实现。
 */
@TauriPlugin(
  permissions = [
    Permission(
      strings = ["android.permission.ACCESS_LOCAL_NETWORK"],
      alias = "localNetwork"
    )
  ]
)
class AutokitPlugin(private val activity: Activity) : Plugin(activity) {
  companion object {
    private const val LOCAL_NETWORK_PERMISSION = "android.permission.ACCESS_LOCAL_NETWORK"
    private const val LOCAL_NETWORK_MIN_SDK = 37
  }

  private fun localNetworkGranted(): Boolean {
    if (Build.VERSION.SDK_INT < LOCAL_NETWORK_MIN_SDK) return true
    return ContextCompat.checkSelfPermission(activity, LOCAL_NETWORK_PERMISSION) ==
      PackageManager.PERMISSION_GRANTED
  }

  @Command
  fun localNetworkGranted(invoke: Invoke) {
    invoke.resolve(JSObject().put("granted", localNetworkGranted()))
  }

  @Command
  fun requestLocalNetworkAccess(invoke: Invoke) {
    if (localNetworkGranted()) {
      invoke.resolve(JSObject().put("granted", true))
      return
    }
    try {
      requestPermissionForAlias("localNetwork", invoke, "localNetworkPermissionResult")
    } catch (ex: Exception) {
      invoke.reject(ex.message ?: "申请本地网络权限失败")
    }
  }

  @PermissionCallback
  fun localNetworkPermissionResult(invoke: Invoke) {
    invoke.resolve(JSObject().put("granted", localNetworkGranted()))
  }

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

  /**
   * 调起页面内实时扫码页（CameraX 预览 + 逐帧识别二维码），识别成功立即返回地址文本。
   * 取消或未识别时返回 `{ text: null }`。
   */
  @Command
  fun scanQrLive(invoke: Invoke) {
    try {
      val intent = Intent(activity, QrScanActivity::class.java)
      startActivityForResult(invoke, intent, "qrScanResult")
    } catch (ex: Exception) {
      invoke.reject(ex.message ?: "打开扫码页面失败")
    }
  }

  @ActivityCallback
  fun qrScanResult(invoke: Invoke, result: ActivityResult) {
    val text = if (result.resultCode == Activity.RESULT_OK) {
      result.data?.getStringExtra(QrScanActivity.EXTRA_RESULT_TEXT)
    } else {
      null
    }
    val out = JSObject()
    if (text.isNullOrBlank()) {
      out.put("text", JSONObject.NULL)
    } else {
      out.put("text", text)
    }
    invoke.resolve(out)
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

  /**
   * 把 Rust 侧准备好的临时文件写到系统「另存为」返回的 content:// URI。
   *
   * Android 的 SAF 只给 content URI（形如 content://com.android.externalstorage.documents/...），
   * 它不能当普通文件路径交给 std::fs::write；必须由 ContentResolver 打开输出流。
   */
  @Command
  fun copyFileToUri(invoke: Invoke) {
    try {
      val args = invoke.getArgs()
      val uriText = args.optString("uri", "")
      val sourcePath = args.optString("path", "")
      if (uriText.isEmpty() || sourcePath.isEmpty()) {
        invoke.reject("缺少目标 URI 或临时文件路径")
        return
      }
      val source = File(sourcePath)
      if (!source.exists()) {
        invoke.reject("导出临时文件不存在")
        return
      }
      val resolver = activity.contentResolver
      val uri = Uri.parse(uriText)
      // "wt" 会截断旧内容；个别文档提供方不认 "wt"，退回默认 "w" 再试一次。
      val out = try {
        resolver.openOutputStream(uri, "wt")
      } catch (_: Exception) {
        null
      } ?: resolver.openOutputStream(uri)
        ?: throw IllegalStateException("打不开导出位置")
      out.use { stream ->
        source.inputStream().use { input -> input.copyTo(stream) }
        stream.flush()
      }
      val result = JSObject()
      result.put("bytes", source.length())
      invoke.resolve(result)
    } catch (ex: Exception) {
      invoke.reject(ex.message ?: "写入导出位置失败")
    }
  }

  /**
   * 把系统文件选择器返回的 content:// URI 复制到应用私有目录，返回真实文件路径。
   *
   * Android 的 ACTION_GET_CONTENT 只给 content URI，std::fs 与 PDF 渲染库都打不开它；
   * Rust 侧无法直接读 ContentResolver，所以在这里落一份稳定副本。按 URI 短哈希分目录、
   * 保留原文件名：同一份文件重复打开会覆盖同一路径（历史记录和页码偏移可复用），
   * 界面和历史里显示的也仍是原始文件名。
   */
  @Command
  fun stageContentUri(invoke: Invoke) {
    try {
      val uriText = invoke.getArgs().optString("uri", "")
      if (uriText.isEmpty()) {
        invoke.reject("缺少文件 URI")
        return
      }
      val uri = Uri.parse(uriText)
      val displayName = queryDisplayName(uri) ?: uri.lastPathSegment ?: "document.pdf"
      val root = File(activity.filesDir, "imported-files")
      val hash = shortHash(uriText)
      val dir = File(root, hash)
      if (!dir.exists() && !dir.mkdirs()) {
        invoke.reject("建不了导入缓存目录")
        return
      }
      val target = File(dir, safeFileName(displayName))
      // 先写同目录临时文件再改名：复制中途失败或空文件不会把上一次成功导入的副本毁掉。
      val temp = File.createTempFile("staging-", ".tmp", dir)
      try {
        val input = activity.contentResolver.openInputStream(uri)
        if (input == null) {
          invoke.reject("打不开所选文件")
          return
        }
        input.use { source ->
          temp.outputStream().use { sink -> source.copyTo(sink) }
        }
        if (temp.length() == 0L) {
          invoke.reject("所选文件是空文件")
          return
        }
        if (!temp.renameTo(target)) {
          // 个别文件系统不允许 rename 覆盖已存在文件，退一步删除旧副本再改名。
          if (target.exists() && !target.delete()) {
            invoke.reject("更新导入缓存失败")
            return
          }
          if (!temp.renameTo(target)) {
            invoke.reject("保存导入缓存失败")
            return
          }
        }
      } finally {
        if (temp.exists()) temp.delete()
      }
      invoke.resolve(JSObject().put("path", target.absolutePath))
    } catch (ex: Exception) {
      invoke.reject(ex.message ?: "导入所选文件失败")
    }
  }

  private fun queryDisplayName(uri: Uri): String? {
    return try {
      activity.contentResolver.query(
        uri,
        arrayOf(OpenableColumns.DISPLAY_NAME),
        null,
        null,
        null
      )?.use { cursor ->
        if (cursor.moveToFirst()) cursor.getString(0) else null
      }
    } catch (_: Exception) {
      null
    }
  }

  private fun shortHash(text: String): String {
    // 目录按完整 SHA-256 区分：只用 4 字节时，两个同名但来源不同的 PDF 可能撞进
    // 同一个文件，导致历史记录打开成另一份文件。
    val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
    return digest.joinToString("") { byte -> "%02x".format(byte) }
  }

  private fun safeFileName(displayName: String): String {
    val cleaned = displayName
      .replace(Regex("[\\\\/:*?\"<>|\\u0000-\\u001F]"), "_")
      .trim()
      .trimEnd('.')
      .ifEmpty { "document.pdf" }
    val dot = cleaned.lastIndexOf('.')
    val rawBase = if (dot > 0) cleaned.substring(0, dot) else cleaned
    val rawExt = if (dot > 0) cleaned.substring(dot) else ""
    val base = if (rawBase.length > 80) rawBase.substring(0, 80) else rawBase
    val ext = if (rawExt.length > 12) "" else rawExt
    return "${base.ifEmpty { "document" }}$ext"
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

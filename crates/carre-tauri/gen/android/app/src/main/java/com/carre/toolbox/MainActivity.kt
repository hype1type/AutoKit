package com.carre.toolbox

import android.os.Bundle
import android.provider.Settings
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.io.File

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    // Rust 校验注册码/生成机器码前需要设备标识；在 super.onCreate 启动 Rust 之前写入私有目录。
    writeDeviceId()
    super.onCreate(savedInstanceState)
    hideStatusBar()
  }

  override fun onResume() {
    super.onResume()
    hideStatusBar()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) hideStatusBar()
  }

  /** 平板全屏工作台：隐藏顶部状态栏（时间 / 电量 / Wi-Fi），从顶部下滑可临时呼出。 */
  private fun hideStatusBar() {
    WindowCompat.setDecorFitsSystemWindows(window, false)
    val controller = WindowInsetsControllerCompat(window, window.decorView)
    controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    controller.hide(WindowInsetsCompat.Type.statusBars())
  }

  private fun writeDeviceId() {
    try {
      val id = Settings.Secure.getString(contentResolver, Settings.Secure.ANDROID_ID) ?: ""
      val dir = File(applicationInfo.dataDir)
      dir.mkdirs()
      File(dir, "autokit-device-id").writeText(id)
    } catch (_: Exception) {
      // 读不到就不写，Rust 侧会退化成空标识，不影响启动。
    }
  }
}
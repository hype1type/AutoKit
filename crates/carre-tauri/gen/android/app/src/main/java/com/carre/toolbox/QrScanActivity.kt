package com.carre.toolbox

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.SystemClock
import android.util.Size
import android.view.View
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.camera.core.CameraSelector
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * 局域网同步「扫码添加」：相机实时预览 + 逐帧识别二维码，识别成功立即返回文本。
 *
 * 只负责相机取景与二维码解码（ZXing core，纯 Java、不依赖 Google Play 服务）；
 * 地址合法性与连接预览统一交给前端 `parseQrAddress` 和 Rust 侧处理。
 */
class QrScanActivity : AppCompatActivity() {
  companion object {
    const val EXTRA_RESULT_TEXT = "qr_result_text"
  }

  private lateinit var previewView: PreviewView
  private lateinit var hintView: View
  private var cameraProvider: ProcessCameraProvider? = null
  private val cameraExecutor: ExecutorService = Executors.newSingleThreadExecutor()
  private var handled = false
  private var lastAttemptAt = 0L

  private val reader = MultiFormatReader().apply {
    setHints(
      mapOf(
        DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
        DecodeHintType.TRY_HARDER to true,
        DecodeHintType.CHARACTER_SET to "UTF-8"
      )
    )
  }

  private val permissionLauncher =
    registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
      if (granted) {
        startCamera()
      } else {
        Toast.makeText(this, "需要相机权限才能扫码，请在系统设置里允许汽车工具箱使用相机", Toast.LENGTH_LONG).show()
        finishCancelled()
      }
    }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    setContentView(R.layout.activity_qr_scan)
    previewView = findViewById(R.id.qr_preview)
    hintView = findViewById(R.id.qr_hint)
    findViewById<View>(R.id.qr_cancel).setOnClickListener { finishCancelled() }
    if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) ==
      PackageManager.PERMISSION_GRANTED
    ) {
      startCamera()
    } else {
      permissionLauncher.launch(Manifest.permission.CAMERA)
    }
  }

  private fun startCamera() {
    val future = ProcessCameraProvider.getInstance(this)
    future.addListener(
      {
        if (isFinishing || isDestroyed) return@addListener
        try {
          val provider = future.get()
          cameraProvider = provider
          if (!provider.hasCamera(CameraSelector.DEFAULT_BACK_CAMERA)) {
            Toast.makeText(this, "没有找到可用的后置摄像头", Toast.LENGTH_LONG).show()
            finishCancelled()
            return@addListener
          }
          val preview =
            Preview.Builder().build().also { it.setSurfaceProvider(previewView.surfaceProvider) }
          @Suppress("DEPRECATION")
          val analysis =
            ImageAnalysis.Builder()
              .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
              .setTargetResolution(Size(1280, 720))
              .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
              .build()
          analysis.setAnalyzer(cameraExecutor, ::analyzeFrame)
          provider.unbindAll()
          provider.bindToLifecycle(
            this,
            CameraSelector.DEFAULT_BACK_CAMERA,
            preview,
            analysis
          )
        } catch (ex: Exception) {
          Toast.makeText(this, ex.message ?: "打开相机失败", Toast.LENGTH_LONG).show()
          finishCancelled()
        }
      },
      ContextCompat.getMainExecutor(this)
    )
  }

  @ExperimentalGetImage
  private fun analyzeFrame(imageProxy: ImageProxy) {
    if (handled) {
      imageProxy.close()
      return
    }
    val now = SystemClock.elapsedRealtime()
    if (now - lastAttemptAt < 90) {
      imageProxy.close()
      return
    }
    lastAttemptAt = now
    try {
      val image = imageProxy.image
      if (image != null) {
        val width = image.width
        val height = image.height
        val yPlane = image.planes[0]
        val buffer = yPlane.buffer
        val rowStride = yPlane.rowStride
        val data = ByteArray(width * height)
        var out = 0
        for (row in 0 until height) {
          buffer.position(row * rowStride)
          buffer.get(data, out, width)
          out += width
        }
        val rotated = rotateLuma(data, width, height, imageProxy.imageInfo.rotationDegrees)
        val source =
          PlanarYUVLuminanceSource(
            rotated.data,
            rotated.width,
            rotated.height,
            0,
            0,
            rotated.width,
            rotated.height,
            false
          )
        val bitmap = BinaryBitmap(HybridBinarizer(source))
        var text: String? = null
        try {
          text = reader.decodeWithState(bitmap)?.text
        } catch (_: ReaderException) {
        } finally {
          reader.reset()
        }
        if (!text.isNullOrBlank()) {
          handled = true
          runOnUiThread {
            if (!isFinishing && !isDestroyed) {
              setResult(RESULT_OK, Intent().putExtra(EXTRA_RESULT_TEXT, text))
              finish()
            }
          }
        }
      }
    } catch (_: Exception) {
    } finally {
      imageProxy.close()
    }
  }

  private data class RotatedLuma(val data: ByteArray, val width: Int, val height: Int)

  /** 把 ImageAnalysis 的 Y 平面按相机方向转正；二维码虽然旋转不变，转正后识别更稳。 */
  private fun rotateLuma(src: ByteArray, width: Int, height: Int, degrees: Int): RotatedLuma {
    val angle = ((degrees % 360) + 360) % 360
    if (angle == 0) return RotatedLuma(src, width, height)
    val dst = ByteArray(width * height)
    when (angle) {
      90 -> {
        for (y in 0 until height) {
          for (x in 0 until width) {
            val nx = height - 1 - y
            val ny = x
            dst[ny * height + nx] = src[y * width + x]
          }
        }
        return RotatedLuma(dst, height, width)
      }
      180 -> {
        for (y in 0 until height) {
          for (x in 0 until width) {
            val nx = width - 1 - x
            val ny = height - 1 - y
            dst[ny * width + nx] = src[y * width + x]
          }
        }
        return RotatedLuma(dst, width, height)
      }
      else -> {
        for (y in 0 until height) {
          for (x in 0 until width) {
            val nx = y
            val ny = width - 1 - x
            dst[ny * height + nx] = src[y * width + x]
          }
        }
        return RotatedLuma(dst, height, width)
      }
    }
  }

  private fun finishCancelled() {
    if (handled) return
    setResult(RESULT_CANCELED)
    finish()
  }

  override fun onDestroy() {
    cameraProvider?.unbindAll()
    cameraProvider = null
    cameraExecutor.shutdownNow()
    super.onDestroy()
  }
}
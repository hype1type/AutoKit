package com.carre.toolbox

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.view.View

/**
 * 扫码取景蒙层：中间留一个方框，四周压暗，四角画白色角标。
 * 只负责画，不参与业务判定。
 */
class QrScanOverlayView @JvmOverloads constructor(
  context: Context,
  attrs: AttributeSet? = null
) : View(context, attrs) {

  private val density = resources.displayMetrics.density
  private val maskPaint = Paint().apply {
    color = Color.argb(140, 0, 0, 0)
    style = Paint.Style.FILL
  }
  private val cornerPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = Color.WHITE
    style = Paint.Style.STROKE
    strokeWidth = 4.5f * density
    strokeCap = Paint.Cap.ROUND
    strokeJoin = Paint.Join.ROUND
  }
  private val framePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = Color.argb(70, 255, 255, 255)
    style = Paint.Style.STROKE
    strokeWidth = 1f * density
  }

  override fun onDraw(canvas: Canvas) {
    super.onDraw(canvas)
    val w = width.toFloat()
    val h = height.toFloat()
    val side = minOf(w, h) * 0.62f
    val left = (w - side) / 2f
    val top = (h - side) / 2f
    val right = left + side
    val bottom = top + side

    canvas.drawRect(0f, 0f, w, top, maskPaint)
    canvas.drawRect(0f, bottom, w, h, maskPaint)
    canvas.drawRect(0f, top, left, bottom, maskPaint)
    canvas.drawRect(right, top, w, bottom, maskPaint)

    val radius = 12f * density
    canvas.drawRoundRect(left, top, right, bottom, radius, radius, framePaint)

    val len = side * 0.16f
    val r = radius
    val path = Path()
    // 左上
    path.moveTo(left, top + len)
    path.lineTo(left, top + r)
    path.quadTo(left, top, left + r, top)
    path.lineTo(left + len, top)
    // 右上
    path.moveTo(right - len, top)
    path.lineTo(right - r, top)
    path.quadTo(right, top, right, top + r)
    path.lineTo(right, top + len)
    // 右下
    path.moveTo(right, bottom - len)
    path.lineTo(right, bottom - r)
    path.quadTo(right, bottom, right - r, bottom)
    path.lineTo(right - len, bottom)
    // 左下
    path.moveTo(left + len, bottom)
    path.lineTo(left + r, bottom)
    path.quadTo(left, bottom, left, bottom - r)
    path.lineTo(left, bottom - len)
    canvas.drawPath(path, cornerPaint)
  }
}
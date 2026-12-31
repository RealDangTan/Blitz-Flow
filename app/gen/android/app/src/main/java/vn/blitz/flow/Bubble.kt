package vn.blitz.flow

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.*
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.animation.DecelerateInterpolator
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject
import vn.blitz.flow.Native.tr
import kotlin.math.sin
import kotlin.math.sqrt

/** What stands on the screen: a green key, a yellow one while listening, and a card for text that found no field. */
@SuppressLint("ViewConstructor", "ClickableViewAccessibility", "SetTextI18n")
class Bubble(c: Context) : LinearLayout(c) {
  var grip: (MotionEvent) -> Unit = {}
  var onCancel = {}
  var onCopy = {}
  var onClose = {}

  private val dp = resources.displayMetrics.density
  private fun px(n: Int) = (n * dp).toInt()
  private var phase = "idle"
  private val bars = FloatArray(16)
  private val ink = 0xFF0B2E27.toInt()
  private var began = 0L

  init {
    gravity = Gravity.CENTER_VERTICAL
    setPadding(px(4), px(4), px(4), px(8))
    clipToPadding = false
    show(JSONObject())
  }

  fun level(v: Float) {
    System.arraycopy(bars, 1, bars, 0, bars.size - 1)
    bars[bars.size - 1] = minOf(1f, sqrt(v) * 2.6f)
    if (phase == "listening") getChildAt(0)?.invalidate()
  }

  fun show(s: JSONObject) {
    val was = phase
    phase = s.optString("phase", "idle")
    if (phase == "listening" && was != "listening") { began = System.currentTimeMillis(); bars.fill(0f) }
    removeAllViews()
    orientation = HORIZONTAL
    when (phase) {
      "listening" -> {
        addView(Key(120, 48, YELLOW, tr("Stop and write", "Dừng và viết")) { k, w, h -> wave(k, w, h) }.drags())
        gap(); addView(Key(48, 48, CORAL, tr("Cancel", "Hủy")) { k, w, h -> cross(k, w, h) }.taps { onCancel() })
      }
      "writing" -> addView(Key(56, 48, IVORY, tr("Writing", "Đang viết")) { k, w, h -> mark(k, w, h, ink, true) })
      "done", "copied" -> addView(Key(56, 48, IVORY, tr("Done", "Xong")) { k, w, h -> check(k, w, h) })
      "error" -> addView(card(s.optString("text"), false))
      "loose" -> addView(card(s.optString("text"), true))
      else -> addView(Key(48, 44, GREEN, tr("Tap to talk", "Bấm để nói")) { k, w, h -> mark(k, w, h, 0xFFF3F6EC.toInt(), false) }.drags())
    }
    // the window takes its new size at once; what it holds grows into it
    if (phase != was) for (i in 0 until childCount) getChildAt(i).run {
      scaleX = .8f; scaleY = .8f; alpha = .2f
      animate().scaleX(1f).scaleY(1f).alpha(1f).setDuration(200).setInterpolator(DecelerateInterpolator(1.8f))
    }
  }
  private fun gap() = addView(View(context), LayoutParams(px(6), 1))
  private fun View.drags() = apply { setOnTouchListener { v, e -> v.isPressed = e.actionMasked != MotionEvent.ACTION_UP && e.actionMasked != MotionEvent.ACTION_CANCEL; grip(e); true }; setOnClickListener { grip(MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, 0f, 0f, 0)); grip(MotionEvent.obtain(0, 0, MotionEvent.ACTION_UP, 0f, 0f, 0)) } }
  private fun View.taps(f: () -> Unit) = apply { setOnClickListener { f() } }

  private fun card(text: String, buttons: Boolean) = LinearLayout(context).apply {
    orientation = VERTICAL
    background = Face(if (buttons) IVORY else CORAL, 20 * dp)
    setPadding(px(18), px(14), px(16), px(14))
    if (buttons) addView(TextView(context).apply { this.text = tr("There was no text box to write in", "Chưa có ô nào để viết vào"); setTextColor(0xFF46605A.toInt()); textSize = 13f; typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL) })
    val t = TextView(context).apply { this.text = text; setTextColor(ink); textSize = if (buttons) 17f else 15f; setPadding(0, px(4), 0, px(if (buttons) 10 else 2)) }
    addView(object : ScrollView(context) { override fun onMeasure(w: Int, h: Int) = super.onMeasure(w, MeasureSpec.makeMeasureSpec(px(170), MeasureSpec.AT_MOST)) }.apply { addView(t) }, LayoutParams(px(if (buttons) 280 else 220), LayoutParams.WRAP_CONTENT))
    if (buttons) addView(LinearLayout(context).apply {
      addView(word(tr("Copy", "Sao chép"), GREEN, 0xFFF3F6EC.toInt()) { onCopy() }); addView(View(context), LayoutParams(px(8), 1)); addView(word(tr("Close", "Đóng"), 0, ink) { onClose() })
    })
  }
  private fun word(t: String, face: Int, color: Int, f: () -> Unit) = TextView(context).apply {
    text = t; textSize = 16f; setTextColor(color); gravity = Gravity.CENTER; minHeight = px(48); setPadding(px(20), 0, px(20), px(5)); typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    if (face != 0) background = Face(face, 14 * dp)
    setOnClickListener { f() }
  }

  companion object { const val GREEN = 1; const val YELLOW = 2; const val CORAL = 3; const val IVORY = 4 }

  /** The key cap of the design: a face, and a thick darker edge under it. */
  private inner class Face(val kind: Int, val r: Float) : android.graphics.drawable.Drawable() {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    override fun draw(c: Canvas) {
      val (a, e) = when (kind) { GREEN -> 0xFF1A725D.toInt() to 0xFF0A3E33.toInt(); YELLOW -> 0xFFFFE856.toInt() to 0xFFC29F00.toInt(); CORAL -> 0xFFFF7A5B.toInt() to 0xFFBA3E22.toInt(); else -> 0xFFF8FBF2.toInt() to 0xFFA9B8AA.toInt() }
      val b = RectF(bounds)
      p.color = e; c.drawRoundRect(b, r, r, p)
      b.bottom -= 5 * dp
      p.color = a; c.drawRoundRect(b, r, r, p)
    }
    override fun setAlpha(a: Int) {}
    override fun setColorFilter(f: ColorFilter?) {}
    @Deprecated("") override fun getOpacity() = PixelFormat.TRANSLUCENT
  }

  private inner class Key(w: Int, h: Int, kind: Int, label: String, val art: (Canvas, Float, Float) -> Unit) : View(context) {
    init { background = Face(kind, 14 * dp); contentDescription = label; layoutParams = LayoutParams(px(w), px(h)); elevation = 3 * dp; outlineProvider = null }
    override fun onDraw(c: Canvas) { art(c, width.toFloat(), height - 5 * dp); if (phase == "listening" || phase == "writing") postInvalidateDelayed(60) }
  }

  private val p = Paint(Paint.ANTI_ALIAS_FLAG)
  private fun slanted(c: Canvas, x: Float, top: Float, bottom: Float, w: Float, mid: Float) {
    c.save(); c.translate(x, mid); c.skew(-0.29f, 0f); c.drawRoundRect(-w / 2, top - mid, w / 2, bottom - mid, w * .35f, w * .35f, p); c.restore()
  }
  private fun mark(c: Canvas, w: Float, h: Float, color: Int, live: Boolean) {
    p.style = Paint.Style.FILL; p.color = color
    val u = 1.12f * dp; val m = h / 2; val t = System.currentTimeMillis() / 160.0
    listOf(Triple(-7.6f, -3.6f, 3.2f), Triple(-2.6f, -10f, 3.2f), Triple(2.6f, -3.2f, 10f), Triple(7.6f, -3.2f, 3.6f)).forEachIndexed { i, (x, a, b) ->
      val k = if (live) (.8 + .22 * sin(t + i * 1.9)).toFloat() else 1f
      slanted(c, w / 2 + x * u, m + a * u * k, m + b * u * k, 3.4f * u, m)
    }
  }
  private fun wave(c: Canvas, w: Float, h: Float) {
    p.style = Paint.Style.FILL; p.color = ink
    val s = (System.currentTimeMillis() - began) / 1000
    p.textSize = 14 * dp; p.typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    val t = "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
    val tw = p.measureText(t)
    c.drawText(t, w - tw - 12 * dp, h / 2 + 5 * dp, p)
    val room = w - tw - 36 * dp
    bars.forEachIndexed { i, v -> val k = (2 + v * 12) * dp; slanted(c, 14 * dp + room * i / (bars.size - 1), h / 2 - k, h / 2 + k, 2.6f * dp, h / 2) }
  }
  private fun line(c: Canvas, vararg v: Float) {
    p.style = Paint.Style.STROKE; p.strokeWidth = 2.6f * dp; p.strokeCap = Paint.Cap.ROUND; p.strokeJoin = Paint.Join.ROUND; p.color = ink
    c.drawPath(Path().apply { moveTo(v[0], v[1]); for (i in 2 until v.size step 2) lineTo(v[i], v[i + 1]) }, p)
  }
  private fun cross(c: Canvas, w: Float, h: Float) { val r = 6 * dp; line(c, w / 2 - r, h / 2 - r, w / 2 + r, h / 2 + r); line(c, w / 2 + r, h / 2 - r, w / 2 - r, h / 2 + r) }
  private fun check(c: Canvas, w: Float, h: Float) = line(c, w / 2 - 8 * dp, h / 2, w / 2 - 2 * dp, h / 2 + 6 * dp, w / 2 + 9 * dp, h / 2 - 7 * dp)
}

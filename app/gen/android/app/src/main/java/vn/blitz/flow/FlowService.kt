package vn.blitz.flow

import android.accessibilityservice.AccessibilityService
import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.Gravity
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.abs

/** Watches for the keyboard. While it is open over a text field, a small button stands beside it. */
class FlowService : AccessibilityService() {
  companion object { @Volatile var self: FlowService? = null }

  private val main = Handler(Looper.getMainLooper())
  private lateinit var wm: WindowManager
  private lateinit var bubble: Bubble
  private lateinit var at: WindowManager.LayoutParams
  private var added = false
  private var keyboard = Rect()
  private var state = JSONObject().put("phase", "idle")
  private val dp get() = resources.displayMetrics.density
  private val saved by lazy { getSharedPreferences("bubble", MODE_PRIVATE) }

  override fun onServiceConnected() {
    super.onServiceConnected()
    wm = getSystemService(WindowManager::class.java)
    bubble = Bubble(this)
    at = WindowManager.LayoutParams(WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
      WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN, PixelFormat.TRANSLUCENT).apply { gravity = Gravity.TOP or Gravity.START; title = "BlitzFlow button"; windowAnimations = android.R.style.Animation_Toast }
    touches()
    self = this
    // unpacking the models the first time takes a moment
    thread { Native.start(this); Native.tellPerms(); main.post { set(state) } }
  }
  override fun onUnbind(i: Intent?): Boolean {
    self = null
    if (added) { wm.removeView(bubble); added = false }
    Native.tellPerms()
    return super.onUnbind(i)
  }
  override fun onInterrupt() {}

  override fun onAccessibilityEvent(e: AccessibilityEvent) {
    // windows settle a little after the event
    main.removeCallbacks(later); main.postDelayed(later, 120)
  }
  private val later = Runnable { refresh() }

  private fun field(): AccessibilityNodeInfo? = try { findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable } } catch (_: Exception) { null }

  private fun refresh() {
    if (!::bubble.isInitialized) return
    val ime = windows.firstOrNull { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }
    val phase = state.optString("phase")
    val busy = phase != "idle"
    val f = field()
    val secret = f != null && (f.isPassword || f.inputType and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_PHONE)
    val wanted = ime != null && f != null && !secret && f.packageName != packageName
    if (ime != null) ime.getBoundsInScreen(keyboard)
    if (!wanted && !busy) { if (added) { wm.removeView(bubble); added = false }; return }
    place()
  }

  private fun place() {
    val screen = wm.maximumWindowMetricsCompat()
    // the language may have changed while it was away
    if (!added) bubble.show(state)
    bubble.measure(0, 0)
    val w = bubble.measuredWidth; val h = bubble.measuredHeight
    val floor = if (keyboard.height() > 0 && windows.any { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }) keyboard.top else screen.height() - (48 * dp).toInt()
    val y = floor - h - (6 * dp).toInt() - (saved.getFloat("up", 0f) * dp).toInt()
    at.x = if (saved.getBoolean("left", false)) (4 * dp).toInt() else screen.width() - w - (4 * dp).toInt()
    at.y = y.coerceIn((40 * dp).toInt(), maxOf((40 * dp).toInt(), screen.height() - h))
    if (added) wm.updateViewLayout(bubble, at) else { wm.addView(bubble, at); added = true }
  }
  private fun WindowManager.maximumWindowMetricsCompat(): Rect =
    if (Build.VERSION.SDK_INT >= 30) maximumWindowMetrics.bounds
    else android.util.DisplayMetrics().let { m -> @Suppress("DEPRECATION") defaultDisplay.getRealMetrics(m); Rect(0, 0, m.widthPixels, m.heightPixels) }

  /** A tap talks; dragging moves it to either side and any height above the keyboard. */
  @SuppressLint("ClickableViewAccessibility")
  private fun touches() {
    var x0 = 0f; var y0 = 0f; var ax = 0; var ay = 0; var moved = false
    val slop = ViewConfiguration.get(this).scaledTouchSlop
    bubble.grip = { e ->
      when (e.actionMasked) {
        MotionEvent.ACTION_DOWN -> { x0 = e.rawX; y0 = e.rawY; ax = at.x; ay = at.y; moved = false }
        MotionEvent.ACTION_MOVE -> {
          if (abs(e.rawX - x0) + abs(e.rawY - y0) > slop) moved = true
          if (moved && added) { at.x = (ax + e.rawX - x0).toInt(); at.y = (ay + e.rawY - y0).toInt(); wm.updateViewLayout(bubble, at) }
        }
        MotionEvent.ACTION_UP -> if (moved) {
          val s = wm.maximumWindowMetricsCompat()
          val floor = if (keyboard.height() > 0) keyboard.top else s.height()
          saved.edit().putBoolean("left", at.x + bubble.width / 2 < s.width() / 2).putFloat("up", maxOf(0f, (floor - bubble.height - 6 * dp - at.y) / dp)).apply()
          refresh()
        } else tap()
      }
    }
    bubble.onCancel = { Native.talk("cancel") }
    bubble.onCopy = { Native.copy(state.optString("text")); Native.copied(state.optLong("item")); set(JSONObject().put("phase", "copied"), 1000) }
    bubble.onClose = { set(JSONObject().put("phase", "idle")) }
  }
  private fun tap() = when (state.optString("phase")) {
    "listening" -> Native.talk("stop")
    "writing", "loose", "copied" -> Unit
    else -> Native.talk("free")
  }

  fun tell(name: String, json: String) {
    main.post {
      if (name == "level") bubble.level(json.toFloatOrNull() ?: 0f)
      else if (name == "state") {
        val s = JSONObject(json)
        if (s.optBoolean("own") || Native.activity != null) set(JSONObject().put("phase", "idle"))
        else set(s, when (s.optString("phase")) { "done" -> 1400L; "error" -> 3500L; else -> 0L })
      }
    }
  }
  private val rest = Runnable { set(JSONObject().put("phase", "idle")) }
  private fun set(s: JSONObject, ms: Long = 0) {
    main.removeCallbacks(rest)
    state = s
    bubble.show(s)
    refresh()
    if (ms > 0) main.postDelayed(rest, ms)
  }

  private fun frontPackage(): String? = field()?.packageName?.toString() ?: windows.firstOrNull { it.type == AccessibilityWindowInfo.TYPE_APPLICATION && it.isActive }?.root?.packageName?.toString()
  private fun name(p: String?): String = if (p == null) "?" else try { packageManager.getApplicationLabel(packageManager.getApplicationInfo(p, 0)).toString() } catch (_: Exception) { p.substringAfterLast('.').replaceFirstChar { it.uppercase() } }
  private fun <T> onMain(f: () -> T): T? {
    var r: T? = null
    val l = CountDownLatch(1)
    main.post { try { r = f() } finally { l.countDown() } }
    l.await(3, TimeUnit.SECONDS)
    return r
  }
  fun frontName(): String = onMain { name(frontPackage()) } ?: "?"

  fun insert(text: String, app: String): Int = onMain {
    val f = field()
    val p = frontPackage()
    if (app != "?" && p != null && name(p) != app) return@onMain 1
    if (f == null) return@onMain 2
    // the way a keyboard types, where Android lets a service do it
    if (Build.VERSION.SDK_INT >= 33) {
      val im = inputMethod
      val c = im?.currentInputConnection
      if (im != null && im.currentInputStarted && c != null) {
        val before = c.getSurroundingText(1, 0, 0)?.let { t -> t.text.take(t.selectionStart).lastOrNull() }
        c.commitText(if (before != null && !before.isWhitespace()) " $text" else text, 1, null)
        return@onMain 0
      }
    }
    if (set(f, text)) 0 else 2
  } ?: 2

  private fun set(f: AccessibilityNodeInfo, text: String): Boolean {
    val old = if (Build.VERSION.SDK_INT >= 26 && f.isShowingHintText) "" else f.text?.toString() ?: ""
    val a = f.textSelectionStart.let { if (it in 0..old.length) it else old.length }
    val b = f.textSelectionEnd.let { if (it in a..old.length) it else a }
    val put = if (a > 0 && !old[a - 1].isWhitespace()) " $text" else text
    val ok = f.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, old.substring(0, a) + put + old.substring(b)) })
    if (ok) f.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply { putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, a + put.length); putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, a + put.length) })
    return ok
  }
}

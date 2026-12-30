package vn.blitz.flow

import android.Manifest
import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.io.File
import kotlin.concurrent.thread

/** The bridge to the Rust side. Rust calls the @JvmStatic functions by name, so they are kept in proguard-rules.pro. */
object Native {
  private lateinit var ctx: Context
  @Volatile private var ready = false
  @Volatile var activity: MainActivity? = null
  @Volatile private var recording: AudioRecord? = null

  private external fun init(data: String, models: String)
  external fun talk(what: String)
  external fun push(pcm: ShortArray, n: Int)
  external fun perms(json: String)
  external fun copied(item: Long)

  /** Safe to call from both the activity and the service, whichever Android starts first. */
  @Synchronized fun start(c: Context) {
    if (ready) return
    ctx = c.applicationContext
    val models = File(ctx.filesDir, "models").apply { mkdirs() }
    // recognition maps these files into memory, which it cannot do inside the APK
    val stamp = File(models, "version")
    val now = ctx.packageManager.getPackageInfo(ctx.packageName, 0).lastUpdateTime.toString()
    if (!stamp.exists() || stamp.readText() != now) {
      for (f in listOf("vi.tzf", "en-es-it-pt.tzf", "silero_vad.onnx", "tinylid.bin", "tinypar.tpar")) {
        val part = File(models, "$f.part")
        ctx.assets.open(f).use { i -> part.outputStream().use { i.copyTo(it, 1 shl 16) } }
        part.renameTo(File(models, f))
      }
      stamp.writeText(now)
    }
    System.loadLibrary("blitzflow_lib")
    init(ctx.filesDir.path, models.path)
    ready = true
  }

  private fun micAllowed() = ctx.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

  fun tellPerms() { if (ready) perms(permsJson()) }

  @JvmStatic fun permsJson() = """{"mic":${micAllowed()},"access":${FlowService.self != null}}"""
  @JvmStatic fun setup(what: String) { activity?.setup(what) }
  /** The name of the app with the cursor; empty for BlitzFlow itself. */
  @JvmStatic fun front(): String = if (activity != null) "" else FlowService.self?.frontName() ?: "?"
  /** 0 done, 1 another app is in front, 2 nowhere to put it. */
  @JvmStatic fun paste(text: String, app: String): Int = FlowService.self?.insert(text, app) ?: 2
  @JvmStatic fun tell(name: String, json: String) { FlowService.self?.tell(name, json) }

  @JvmStatic fun copy(text: String) {
    ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("BlitzFlow", text))
  }

  /** Empty when the microphone is running, else what went wrong. */
  @SuppressLint("MissingPermission")
  @JvmStatic fun micStart(): String {
    if (!micAllowed()) return "Chưa cho BlitzFlow dùng micro. Mở app để cho phép."
    val rate = 16000
    val r = try {
      AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(rate, AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)))
    } catch (e: Exception) { return "Không mở được micro (${e.message})." }
    if (r.state != AudioRecord.STATE_INITIALIZED) { r.release(); return "Không mở được micro." }
    r.startRecording()
    if (r.recordingState != AudioRecord.RECORDSTATE_RECORDING) { r.release(); return "App khác đang giữ micro." }
    recording = r
    thread(name = "mic") {
      val b = ShortArray(800)
      while (recording === r) {
        val n = r.read(b, 0, b.size)
        if (n <= 0) break
        push(b, n)
      }
      r.stop(); r.release()
    }
    return ""
  }
  @JvmStatic fun micStop() { recording = null }
}

package vn.blitz.flow

import android.Manifest
import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaPlayer
import android.media.MediaRecorder
import android.net.Uri
import android.os.Build
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import androidx.core.content.ContextCompat
import org.json.JSONArray
import java.io.File
import java.io.IOException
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
  external fun installed(why: String)
  private external fun picked(json: String)
  external fun missed(why: String)
  private external fun vietnamese(): Boolean

  /** What people read is in English, or in Vietnamese if that is chosen in Settings. */
  fun tr(en: String, vi: String) = if (ready && vietnamese()) vi else en

  /** Safe to call from both the activity and the service, whichever Android starts first. */
  @Synchronized fun start(c: Context) {
    if (ready) return
    ctx = c.applicationContext
    val models = File(ctx.filesDir, "models").apply { mkdirs() }
    // recognition maps these files into memory, which it cannot do inside the APK
    val stamp = File(models, "version")
    val now = ctx.packageManager.getPackageInfo(ctx.packageName, 0).lastUpdateTime.toString()
    if (!stamp.exists() || stamp.readText() != now) {
      for (f in listOf("en-es-it-pt.tzf", "silero_vad.onnx", "tinylid.bin", "tinypar.tpar")) {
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
  @JvmStatic fun hand(what: String, text: String) { activity?.hand(what, text) }
  /** The name of the app with the cursor; empty for BlitzFlow itself. */
  @JvmStatic fun front(): String = if (activity != null) "" else FlowService.self?.frontName() ?: "?"
  /** 0 done, 1 another app is in front, 2 nowhere to put it. */
  @JvmStatic fun paste(text: String, app: String): Int = FlowService.self?.insert(text, app) ?: 2
  @JvmStatic fun tell(name: String, json: String) { FlowService.self?.tell(name, json) }

  /** Hands the chosen files to Rust, opened. One that comes out of the cloud as a stream is fetched first: reading needs to jump around in it. */
  fun pick(all: List<Uri>) {
    if (all.isEmpty()) return
    thread(name = "files") {
      val got = JSONArray()
      for (u in all) {
        var name = u.lastPathSegment ?: "?"
        try {
          ctx.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0)?.let { n -> name = n } }
          var fd = ctx.contentResolver.openFileDescriptor(u, "r") ?: throw IOException("null")
          if (fd.statSize < 0) {
            val f = File.createTempFile("in", null, ctx.cacheDir)
            try {
              ParcelFileDescriptor.AutoCloseInputStream(fd).use { i -> f.outputStream().use { i.copyTo(it, 1 shl 16) } }
              fd = ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
            } finally { f.delete() } // what is open stays readable
          }
          got.put(JSONArray().put(fd.detachFd()).put(name))
        } catch (e: Exception) { missed(tr("$name: could not open it (${e.message}).", "$name: không mở được (${e.message}).")) }
      }
      if (got.length() > 0) picked(got.toString())
    }
  }

  @JvmStatic fun copy(text: String) {
    ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("BlitzFlow", text))
  }

  /** Hands an update to Android, which asks the user and then replaces this app. Empty when it took it. */
  @JvmStatic fun install(path: String): String = try {
    val pi = ctx.packageManager.packageInstaller
    val p = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
      setAppPackageName(ctx.packageName)
      if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
    }
    val id = pi.createSession(p)
    val action = ctx.packageName + ".INSTALLED"
    val hear = object : BroadcastReceiver() {
      override fun onReceive(c: Context, i: Intent) {
        when (val s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
          PackageInstaller.STATUS_PENDING_USER_ACTION -> {
            @Suppress("DEPRECATION") val ask = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
            try { (activity ?: ctx).startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: Exception) { installed(tr("Could not open the installer (${e.message}).", "Không mở được bộ cài (${e.message}).")) }
            return
          }
          PackageInstaller.STATUS_SUCCESS -> {}
          PackageInstaller.STATUS_FAILURE_ABORTED -> installed("")
          PackageInstaller.STATUS_FAILURE_CONFLICT -> installed(tr("The new version is signed with another key, so it can’t replace this one. Uninstall BlitzFlow, then install it again from the download page.", "Bản mới ký bằng khóa khác nên không cài đè được. Gỡ BlitzFlow rồi cài lại từ trang phát hành."))
          PackageInstaller.STATUS_FAILURE_STORAGE -> installed(tr("There is not enough free space to update.", "Máy hết chỗ trống để cập nhật."))
          else -> installed(tr("Android could not install the new version (code $s).", "Android không cài được bản mới (mã $s)."))
        }
        ctx.unregisterReceiver(this)
      }
    }
    ContextCompat.registerReceiver(ctx, hear, IntentFilter(action), ContextCompat.RECEIVER_NOT_EXPORTED)
    pi.openSession(id).use { s ->
      val f = File(path)
      s.openWrite("app", 0, f.length()).use { o -> f.inputStream().use { it.copyTo(o, 1 shl 16) }; s.fsync(o) }
      val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
      s.commit(PendingIntent.getBroadcast(ctx, id, Intent(action).setPackage(ctx.packageName), flags).intentSender)
    }
    ""
  } catch (e: Exception) { tr("Could not open the installer (${e.message}).", "Không mở được bộ cài (${e.message}).") }

  /** Empty when the microphone is running, else what went wrong. */
  @SuppressLint("MissingPermission")
  @JvmStatic fun micStart(): String {
    if (!micAllowed()) return tr("BlitzFlow may not use the microphone yet. Open the app to allow it.", "Chưa cho BlitzFlow dùng micro. Mở app để cho phép.")
    val rate = 16000
    val r = try {
      AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(rate, AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)))
    } catch (e: Exception) { return tr("Could not open the microphone (${e.message}).", "Không mở được micro (${e.message}).") }
    if (r.state != AudioRecord.STATE_INITIALIZED) { r.release(); return tr("Could not open the microphone.", "Không mở được micro.") }
    r.startRecording()
    if (r.recordingState != AudioRecord.RECORDSTATE_RECORDING) { r.release(); return tr("Another app is using the microphone.", "App khác đang giữ micro.") }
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

  private var player: MediaPlayer? = null
  private val speech = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
  /** A call or another app's music ends it. */
  private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(speech).setOnAudioFocusChangeListener { if (it < 0) playStop() }.build()

  /** Plays a sound file from a millisecond on. Empty when it does, else what went wrong. */
  @Synchronized @JvmStatic fun play(path: String, from: String): String {
    playStop()
    val p = MediaPlayer()
    return try {
      p.setAudioAttributes(speech)
      p.setDataSource(path)
      p.prepare()
      if (from != "0") p.seekTo(from.toLong(), MediaPlayer.SEEK_CLOSEST)
      p.setOnCompletionListener { if (player === it) playStop() }
      ctx.getSystemService(AudioManager::class.java).requestAudioFocus(focus)
      p.start()
      player = p
      ""
    } catch (e: Exception) { p.release(); tr("Could not play the sound (${e.message}).", "Không phát được tiếng (${e.message}).") }
  }
  /** The millisecond it is at, -1 once it is over. */
  @Synchronized @JvmStatic fun played(): Int = player?.currentPosition ?: -1
  @Synchronized @JvmStatic fun playStop() {
    val p = player ?: return
    player = null
    p.release()
    ctx.getSystemService(AudioManager::class.java).abandonAudioFocusRequest(focus)
  }
}

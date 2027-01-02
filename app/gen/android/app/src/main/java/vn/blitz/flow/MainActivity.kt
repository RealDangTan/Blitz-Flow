package vn.blitz.flow

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.CalendarContract
import android.provider.Settings
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.IntentCompat

class MainActivity : TauriActivity() {
  private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
    // refused for good: only the system's page can change it now
    if (!ok && !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO))
      startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    Native.tellPerms()
  }

  private val files = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { Native.pick(it) }

  override fun onCreate(savedInstanceState: Bundle?) {
    Native.start(this)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // Android hands over the same files again when the app is brought back or opened from the recent apps
    if (savedInstanceState == null && (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) take(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    take(intent)
  }

  /** Recordings another app shares with this one. */
  private fun take(i: Intent) {
    val all = when (i.action) {
      Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(i, Intent.EXTRA_STREAM, Uri::class.java))
      Intent.ACTION_SEND_MULTIPLE -> IntentCompat.getParcelableArrayListExtra(i, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
      else -> return
    }.filter { it.scheme == "content" } // a plain path could name a private file of ours
    if (all.isEmpty()) Native.missed(Native.tr("That app did not hand over a file.", "App kia không gửi kèm file nào.")) else Native.pick(all)
  }

  override fun onResume() {
    super.onResume()
    Native.activity = this
    Native.tellPerms()
  }

  override fun onPause() {
    super.onPause()
    Native.activity = null
  }

  /** Gives text to another app: the one the user chooses, or the calendar, where they set the time. */
  fun hand(what: String, text: String) = runOnUiThread {
    val i = if (what == "plan") Intent(Intent.ACTION_INSERT, CalendarContract.Events.CONTENT_URI).putExtra(CalendarContract.Events.TITLE, text)
      else Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null)
    try { startActivity(i) } catch (e: ActivityNotFoundException) { Native.missed(Native.tr("This phone has no calendar app.", "Máy này không có app lịch.")) }
  }

  fun setup(what: String) = runOnUiThread {
    when (what) {
      "mic" -> ask.launch(Manifest.permission.RECORD_AUDIO)
      // some file apps call an Opus recording "application/ogg"
      "files" -> try { files.launch(arrayOf("audio/*", "video/*", "application/ogg")) } catch (e: ActivityNotFoundException) { Native.missed(Native.tr("This phone has no app to choose files with.", "Máy này không có app để chọn file.")) }
      else -> startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
    }
  }
}

package vn.blitz.flow

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts

class MainActivity : TauriActivity() {
  private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
    // refused for good: only the system's page can change it now
    if (!ok && !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO))
      startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, android.net.Uri.fromParts("package", packageName, null)))
    Native.tellPerms()
  }

  private val files = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { Native.pick(it) }

  override fun onCreate(savedInstanceState: Bundle?) {
    Native.start(this)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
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

  fun setup(what: String) = runOnUiThread {
    when (what) {
      "mic" -> ask.launch(Manifest.permission.RECORD_AUDIO)
      // some file apps call an Opus recording "application/ogg"
      "files" -> try { files.launch(arrayOf("audio/*", "video/*", "application/ogg")) } catch (e: ActivityNotFoundException) { Native.missed(Native.tr("This phone has no app to choose files with.", "Máy này không có app để chọn file.")) }
      else -> startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
    }
  }
}

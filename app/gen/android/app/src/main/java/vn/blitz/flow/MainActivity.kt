package vn.blitz.flow

import android.Manifest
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
    if (what == "mic") ask.launch(Manifest.permission.RECORD_AUDIO)
    else startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
  }
}

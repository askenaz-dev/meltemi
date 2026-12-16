// SPDX-License-Identifier: Apache-2.0

package dev.meltemi.qrscanner

import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.zxing.client.android.Intents
import com.journeyapps.barcodescanner.CaptureActivity
import com.journeyapps.barcodescanner.ScanOptions

@InvokeArg
class ScanArgs {
  lateinit var prompt: String
}

@TauriPlugin
class ScannerPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun scan(invoke: Invoke) {
    if (!activity.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)) {
      invoke.reject("Camera unavailable")
      return
    }
    val options = ScanOptions()
      .setCaptureActivity(CaptureActivity::class.java)
      .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
      .setPrompt(invoke.parseArgs(ScanArgs::class.java).prompt)
      .setBeepEnabled(false)
      .setOrientationLocked(false)
      .addExtra(Intents.Scan.SHOW_MISSING_CAMERA_PERMISSION_DIALOG, false)
    startActivityForResult(invoke, options.createScanIntent(activity), "scanned")
  }

  @ActivityCallback
  fun scanned(invoke: Invoke, result: ActivityResult) {
    if (result.data?.getBooleanExtra(Intents.Scan.MISSING_CAMERA_PERMISSION, false) == true) {
      invoke.reject("Camera permission denied")
      return
    }
    val payload = if (result.resultCode == Activity.RESULT_OK) {
      result.data?.getStringExtra(Intents.Scan.RESULT)
    } else {
      null
    }
    val output = JSObject()
    output.put("text", payload)
    output.put("device", Build.MODEL?.take(80) ?: "Android")
    invoke.resolve(output)
  }
}

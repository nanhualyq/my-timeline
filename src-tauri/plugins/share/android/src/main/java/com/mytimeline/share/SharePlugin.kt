package com.mytimeline.share

import android.app.Activity
import android.content.Intent
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Hands text to the platform's own sharing interface.
 *
 * This is the only platform knowledge the application has outside the generated
 * Activity: build the intent, start the chooser, resolve. Whether the reader
 * picks a target is the platform's business — the WebView's page is not told
 * about it and nothing here waits for it, so dismissing the sheet leaves the
 * reading screen exactly as it was.
 *
 * The payload arrives assembled: the frontend decides whether a share is a link
 * alone or an article with its title and URL, because those two shapes are
 * stated and tested on the frontend.
 */
@InvokeArg
class ShareArgs {
  var subject: String? = null
  var text: String? = null
}

@TauriPlugin
class SharePlugin(private val activity: Activity) : Plugin(activity) {

  @Command
  fun shareText(invoke: Invoke) {
    val args = invoke.parseArgs(ShareArgs::class.java)
    val text = args.text

    if (text.isNullOrEmpty()) {
      invoke.reject("nothing to share")
      return
    }

    val send =
      Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        // The subject is what mail clients show; some targets ignore it, which is
        // why the article payload also carries the title in its body.
        putExtra(Intent.EXTRA_SUBJECT, args.subject ?: "")
        putExtra(Intent.EXTRA_TEXT, text)
      }

    activity.startActivity(Intent.createChooser(send, null))
    invoke.resolve()
  }
}

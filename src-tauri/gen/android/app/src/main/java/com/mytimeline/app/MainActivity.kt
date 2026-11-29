package com.mytimeline.app

import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge

/**
 * The Android back button.
 *
 * Wry's own forwarding is not usable here: the generated `TauriActivity` keeps
 * `handleBackNavigation` false, and turning it back on still fails because this
 * WebView reports `canGoBack()` false while the page's `history.length` counts
 * the `pushState` entries the app pushes per open overlay. So the Activity asks
 * the page instead: `__closeTopLayer` (installed by `src/lib/android-back.ts`)
 * closes one layer and answers true, or answers false when the app has nothing
 * open — in which case back does what the platform expects and leaves the app.
 */
class MainActivity : TauriActivity() {
  /** The page's answer, as `evaluateJavascript` reports a JS boolean. */
  private val backScript =
    "(function(){var h=window.__closeTopLayer;" +
      "return typeof h==='function' ? h()===true : false})()"

  private var webView: WebView? = null

  /** Disabled briefly by [leave], so the dispatcher falls through to the
   *  platform's own back handling instead of asking the page again. */
  private val backCallback =
    object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val page = findWebView()
        if (page == null) {
          leave()
          return
        }
        page.evaluateJavascript(backScript) { result ->
          if (!result.trim().equals("true", ignoreCase = true)) leave()
        }
      }
    }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    onBackPressedDispatcher.addCallback(this, backCallback)
  }

  /** Let the platform handle back: with no callback of ours enabled it finishes
   *  the activity, which is the top-level behavior the reader expects. */
  private fun leave() {
    backCallback.isEnabled = false
    onBackPressedDispatcher.onBackPressed()
    backCallback.isEnabled = true
  }

  /**
   * The webview, found once and kept. `WryActivity` stores it privately and
   * exposes no getter, so the only public route is the view tree the page is
   * attached to; there is exactly one webview in this app.
   */
  private fun findWebView(): WebView? {
    webView?.let { return it }
    val found = ArrayList<WebView>(1)

    fun walk(view: View) {
      if (view is WebView) {
        found.add(view)
        return
      }
      if (view is ViewGroup) {
        for (index in 0 until view.childCount) walk(view.getChildAt(index))
      }
    }

    walk(window.decorView)
    webView = found.firstOrNull()
    return webView
  }
}

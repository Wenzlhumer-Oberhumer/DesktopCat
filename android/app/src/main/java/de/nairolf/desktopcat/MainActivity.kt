package de.nairolf.desktopcat

import android.annotation.SuppressLint
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.webkit.WebViewAssetLoader

class MainActivity : AppCompatActivity() {
    private lateinit var webView: WebView
    private var overlayRunning = false

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val assetLoader = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()

        webView = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.mediaPlaybackRequiresUserGesture = false
            addJavascriptInterface(AndroidBridge(), "DesktopCatAndroid")
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest
                ): WebResourceResponse? = assetLoader.shouldInterceptRequest(request.url)

                override fun shouldOverrideUrlLoading(
                    view: WebView,
                    request: WebResourceRequest
                ): Boolean {
                    val url = request.url
                    if (url.host == "appassets.androidplatform.net") return false
                    startActivity(Intent(Intent.ACTION_VIEW, url))
                    return true
                }
            }
        }
        setContentView(webView)
        webView.loadUrl("https://appassets.androidplatform.net/assets/www/index.html")
    }

    private fun startFloatingCat() {
        if (!Settings.canDrawOverlays(this)) {
            Toast.makeText(
                this,
                "Bitte erlaube \"Über anderen Apps einblenden\" für Kylie.",
                Toast.LENGTH_LONG
            ).show()
            val intent = Intent(
                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                Uri.parse("package:$packageName")
            )
            startActivity(intent)
            return
        }
        val intent = Intent(this, FloatingCatService::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            ContextCompat.startForegroundService(this, intent)
        } else {
            startService(intent)
        }
        overlayRunning = true
        Toast.makeText(this, "Kylie schwebt jetzt auf deinem Bildschirm! 🐾", Toast.LENGTH_SHORT).show()
    }

    private fun stopFloatingCat() {
        stopService(Intent(this, FloatingCatService::class.java))
        overlayRunning = false
        Toast.makeText(this, "Floating-Katze pausiert.", Toast.LENGTH_SHORT).show()
    }

    inner class AndroidBridge {
        @JavascriptInterface
        fun toggleOverlay() {
            runOnUiThread {
                if (overlayRunning || FloatingCatService.isRunning) {
                    stopFloatingCat()
                } else {
                    startFloatingCat()
                }
            }
        }

        @JavascriptInterface
        fun checkForUpdate() {
            UpdateChecker.checkAndPrompt(this@MainActivity)
        }

        @JavascriptInterface
        fun getAppVersion(): String {
            return packageManager.getPackageInfo(packageName, 0).versionName ?: "8.2.0"
        }
    }

    override fun onDestroy() {
        webView.destroy()
        super.onDestroy()
    }
}

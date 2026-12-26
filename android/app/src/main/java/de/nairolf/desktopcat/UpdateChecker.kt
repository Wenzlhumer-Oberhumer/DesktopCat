package de.nairolf.desktopcat

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.core.content.FileProvider
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import kotlin.concurrent.thread

object UpdateChecker {
    private const val LATEST_API =
        "https://api.github.com/repos/Wenzlhumer-Oberhumer/DesktopCat/releases/latest"

    fun checkAndPrompt(activity: Activity) {
        thread {
            try {
                val conn = (URL(LATEST_API).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 8000
                    readTimeout = 8000
                    setRequestProperty("Accept", "application/vnd.github+json")
                    setRequestProperty("User-Agent", "DesktopCat-Android")
                }
                if (conn.responseCode != 200) throw IllegalStateException("HTTP ${conn.responseCode}")
                val body = conn.inputStream.bufferedReader().use { it.readText() }
                val json = JSONObject(body)
                val tag = json.optString("tag_name", "").removePrefix("v")
                val current = activity.packageManager
                    .getPackageInfo(activity.packageName, 0).versionName ?: "0.0.0"

                val assets = json.optJSONArray("assets") ?: return@thread
                var apkUrl: String? = null
                var apkName: String? = null
                var shaUrl: String? = null
                for (i in 0 until assets.length()) {
                    val a = assets.getJSONObject(i)
                    val name = a.optString("name", "")
                    val url = a.optString("browser_download_url", "")
                    if (name.startsWith("DesktopCat-Android-") && name.endsWith(".apk")) {
                        apkName = name
                        apkUrl = url
                    } else if (name.startsWith("DesktopCat-Android-") && name.endsWith(".apk.sha256")) {
                        shaUrl = url
                    }
                }

                activity.runOnUiThread {
                    if (tag.isBlank() || tag == current || apkUrl == null) {
                        Toast.makeText(activity, "Du hast die neueste Version (v$current)!", Toast.LENGTH_SHORT).show()
                        return@runOnUiThread
                    }
                    AlertDialog.Builder(activity)
                        .setTitle("Update v$tag verfügbar")
                        .setMessage("Neue Android-Version herunterladen, SHA-256 prüfen und installieren?")
                        .setPositiveButton("Installieren") { _, _ ->
                            downloadVerifyAndInstall(activity, apkUrl, shaUrl, apkName ?: "DesktopCat.apk")
                        }
                        .setNegativeButton("Später", null)
                        .show()
                }
            } catch (e: Exception) {
                activity.runOnUiThread {
                    Toast.makeText(activity, "Update-Prüfung fehlgeschlagen: ${e.message}", Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    private fun downloadVerifyAndInstall(
        activity: Activity,
        apkUrl: String,
        shaUrl: String?,
        fileName: String
    ) {
        thread {
            try {
                activity.runOnUiThread {
                    Toast.makeText(activity, "Lade Update herunter…", Toast.LENGTH_SHORT).show()
                }
                val dir = File(activity.cacheDir, "updates").apply { mkdirs() }
                val dest = File(dir, fileName)

                URL(apkUrl).openStream().use { input ->
                    dest.outputStream().use { output -> input.copyTo(output) }
                }

                if (!shaUrl.isNullOrBlank()) {
                    val expectedLine = URL(shaUrl).readText().trim()
                    val expected = expectedLine.split(Regex("\\s+")).firstOrNull()?.lowercase() ?: ""
                    val actual = sha256Hex(dest)
                    if (expected.length == 64 && actual != expected) {
                        dest.delete()
                        throw SecurityException("SHA-256 stimmt nicht überein!")
                    }
                }

                val uri: Uri = FileProvider.getUriForFile(
                    activity,
                    "${activity.packageName}.fileprovider",
                    dest
                )
                val install = Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, "application/vnd.android.package-archive")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                activity.runOnUiThread { activity.startActivity(install) }
            } catch (e: Exception) {
                activity.runOnUiThread {
                    Toast.makeText(activity, "Download fehlgeschlagen: ${e.message}", Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    private fun sha256Hex(file: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(8192)
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                md.update(buf, 0, n)
            }
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }
}

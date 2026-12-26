package de.nairolf.desktopcat

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import androidx.core.app.NotificationCompat
import kotlin.math.abs
import kotlin.math.sin

class FloatingCatService : Service() {
    companion object {
        @Volatile
        var isRunning: Boolean = false
        private const val CHANNEL_ID = "desktopcat_overlay"
        private const val NOTIF_ID = 4201
    }

    private lateinit var windowManager: WindowManager
    private lateinit var params: WindowManager.LayoutParams
    private var catView: CatOverlayView? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        isRunning = true
        windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
        startForeground(NOTIF_ID, buildNotification())

        val sizePx = (116 * resources.displayMetrics.density).toInt()
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        } else {
            @Suppress("DEPRECATION")
            WindowManager.LayoutParams.TYPE_PHONE
        }

        params = WindowManager.LayoutParams(
            sizePx,
            sizePx,
            type,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = 80
            y = 320
        }

        val view = CatOverlayView(this)
        var startX = 0
        var startY = 0
        var touchX = 0f
        var touchY = 0f
        var downTime = 0L
        var lastTap = 0L
        var moved = false
        val longPressHandler = Handler(Looper.getMainLooper())
        val dismissRunnable = Runnable {
            if (!moved) {
                stopSelf()
            }
        }

        view.setOnTouchListener { _, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    startX = params.x
                    startY = params.y
                    touchX = event.rawX
                    touchY = event.rawY
                    downTime = SystemClock.uptimeMillis()
                    moved = false
                    longPressHandler.postDelayed(dismissRunnable, 850)
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = (event.rawX - touchX).toInt()
                    val dy = (event.rawY - touchY).toInt()
                    if (abs(dx) > 10 || abs(dy) > 10) {
                        moved = true
                        longPressHandler.removeCallbacks(dismissRunnable)
                    }
                    params.x = startX + dx
                    params.y = startY + dy
                    windowManager.updateViewLayout(view, params)
                    true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    longPressHandler.removeCallbacks(dismissRunnable)
                    if (!moved && SystemClock.uptimeMillis() - downTime < 350) {
                        val now = SystemClock.uptimeMillis()
                        if (now - lastTap < 320) {
                            val open = Intent(this, MainActivity::class.java).apply {
                                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
                            }
                            startActivity(open)
                        } else {
                            view.triggerHeart()
                        }
                        lastTap = now
                    }
                    true
                }
                else -> false
            }
        }

        catView = view
        windowManager.addView(view, params)
    }

    private fun buildNotification(): Notification {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.overlay_channel_name),
                NotificationManager.IMPORTANCE_LOW
            )
            val nm = getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(ch)
        }
        val pi = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(getString(R.string.overlay_notification_title))
            .setContentText(getString(R.string.overlay_notification_text))
            .setContentIntent(pi)
            .setOngoing(true)
            .build()
    }

    override fun onDestroy() {
        isRunning = false
        catView?.let { windowManager.removeView(it) }
        catView = null
        super.onDestroy()
    }

    private class CatOverlayView(context: Context) : View(context) {
        private val furPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#F5EFE6") }
        private val calicoPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#C98B5B") }
        private val earPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#FFADBC") }
        private val inkPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.parseColor("#1D2029")
            strokeWidth = 4f
            style = Paint.Style.FILL
        }
        private val whitePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
        private val heartPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            textSize = 36f
            textAlign = Paint.Align.CENTER
        }
        private var heartUntil = 0L

        fun triggerHeart() {
            heartUntil = SystemClock.uptimeMillis() + 1400L
            invalidate()
        }

        override fun onDraw(canvas: Canvas) {
            super.onDraw(canvas)
            val now = SystemClock.uptimeMillis()
            val t = now / 1000.0
            val bob = (sin(t * 2.8) * 5.0).toFloat()
            val blink = (t % 4.0) > 3.84
            val cx = width / 2f
            val cy = height / 2f + 10f + bob
            val s = width / 120f

            canvas.save()
            canvas.translate(cx, cy)
            canvas.scale(s, s)

            // Body
            canvas.drawOval(RectF(-30f, -2f, 30f, 44f), furPaint)
            // Head
            canvas.drawOval(RectF(-34f, -38f, 34f, 16f), furPaint)
            // Ears
            canvas.drawCircle(-22f, -34f, 11f, furPaint)
            canvas.drawCircle(22f, -34f, 11f, furPaint)
            canvas.drawCircle(-22f, -34f, 6f, earPaint)
            canvas.drawCircle(22f, -34f, 6f, earPaint)
            // Calico patch
            canvas.drawOval(RectF(-30f, -35f, -4f, -15f), calicoPaint)

            // Eyes
            if (blink) {
                canvas.drawLine(-18f, -12f, -8f, -12f, inkPaint)
                canvas.drawLine(8f, -12f, 18f, -12f, inkPaint)
            } else {
                canvas.drawCircle(-13f, -12f, 4.5f, inkPaint)
                canvas.drawCircle(13f, -12f, 4.5f, inkPaint)
                canvas.drawCircle(-11.5f, -13.5f, 1.6f, whitePaint)
                canvas.drawCircle(14.5f, -13.5f, 1.6f, whitePaint)
            }
            // Nose
            canvas.drawCircle(0f, -4f, 3.2f, earPaint)

            canvas.restore()

            if (now < heartUntil) {
                canvas.drawText("💖", cx, 28f * s, heartPaint)
            }
            postInvalidateDelayed(33)
        }
    }
}

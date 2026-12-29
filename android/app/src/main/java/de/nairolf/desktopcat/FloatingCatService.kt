package de.nairolf.desktopcat

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.BitmapFactory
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
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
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
                    if (moved) {
                        if (startX + dx != params.x) view.walk(startX + dx > params.x)
                        params.x = startX + dx
                        params.y = startY + dy
                        keepVisible()
                        windowManager.updateViewLayout(view, params)
                    }
                    true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    longPressHandler.removeCallbacks(dismissRunnable)
                    view.rest()
                    if (event.actionMasked == MotionEvent.ACTION_UP && !moved && SystemClock.uptimeMillis() - downTime < 350) {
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
        keepVisible()
        windowManager.addView(view, params)
    }

    private fun keepVisible() {
        val screen = resources.displayMetrics
        params.x = params.x.coerceIn(0, (screen.widthPixels - params.width).coerceAtLeast(0))
        params.y = params.y.coerceIn(0, (screen.heightPixels - params.height).coerceAtLeast(0))
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        catView?.let {
            keepVisible()
            windowManager.updateViewLayout(it, params)
        }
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
        // The build bundles the PWA and its original Desktop Cat poses.
        private fun pose(name: String) = context.assets.open("www/kylie/$name.png").use {
            requireNotNull(BitmapFactory.decodeStream(it))
        }
        private val idle = pose("portrait")
        private val asleep = pose("pose_sleep_170")
        private val left = pose("pose_walk_left_40")
        private val right = pose("pose_walk_right_40")
        private val pleased = pose("pose_groom_90")
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
            textAlign = Paint.Align.CENTER
        }
        private val bounds = RectF()
        private var current = idle
        private val nap = Runnable { current = asleep; invalidate() }
        private val settle = Runnable { rest() }

        override fun onAttachedToWindow() {
            super.onAttachedToWindow()
            rest()
        }

        override fun onDetachedFromWindow() {
            removeCallbacks(settle)
            removeCallbacks(nap)
            super.onDetachedFromWindow()
        }

        fun rest() {
            removeCallbacks(settle)
            removeCallbacks(nap)
            current = idle
            postDelayed(nap, 45000L)
            invalidate()
        }

        fun walk(toRight: Boolean) {
            removeCallbacks(settle)
            removeCallbacks(nap)
            current = if (toRight) right else left
            invalidate()
        }

        fun triggerHeart() {
            removeCallbacks(nap)
            current = pleased
            postDelayed(settle, 1400L)
            invalidate()
        }

        override fun onDraw(canvas: Canvas) {
            super.onDraw(canvas)
            val scale = minOf(width.toFloat() / current.width, height.toFloat() / current.height)
            val x = (width - current.width * scale) / 2f
            bounds.set(x, height - current.height * scale, width - x, height.toFloat())
            canvas.drawBitmap(current, null, bounds, paint)
            if (current === pleased) {
                paint.textSize = width * 0.18f
                canvas.drawText("💖", width / 2f, paint.textSize, paint)
            }
        }
    }
}

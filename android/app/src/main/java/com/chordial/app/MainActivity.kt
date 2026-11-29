package com.chordial.app

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.PixelFormat
import android.os.Build
import android.os.Bundle
import android.provider.DocumentsContract
import android.view.Choreographer
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import android.widget.Toast
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : Activity(), SurfaceHolder.Callback {
    private lateinit var root: FrameLayout
    private lateinit var surfaceView: SurfaceView
    private lateinit var imeProxy: ImeProxyView
    private val surfaceLocation = IntArray(2)
    private var resumed = false
    private var surfaceAlive = false
    private var frameScheduled = false
    private val choreographer = Choreographer.getInstance()
    private val frameCallback = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            frameScheduled = false
            if (surfaceAlive && resumed) {
                NativeBridge.frame()
                scheduleFrame()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Chordial 输出 SDR。Android 16 可能根据广色域屏幕自动把窗口升级为
        // 10-bit Surface，显式选择默认颜色模式，避免不兼容的 gralloc 格式。
        window.setColorMode(ActivityInfo.COLOR_MODE_DEFAULT)
        // 沉浸式：内容铺满整个屏幕（状态栏/导航栏/刘海之下），由 Rust 侧
        // 读取安全区后给顶栏与底部控件加内边距；系统栏本身保持透明。
        WindowCompat.setDecorFitsSystemWindows(window, false)
        @Suppress("DEPRECATION")
        run {
            window.statusBarColor = Color.TRANSPARENT
            window.navigationBarColor = Color.TRANSPARENT
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
            window.isStatusBarContrastEnforced = false
        }
        WindowInsetsControllerCompat(window, window.decorView).apply {
            systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            // 默认深色主题：浅色图标。
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }
        root = FrameLayout(this)
        surfaceView = SurfaceView(this)
        // Android 16 的广色域窗口可能默认申请 RGBA_10101010；部分 Adreno
        // 设备的 gralloc 并不支持该格式，会导致 Surface 全黑。Chordial 当前
        // 输出 SDR，显式固定为 RGBA8888，避免平台替我们升级像素格式。
        surfaceView.holder.setFormat(PixelFormat.RGBA_8888)
        surfaceView.holder.addCallback(this)
        root.addView(
            surfaceView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        // 承载软键盘 InputConnection 的透明 1x1 视图。
        imeProxy = ImeProxyView(this)
        root.addView(imeProxy, FrameLayout.LayoutParams(1, 1))
        setContentView(root)
        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
            )
            val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
            // 键盘仍然用根 padding 挤压 Surface（gpui 按新高度重排）；
            // 键盘弹出时导航栏被盖住，底部安全区归零，避免重复留白。
            view.setPadding(0, 0, 0, ime.bottom)
            val density = resources.displayMetrics.density.takeIf { it > 0f } ?: 1f
            val bottom = if (ime.bottom > 0) 0f else bars.bottom / density
            NativeBridge.setSafeArea(
                bars.top / density,
                bottom,
                bars.left / density,
                bars.right / density,
            )
            insets
        }
        requestRuntimePermissions()
        startPlaybackService()
        NativeBridge.setStorageDirs(filesDir.absolutePath, cacheDir.absolutePath)
        NativeBridge.start(this)
    }

    /** 由 Rust 侧在主题切换时调用：决定系统栏图标深浅。 */
    fun setSystemBarsDark(dark: Boolean) {
        runOnUiThread {
            WindowInsetsControllerCompat(window, window.decorView).apply {
                isAppearanceLightStatusBars = !dark
                isAppearanceLightNavigationBars = !dark
            }
        }
    }

    override fun onResume() {
        super.onResume()
        resumed = true
        NativeBridge.resume()
        scheduleFrame()
    }

    override fun onPause() {
        resumed = false
        NativeBridge.pause()
        if (frameScheduled) {
            choreographer.removeFrameCallback(frameCallback)
            frameScheduled = false
        }
        super.onPause()
    }

    override fun onDestroy() {
        if (frameScheduled) {
            choreographer.removeFrameCallback(frameCallback)
            frameScheduled = false
        }
        super.onDestroy()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        surfaceAlive = true
        NativeBridge.surfaceCreated(holder.surface)
        scheduleFrame()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        NativeBridge.surfaceChanged(holder.surface, width, height, resources.displayMetrics.density)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        surfaceAlive = false
        NativeBridge.surfaceDestroyed(holder.surface)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.pointerCount == 0) return super.onTouchEvent(event)
        val action = event.actionMasked
        val pointerId = event.getPointerId(0)
        // MotionEvent 坐标相对 Activity 窗口；gpui 的窗口原点在 SurfaceView
        // 左上角（存在状态栏Insets偏移），先换算到 Surface 坐标系。
        surfaceView.getLocationInWindow(surfaceLocation)
        NativeBridge.touch(
            action,
            pointerId,
            event.getX(0) - surfaceLocation[0],
            event.getY(0) - surfaceLocation[1],
            event.getPressure(0),
        )
        return true
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        // 音量键交给系统（AudioService 调整媒体音量），否则会被 gpui 吞掉。
        if (event.keyCode == KeyEvent.KEYCODE_VOLUME_UP ||
            event.keyCode == KeyEvent.KEYCODE_VOLUME_DOWN
        ) {
            return super.dispatchKeyEvent(event)
        }
        if (event.keyCode == KeyEvent.KEYCODE_BACK) {
            if (event.action == KeyEvent.ACTION_DOWN) NativeBridge.back()
            return true
        }
        NativeBridge.key(event.keyCode, event.action, event.metaState)
        return true
    }

    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        NativeBridge.back()
    }

    /** 由 Rust 侧（gpui `update_ime_position` / 失焦帧）调用。 */
    fun setImeVisible(visible: Boolean) {        runOnUiThread {
            val imm = getSystemService(InputMethodManager::class.java) ?: return@runOnUiThread
            if (visible) {
                imeProxy.requestFocus()
                imeProxy.post {
                    if (Build.VERSION.SDK_INT >= 30) {
                        // showSoftInput 在 focus 尚未稳定时会静默失败；
                        // API 30+ 用 WindowInsetsController 更可靠。
                        WindowInsetsControllerCompat(window, imeProxy)
                            .show(WindowInsetsCompat.Type.ime())
                    } else {
                        imm.showSoftInput(imeProxy, InputMethodManager.SHOW_IMPLICIT)
                    }
                }
            } else {
                if (Build.VERSION.SDK_INT >= 30) {
                    WindowInsetsControllerCompat(window, imeProxy)
                        .hide(WindowInsetsCompat.Type.ime())
                } else {
                    imm.hideSoftInputFromWindow(imeProxy.windowToken, 0)
                }
            }
        }
    }

    private fun requestRuntimePermissions() {
        val permissions = buildList {
            if (Build.VERSION.SDK_INT >= 33) {
                add(Manifest.permission.READ_MEDIA_AUDIO)
                add(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                add(Manifest.permission.READ_EXTERNAL_STORAGE)
            }
        }
        val missing = permissions.filter {
            checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isNotEmpty()) {
            requestPermissions(missing.toTypedArray(), PERMISSION_REQUEST)
        }
    }

    /** 由 Rust 侧（空库页的“选择音乐文件夹”）调用：打开 SAF 目录选择器。 */
    fun pickMusicFolder() {
        runOnUiThread {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
                addFlags(
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or
                        Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
                )
            }
            startActivityForResult(intent, PICK_MUSIC_DIR)
        }
    }

    @Deprecated("Activity result API", ReplaceWith("ActivityResultLauncher"))
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK_MUSIC_DIR || resultCode != RESULT_OK) return
        val uri = data?.data ?: return
        runCatching {
            contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }

        // 只支持内部存储（primary）的目录：Document id 形如 "primary:Music/Albums"，
        // 映射到 /storage/emulated/0/Music/Albums。其它 provider 无法用文件路径扫描。
        val docId = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull()
        val relative = docId
            ?.takeIf { it.startsWith("primary:") }
            ?.removePrefix("primary:")
            ?.trim('/')
            .orEmpty()
        if (docId == null || !docId.startsWith("primary:")) {
            Toast.makeText(
                this,
                "暂不支持该位置，请选择内部存储中的目录",
                Toast.LENGTH_LONG,
            ).show()
            return
        }
        val path = if (relative.isEmpty()) {
            "/storage/emulated/0"
        } else {
            "/storage/emulated/0/$relative"
        }
        NativeBridge.addMusicRoot(path)
    }

    /** 后台播放保活：前台服务在应用退到后台后维持进程与音频线程。 */
    private fun startPlaybackService() {
        val intent = Intent(this, PlaybackService::class.java)
        ContextCompat.startForegroundService(this, intent)
    }

    private fun scheduleFrame() {
        if (!frameScheduled && surfaceAlive && resumed) {
            frameScheduled = true
            choreographer.postFrameCallback(frameCallback)
        }
    }

    private companion object {
        const val PERMISSION_REQUEST = 100
        const val PICK_MUSIC_DIR = 101
    }
}

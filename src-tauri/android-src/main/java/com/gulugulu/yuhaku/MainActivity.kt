package com.gulugulu.yuhaku

import android.os.Bundle
import android.view.KeyEvent
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
    }

    // 拦截音量键，阻止系统音量弹窗，注入自定义事件到 WebView
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) {
            when (event.keyCode) {
                KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_VOLUME_UP -> {
                    val direction = if (event.keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) "down" else "up"
                    val webView = findWebView(window.decorView as ViewGroup)
                    webView?.evaluateJavascript(
                        "window.dispatchEvent(new CustomEvent('yuhaku-volume', { detail: '$direction' }));",
                        null
                    )
                    // 返回 true = 按键已消费，系统音量弹窗不会出现
                    return true
                }
            }
        }
        return super.dispatchKeyEvent(event)
    }

    // 递归查找 WebView 实例
    private fun findWebView(viewGroup: ViewGroup): WebView? {
        for (i in 0 until viewGroup.childCount) {
            val child = viewGroup.getChildAt(i)
            if (child is WebView) return child
            if (child is ViewGroup) {
                val found = findWebView(child)
                if (found != null) return found
            }
        }
        return null
    }
}
package com.gulugulu.yuhaku

import android.content.Context
import android.net.Uri
import java.io.File
import java.io.FileOutputStream
import java.io.InputStream

/**
 * 通过 ContentResolver 将 content:// URI 流式拷贝到本地缓存文件。
 *
 * 内存开销恒定为 [bufferSize]（默认 8 KB），无论源文件多大都不会 OOM。
 * 此类被 Rust 侧通过 JNI 静态调用，方法签名不可随意更改。
 */
object ContentUriHelper {
    private const val BUFFER_SIZE = 8192

    /**
     * @param context   Android Context（由 Rust 侧传入 Activity 实例）
     * @param contentUriString  content:// 格式的 URI 字符串
     * @param targetPath        目标文件的绝对路径
     * @return 成功时返回 [targetPath]，失败时抛出 Exception
     */
    @JvmStatic
    fun copyContentUri(
        context: Context,
        contentUriString: String,
        targetPath: String,
    ): String {
        val uri = Uri.parse(contentUriString)
        val targetFile = File(targetPath)

        // 确保父目录存在
        targetFile.parentFile?.mkdirs()

        var inputStream: InputStream? = null
        var outputStream: FileOutputStream? = null

        try {
            inputStream = context.contentResolver.openInputStream(uri)
                ?: throw IllegalStateException("ContentResolver 返回 null，无法打开: $contentUriString")

            outputStream = FileOutputStream(targetFile)
            val buffer = ByteArray(BUFFER_SIZE)

            while (true) {
                val read = inputStream.read(buffer)
                if (read == -1) break
                outputStream.write(buffer, 0, read)
            }

            outputStream.flush()
            return targetPath
        } finally {
            try {
                inputStream?.close()
            } catch (_: Exception) {
            }
            try {
                outputStream?.close()
            } catch (_: Exception) {
            }
        }
    }
}
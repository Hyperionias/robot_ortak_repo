package tr.edu.yildiz.eef.robot_evaluator

import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream

class MainActivity : FlutterActivity() {
    private val channelName = "tr.edu.yildiz.eef.robot_evaluator/pdf_downloader"

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, channelName)
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "savePdfToDownloads" -> {
                        val sourcePath = call.argument<String>("sourcePath")
                        val fileName = call.argument<String>("fileName")
                        if (sourcePath.isNullOrBlank() || fileName.isNullOrBlank()) {
                            result.error("INVALID_ARGS", "sourcePath ve fileName zorunludur.", null)
                            return@setMethodCallHandler
                        }
                        try {
                            val saved = savePdfToDownloads(sourcePath, fileName)
                            result.success(saved)
                        } catch (e: Exception) {
                            result.error("SAVE_FAILED", e.message ?: "PDF kaydedilemedi", null)
                        }
                    }
                    "openContentUri" -> {
                        val uriStr = call.argument<String>("uri")
                        val mimeType = call.argument<String>("mimeType") ?: "application/pdf"
                        if (uriStr.isNullOrBlank()) {
                            result.success(false)
                            return@setMethodCallHandler
                        }
                        result.success(openUri(uriStr, mimeType))
                    }
                    else -> result.notImplemented()
                }
            }
    }

    private fun savePdfToDownloads(sourcePath: String, fileName: String): Map<String, String?> {
        val srcFile = File(sourcePath)
        if (!srcFile.exists()) {
            throw IllegalStateException("Kaynak PDF bulunamadı: $sourcePath")
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, fileName)
                put(MediaStore.Downloads.MIME_TYPE, "application/pdf")
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            val resolver = applicationContext.contentResolver
            val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: throw IllegalStateException("MediaStore Downloads kaydı oluşturulamadı.")
            try {
                resolver.openOutputStream(uri)?.use { out ->
                    FileInputStream(srcFile).use { input ->
                        input.copyTo(out)
                    }
                } ?: throw IllegalStateException("MediaStore çıktı akışı açılamadı.")

                val doneValues = ContentValues().apply {
                    put(MediaStore.Downloads.IS_PENDING, 0)
                }
                resolver.update(uri, doneValues, null, null)
                return mapOf(
                    "fileName" to fileName,
                    "savedPath" to "İndirilenler/$fileName",
                    "contentUri" to uri.toString(),
                )
            } catch (e: Exception) {
                resolver.delete(uri, null, null)
                throw e
            }
        } else {
            @Suppress("DEPRECATION")
            val publicDir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
            val targetDir = try {
                if (!publicDir.exists()) publicDir.mkdirs()
                if (publicDir.canWrite()) publicDir else getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: filesDir
            } catch (_: SecurityException) {
                getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: filesDir
            }
            if (!targetDir.exists()) targetDir.mkdirs()
            val destFile = File(targetDir, fileName)
            FileInputStream(srcFile).use { input ->
                FileOutputStream(destFile).use { out ->
                    input.copyTo(out)
                }
            }
            return mapOf(
                "fileName" to fileName,
                "savedPath" to destFile.absolutePath,
                "contentUri" to null,
            )
        }
    }

    private fun openUri(uriStr: String, mimeType: String): Boolean {
        return try {
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(Uri.parse(uriStr), mimeType)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            startActivity(intent)
            true
        } catch (_: Exception) {
            false
        }
    }
}

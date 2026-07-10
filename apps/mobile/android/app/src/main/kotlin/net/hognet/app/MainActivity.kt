package net.hognet.app

import android.content.Intent
import android.media.AudioAttributes
import android.media.Ringtone
import android.media.RingtoneManager
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import io.flutter.embedding.android.FlutterFragmentActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.io.IOException
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException

class MainActivity : FlutterFragmentActivity() {
    private var pendingShare: Map<String, Any?>? = null
    private var shareChannel: MethodChannel? = null
    private var callSoundsChannel: MethodChannel? = null
    private var systemRingtone: Ringtone? = null
    private val shareCopyExecutor: ExecutorService = Executors.newSingleThreadExecutor()

    companion object {
        private const val MAX_FILE_TRANSFER_BYTES = 100L * 1024L * 1024L
        private const val COPY_BUFFER_SIZE = 8 * 1024
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pendingShare = parseShareIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        val share = parseShareIntent(intent)
        if (share != null) {
            val channel = shareChannel
            if (channel != null) {
                if (pendingShare == share) {
                    pendingShare = null
                }
                channel.invokeMethod("shareReceived", share)
            } else {
                pendingShare = share
            }
        }
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        shareChannel = MethodChannel(
            flutterEngine.dartExecutor.binaryMessenger,
            "hognet/share_intent"
        )
        shareChannel!!.setMethodCallHandler { call, result ->
            when (call.method) {
                "takeInitialShare" -> {
                    val value = pendingShare
                    pendingShare = null
                    result.success(value)
                }
                "copySharedUriToCache" -> {
                    copySharedUriToCache(call.arguments, result)
                }
                else -> result.notImplemented()
            }
        }
        callSoundsChannel = MethodChannel(
            flutterEngine.dartExecutor.binaryMessenger,
            "hognet/call_sounds"
        )
        callSoundsChannel!!.setMethodCallHandler { call, result ->
            when (call.method) {
                "playSystemRingtone" -> playSystemRingtone(result)
                "stopSystemRingtone" -> {
                    stopSystemRingtone()
                    result.success(null)
                }
                else -> result.notImplemented()
            }
        }
    }

    override fun onDestroy() {
        stopSystemRingtone()
        shareCopyExecutor.shutdownNow()
        super.onDestroy()
    }

    private fun playSystemRingtone(result: MethodChannel.Result) {
        try {
            stopSystemRingtone()
            val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
                ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION)
            if (uri == null) {
                result.error("no_ringtone", "No system ringtone is configured", null)
                return
            }

            val ringtone = RingtoneManager.getRingtone(applicationContext, uri)
            if (ringtone == null) {
                result.error("no_ringtone", "System ringtone could not be loaded", null)
                return
            }

            ringtone.audioAttributes = AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build()
            ringtone.play()
            systemRingtone = ringtone
            result.success(null)
        } catch (error: Exception) {
            result.error(
                "ringtone_failed",
                error.message ?: "System ringtone playback failed",
                null
            )
        }
    }

    private fun stopSystemRingtone() {
        try {
            systemRingtone?.stop()
        } catch (ignored: Exception) {
            // Ringtone playback is best-effort; teardown must continue.
        } finally {
            systemRingtone = null
        }
    }

    private fun parseShareIntent(intent: Intent?): Map<String, Any?>? {
        if (intent == null) return null
        val action = intent.action
        if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return null
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)
        val uris = mutableListOf<Map<String, Any?>>()

        if (action == Intent.ACTION_SEND) {
            intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)?.let { uri ->
                addSupportedSharedUri(uri, uris)
            }
        } else {
            intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
                ?.forEach { uri -> addSupportedSharedUri(uri, uris) }
        }

        if (text.isNullOrBlank() && uris.isEmpty()) return null
        return mapOf("text" to text, "uris" to uris)
    }

    private fun addSupportedSharedUri(uri: Uri, uris: MutableList<Map<String, Any?>>) {
        if (uri.scheme == "content") {
            uris.add(uriMap(uri))
        }
    }

    private fun uriMap(uri: Uri): Map<String, Any?> {
        val resolver = contentResolver
        var type: String? = null
        var name: String? = null
        var size: Long? = null

        try {
            type = resolver.getType(uri)
        } catch (ignored: Exception) {
            type = null
        }

        try {
            resolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null,
                null,
                null
            )?.use { cursor ->
                val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                if (cursor.moveToFirst()) {
                    if (nameIndex >= 0) name = cursor.getString(nameIndex)
                    if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) size = cursor.getLong(sizeIndex)
                }
            }
        } catch (ignored: Exception) {
            name = null
            size = null
        }

        return mapOf(
            "uri" to uri.toString(),
            "displayName" to name,
            "mimeType" to type,
            "sizeBytes" to size
        )
    }

    private fun copySharedUriToCache(arguments: Any?, result: MethodChannel.Result) {
        val args = arguments as? Map<*, *>
        if (args == null) {
            result.error("invalid_args", "copySharedUriToCache expects a map", null)
            return
        }

        val uriText = args["uri"] as? String
        if (uriText.isNullOrBlank()) {
            result.error("invalid_args", "Shared URI is required", null)
            return
        }

        val uri = try {
            Uri.parse(uriText)
        } catch (error: Exception) {
            result.error("invalid_args", "Shared URI is invalid", null)
            return
        }

        if (uri.scheme != "content") {
            result.error("unsupported_uri", "Only content:// shared file URIs are supported", null)
            return
        }

        val maxBytesValue = args["maxBytes"]
        val maxBytes = when (maxBytesValue) {
            null -> MAX_FILE_TRANSFER_BYTES
            is Number -> maxBytesValue.toLong().coerceAtMost(MAX_FILE_TRANSFER_BYTES)
            else -> {
                result.error("invalid_args", "maxBytes must be a number", null)
                return
            }
        }
        if (maxBytes < 0) {
            result.error("invalid_args", "maxBytes must be non-negative", null)
            return
        }

        val displayName = sanitizeSharedFileName(
            args["displayName"] as? String ?: "shared-file"
        )
        val providedMimeType = args["mimeType"] as? String
        try {
            shareCopyExecutor.execute {
                copySharedUriToCacheInBackground(
                    uri,
                    displayName,
                    providedMimeType,
                    maxBytes,
                    result
                )
            }
        } catch (error: RejectedExecutionException) {
            result.error("copy_failed", "Shared file copy service is unavailable", null)
        }
    }

    private fun copySharedUriToCacheInBackground(
        uri: Uri,
        displayName: String,
        providedMimeType: String?,
        maxBytes: Long,
        result: MethodChannel.Result
    ) {
        var output: File? = null
        try {
            val mimeType = providedMimeType?.takeIf { it.isNotBlank() }
                ?: try {
                    contentResolver.getType(uri)
                } catch (ignored: Exception) {
                    null
                }
                ?: "application/octet-stream"

            val outputFile = File.createTempFile(
                "shared-",
                "-$displayName",
                cacheDir
            )
            output = outputFile

            val copiedBytes = copyContentUriToFile(uri, outputFile, maxBytes)

            runOnUiThread {
                result.success(
                    mapOf(
                        "path" to outputFile.absolutePath,
                        "displayName" to displayName,
                        "mimeType" to mimeType,
                        "sizeBytes" to copiedBytes
                    )
                )
            }
        } catch (error: SharedCopyTooLargeException) {
            output?.delete()
            runOnUiThread {
                result.error(
                    "size_limit_exceeded",
                    "Shared files cannot exceed 100 MB total",
                    null
                )
            }
        } catch (error: Exception) {
            output?.delete()
            runOnUiThread {
                result.error(
                    "copy_failed",
                    error.message ?: "Shared file could not be copied",
                    null
                )
            }
        }
    }

    private fun copyContentUriToFile(uri: Uri, output: File, maxBytes: Long): Long {
        val input = contentResolver.openInputStream(uri)
            ?: throw IOException("Cannot open shared URI")
        var copiedBytes = 0L
        val buffer = ByteArray(COPY_BUFFER_SIZE)

        input.use { inputStream ->
            output.outputStream().use { outputStream ->
                while (true) {
                    val read = inputStream.read(buffer)
                    if (read == -1) {
                        break
                    }
                    if (copiedBytes + read > maxBytes) {
                        throw SharedCopyTooLargeException()
                    }
                    outputStream.write(buffer, 0, read)
                    copiedBytes += read
                }
                outputStream.flush()
            }
        }

        return copiedBytes
    }

    private class SharedCopyTooLargeException : IOException()

    private fun sanitizeSharedFileName(name: String): String {
        val sanitized = name
            .map { character ->
                if (character == '/' || character == '\\' || character.code == 0) {
                    '_'
                } else {
                    character
                }
            }
            .joinToString("")
            .trim()
            .trim('.')
            .take(120)

        return sanitized.ifBlank { "shared-file" }
    }
}

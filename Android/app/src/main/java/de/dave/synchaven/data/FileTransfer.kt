package de.dave.synchaven.data

import android.content.Context
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.util.Base64
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

/** Longest side of a contact photo (as in the backend) */
private const val MAX_PHOTO_SIDE = 720

/** A file chosen by the user could not be opened. */
class FileAccessException(val write: Boolean) : IOException(if (write) "cannot write file" else "cannot read file")

/** Reads and writes files chosen by the user (Storage Access Framework) for import and export. */
class FileTransfer(context: Context) {
    private val resolver = context.applicationContext.contentResolver

    suspend fun readText(uri: Uri): String = withContext(Dispatchers.IO) {
        resolver.openInputStream(uri)?.use { it.readBytes().toString(Charsets.UTF_8) }
            ?: throw FileAccessException(write = false)
    }

    /** Image as a data: URL for a contact photo, upright and scaled down (the server rejects large files). */
    suspend fun readPhoto(uri: Uri): String = withContext(Dispatchers.IO) {
        val bitmap = try {
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri)) { decoder, info, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val scale = MAX_PHOTO_SIDE.toFloat() / maxOf(info.size.width, info.size.height)
                if (scale < 1f) {
                    decoder.setTargetSize(
                        (info.size.width * scale).roundToInt().coerceAtLeast(1),
                        (info.size.height * scale).roundToInt().coerceAtLeast(1),
                    )
                }
            }
        } catch (_: IOException) {
            throw FileAccessException(write = false)
        }
        // JPEG has no transparency
        val (format, mime) =
            if (bitmap.hasAlpha()) Bitmap.CompressFormat.PNG to "image/png" else Bitmap.CompressFormat.JPEG to "image/jpeg"
        val out = ByteArrayOutputStream()
        bitmap.compress(format, 85, out)
        "data:$mime;base64," + Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
    }

    suspend fun writeText(uri: Uri, text: String) = withContext(Dispatchers.IO) {
        resolver.openOutputStream(uri, "wt")?.use { it.write(text.toByteArray(Charsets.UTF_8)) }
            ?: throw FileAccessException(write = true)
    }
}

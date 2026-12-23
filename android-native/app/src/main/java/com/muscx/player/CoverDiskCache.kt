package com.muscx.player

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.File
import java.security.MessageDigest

/**
 * Bounded disk cache for cover artwork bytes (`cacheDir/covers`, max 100 MB).
 *
 * Uses SHA-256 filenames so opaque OpenSubsonic cover IDs are always filesystem-safe.
 * Oldest-accessed files are evicted when total size exceeds [maxBytes].
 */
class CoverDiskCache(context: Context, private val maxBytes: Long = 100L * 1024 * 1024) {
    private val dir = File(context.applicationContext.cacheDir, "covers").apply { mkdirs() }
    private val lock = Any()

    private fun fileFor(coverId: String): File {
        val digest = MessageDigest.getInstance("SHA-256").digest(coverId.toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02x".format(it) }
        return File(dir, "$hex.img")
    }

    fun get(coverId: String): ByteArray? {
        if (coverId.isBlank()) return null
        val file = fileFor(coverId)
        return runCatching {
            synchronized(lock) {
                if (!file.exists() || file.length() == 0L) return null
                file.setLastModified(System.currentTimeMillis())
                file.readBytes()
            }
        }
            .getOrNull()
    }

    fun put(coverId: String, bytes: ByteArray) {
        if (coverId.isBlank() || bytes.isEmpty()) return
        runCatching {
            synchronized(lock) {
                if (!dir.exists()) dir.mkdirs()
                val dest = fileFor(coverId)
                val tmp = File(dir, "${dest.name}.tmp")
                tmp.writeBytes(bytes)
                if (!tmp.renameTo(dest)) {
                    dest.writeBytes(bytes)
                    tmp.delete()
                }
                trimIfNeeded()
            }
        }
    }

    fun clear() {
        runCatching {
            synchronized(lock) {
                dir.listFiles()?.forEach { it.delete() }
            }
        }
    }

    private fun trimIfNeeded() {
        val files = dir.listFiles()?.filter { it.isFile && !it.name.endsWith(".tmp") } ?: return
        var total = files.sumOf { it.length() }
        if (total <= maxBytes) return
        val target = (maxBytes * 8L) / 10L
        files.sortedBy { it.lastModified() }.forEach { file ->
            if (total <= target) return
            val len = file.length()
            if (file.delete()) total -= len
        }
    }

    companion object {
        /** Decode cover bytes downsampled to at most [maxDimensionPx] to keep RAM usage low. */
        fun decodeSampled(bytes: ByteArray, maxDimensionPx: Int = 512): Bitmap? {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            var sample = 1
            val longest = maxOf(bounds.outWidth, bounds.outHeight)
            if (longest > maxDimensionPx) {
                while ((longest / (sample * 2)) >= maxDimensionPx) {
                    sample *= 2
                }
            }
            val opts = BitmapFactory.Options().apply { inSampleSize = sample }
            return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
        }
    }
}

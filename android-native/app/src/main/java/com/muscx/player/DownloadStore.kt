package com.muscx.player

import android.content.Context
import android.net.Uri
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.CancellationException
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import okhttp3.Call
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import uniffi.muscx_ffi.FfiArtistCredit
import uniffi.muscx_ffi.FfiTrack

/**
 * Manages offline audio downloads in app-private storage (`filesDir/downloads`), namespaced by
 * server/account when an `accountKey` is supplied and guarded by a monotonic generation counter so
 * cancelled or signed-out downloads can never commit after [invalidate] or [clear].
 *
 * Stores only audio bytes and track metadata — never OpenSubsonic credentials or URLs.
 */
class DownloadStore(context: Context) {
    private val rootDir = File(context.applicationContext.filesDir, "downloads").apply { mkdirs() }
    private val lock = Any()
    private val generation = AtomicLong(0L)
    private val pendingClear = AtomicBoolean(false)
    private val http =
        OkHttpClient.Builder()
            .connectTimeout(20, TimeUnit.SECONDS)
            .readTimeout(120, TimeUnit.SECONDS)
            .build()

    init {
        synchronized(lock) { cleanOrphanedTempFilesLocked(rootDir) }
    }

    fun currentGeneration(): Long = generation.get()

    /**
     * Synchronously invalidates every in-flight download commit and marks storage to be wiped
     * before the next download starts (or when [clear] runs on an I/O thread).
     */
    fun invalidate(): Long =
        synchronized(lock) {
            pendingClear.set(true)
            generation.incrementAndGet()
        }

    private fun sha256Hex(value: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(value.toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }

    private fun dirFor(accountKey: String?): File =
        if (accountKey.isNullOrBlank()) rootDir
        else File(rootDir, "acct_${sha256Hex(accountKey).take(16)}")

    private fun fileFor(trackId: String, accountKey: String? = null): File =
        File(dirFor(accountKey), "${sha256Hex(trackId)}.audio")

    private fun indexFileFor(accountKey: String? = null): File =
        File(dirFor(accountKey), "index.json")

    fun isDownloaded(trackId: String, accountKey: String? = null): Boolean =
        synchronized(lock) {
            if (pendingClear.get()) return false
            val f = fileFor(trackId, accountKey)
            f.exists() && f.length() > 0L
        }

    fun localUri(trackId: String, accountKey: String? = null): Uri? =
        synchronized(lock) {
            if (pendingClear.get()) return null
            val f = fileFor(trackId, accountKey)
            if (f.exists() && f.length() > 0L) Uri.fromFile(f) else null
        }

    fun totalBytes(accountKey: String? = null): Long =
        synchronized(lock) {
            if (pendingClear.get()) return 0L
            val target = dirFor(accountKey)
            if (!target.exists()) return 0L
            target
                .walkTopDown()
                .filter { it.isFile && it.name.endsWith(".audio") }
                .sumOf { it.length() }
        }

    fun tempBytes(): Long =
        synchronized(lock) {
            if (!rootDir.exists()) return 0L
            rootDir
                .walkTopDown()
                .filter { it.isFile && it.name.endsWith(".tmp") }
                .sumOf { it.length() }
        }

    fun listTracks(accountKey: String? = null): List<FfiTrack> {
        synchronized(lock) {
            if (pendingClear.get()) return emptyList()
            val indexFile = indexFileFor(accountKey)
            return readIndexLocked(indexFile).filter { track ->
                val f = fileFor(track.id, accountKey)
                f.exists() && f.length() > 0L
            }
        }
    }

    fun download(
        track: FfiTrack,
        url: String,
        accountKey: String? = null,
        expectedGeneration: Long = currentGeneration(),
        onCall: (Call) -> Unit = {},
        isCancelled: () -> Boolean = { false },
        onProgress: (bytesRead: Long, totalBytes: Long) -> Unit = { _, _ -> },
    ): Result<Unit> = runCatching {
        synchronized(lock) {
            if (generation.get() != expectedGeneration || isCancelled()) {
                throw CancellationException("Download cancelled")
            }
            if (pendingClear.getAndSet(false)) {
                deleteRecursiveLocked(rootDir, deleteRoot = false)
            }
        }
        val targetDir = dirFor(accountKey).apply { mkdirs() }
        val dest = fileFor(track.id, accountKey)
        val indexFile = indexFileFor(accountKey)
        val tmp = File(targetDir, "${dest.name}.tmp")
        var committed = false
        try {
            val request = Request.Builder().url(url).build()
            val call = http.newCall(request)
            onCall(call)
            call.execute().use { response ->
                if (!response.isSuccessful) {
                    error("Server returned HTTP ${response.code}")
                }
                val body = response.body ?: error("Empty download response")
                val total = body.contentLength().coerceAtLeast(-1L)
                var readTotal = 0L
                var lastReportMs = 0L
                val buf = ByteArray(16 * 1024)
                body.byteStream().use { input ->
                    tmp.outputStream().use { output ->
                        while (true) {
                            if (isCancelled() || generation.get() != expectedGeneration) {
                                throw CancellationException("Download cancelled")
                            }
                            val n = input.read(buf)
                            if (n < 0) break
                            output.write(buf, 0, n)
                            readTotal += n
                            val now = System.currentTimeMillis()
                            if (now - lastReportMs >= 150L || (total > 0L && readTotal >= total)) {
                                lastReportMs = now
                                onProgress(readTotal, total)
                            }
                        }
                    }
                }
            }
            if (tmp.length() == 0L) {
                error("Downloaded file was empty")
            }
            synchronized(lock) {
                if (isCancelled() || generation.get() != expectedGeneration) {
                    throw CancellationException("Download cancelled")
                }
                if (!targetDir.exists()) targetDir.mkdirs()
                if (!tmp.renameTo(dest)) {
                    tmp.copyTo(dest, overwrite = true)
                    tmp.delete()
                }
                val existing =
                    readIndexLocked(indexFile).filter { it.id != track.id }.toMutableList()
                existing.add(0, track)
                writeIndexLocked(indexFile, existing)
                committed = true
            }
        } finally {
            if (!committed) {
                tmp.delete()
            }
        }
    }

    fun remove(trackId: String, accountKey: String? = null) {
        synchronized(lock) {
            fileFor(trackId, accountKey).delete()
            val indexFile = indexFileFor(accountKey)
            val updated = readIndexLocked(indexFile).filter { it.id != trackId }
            writeIndexLocked(indexFile, updated)
        }
    }

    fun clear(onlyIfPendingClear: Boolean = false) {
        synchronized(lock) {
            if (!onlyIfPendingClear) {
                generation.incrementAndGet()
                deleteRecursiveLocked(rootDir, deleteRoot = false)
                pendingClear.set(false)
            } else if (pendingClear.getAndSet(false)) {
                deleteRecursiveLocked(rootDir, deleteRoot = false)
            }
        }
    }

    private fun cleanOrphanedTempFilesLocked(dir: File) {
        if (!dir.exists()) return
        dir.walkBottomUp().filter { it.isFile && it.name.endsWith(".tmp") }.forEach { it.delete() }
    }

    private fun deleteRecursiveLocked(target: File, deleteRoot: Boolean) {
        if (!target.exists()) return
        target.listFiles()?.forEach { child ->
            if (child.isDirectory) deleteRecursiveLocked(child, deleteRoot = true)
            else child.delete()
        }
        if (deleteRoot) target.delete()
    }

    private fun readIndexLocked(indexFile: File): List<FfiTrack> {
        if (!indexFile.exists() || indexFile.length() == 0L) return emptyList()
        return runCatching {
            val arr = JSONArray(indexFile.readText())
            (0 until arr.length()).mapNotNull { i ->
                val obj = arr.optJSONObject(i) ?: return@mapNotNull null
                val creditsArr = obj.optJSONArray("artists")
                val credits =
                    if (creditsArr != null) {
                        (0 until creditsArr.length()).mapNotNull { j ->
                            val c = creditsArr.optJSONObject(j) ?: return@mapNotNull null
                            FfiArtistCredit(c.optString("id"), c.optString("name"))
                        }
                    } else {
                        emptyList()
                    }
                FfiTrack(
                    id = obj.optString("id"),
                    title = obj.optString("title"),
                    artist = obj.optString("artist"),
                    artistId = obj.optString("artistId"),
                    artists = credits,
                    album = obj.optString("album"),
                    albumId = obj.optString("albumId"),
                    duration = obj.optLong("duration", 0L).coerceAtLeast(0L).toUInt(),
                    track = obj.optLong("track", 0L).coerceAtLeast(0L).toUInt(),
                    discNumber = obj.optLong("discNumber", 0L).coerceAtLeast(0L).toUInt(),
                    coverArt = obj.optString("coverArt"),
                    suffix = obj.optString("suffix"),
                    contentType = obj.optString("contentType"),
                    bitRate = obj.optLong("bitRate", 0L).coerceAtLeast(0L).toUInt(),
                    bitDepth = obj.optLong("bitDepth", 0L).coerceAtLeast(0L).toUInt(),
                    samplingRate = obj.optLong("samplingRate", 0L).coerceAtLeast(0L).toUInt(),
                    size = obj.optLong("size", 0L).coerceAtLeast(0L).toULong(),
                    starred = obj.optString("starred"),
                    userRating = obj.optInt("userRating", 0).coerceIn(0, 5).toUByte(),
                )
            }
        }
            .getOrDefault(emptyList())
    }

    private fun writeIndexLocked(indexFile: File, tracks: List<FfiTrack>) {
        val parent = indexFile.parentFile ?: rootDir
        if (!parent.exists()) parent.mkdirs()
        val arr = JSONArray()
        tracks.forEach { t ->
            val credits = JSONArray()
            t.artists.forEach { c ->
                credits.put(JSONObject().put("id", c.id).put("name", c.name))
            }
            arr.put(
                JSONObject()
                    .put("id", t.id)
                    .put("title", t.title)
                    .put("artist", t.artist)
                    .put("artistId", t.artistId)
                    .put("artists", credits)
                    .put("album", t.album)
                    .put("albumId", t.albumId)
                    .put("duration", t.duration.toLong())
                    .put("track", t.track.toLong())
                    .put("discNumber", t.discNumber.toLong())
                    .put("coverArt", t.coverArt)
                    .put("suffix", t.suffix)
                    .put("contentType", t.contentType)
                    .put("bitRate", t.bitRate.toLong())
                    .put("bitDepth", t.bitDepth.toLong())
                    .put("samplingRate", t.samplingRate.toLong())
                    .put("size", t.size.toLong())
                    .put("starred", t.starred)
                    .put("userRating", t.userRating.toInt())
            )
        }
        val tmp = File(parent, "${indexFile.name}.tmp")
        try {
            tmp.writeText(arr.toString())
            if (!tmp.renameTo(indexFile)) {
                indexFile.writeText(arr.toString())
            }
        } finally {
            tmp.delete()
        }
    }
}

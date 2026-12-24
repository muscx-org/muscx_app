package com.muscx.player

import android.content.Context
import android.net.Uri
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.CancellationException
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import uniffi.muscx_ffi.FfiArtistCredit
import uniffi.muscx_ffi.FfiTrack

/**
 * Manages offline audio downloads in app-private storage (`filesDir/downloads`).
 *
 * Stores only audio bytes and track metadata — never OpenSubsonic credentials or URLs.
 */
class DownloadStore(context: Context) {
    private val dir = File(context.applicationContext.filesDir, "downloads").apply { mkdirs() }
    private val indexFile = File(dir, "index.json")
    private val lock = Any()
    private val http =
        OkHttpClient.Builder()
            .connectTimeout(20, TimeUnit.SECONDS)
            .readTimeout(120, TimeUnit.SECONDS)
            .build()

    private fun fileFor(trackId: String): File {
        val digest = MessageDigest.getInstance("SHA-256").digest(trackId.toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02x".format(it) }
        return File(dir, "$hex.audio")
    }

    fun isDownloaded(trackId: String): Boolean {
        val f = fileFor(trackId)
        return f.exists() && f.length() > 0L
    }

    fun localUri(trackId: String): Uri? {
        val f = fileFor(trackId)
        return if (f.exists() && f.length() > 0L) Uri.fromFile(f) else null
    }

    fun totalBytes(): Long =
        synchronized(lock) {
            dir.listFiles()?.filter { it.isFile && it.name.endsWith(".audio") }?.sumOf { it.length() }
                ?: 0L
        }

    fun listTracks(): List<FfiTrack> {
        synchronized(lock) {
            return readIndexLocked().filter { isDownloaded(it.id) }
        }
    }

    fun download(
        track: FfiTrack,
        url: String,
        onCall: (Call) -> Unit = {},
        isCancelled: () -> Boolean = { false },
        onProgress: (bytesRead: Long, totalBytes: Long) -> Unit = { _, _ -> },
    ): Result<Unit> = runCatching {
        if (!dir.exists()) dir.mkdirs()
        val dest = fileFor(track.id)
        val tmp = File(dir, "${dest.name}.tmp")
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
                        if (isCancelled()) {
                            tmp.delete()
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
        if (isCancelled()) {
            tmp.delete()
            throw CancellationException("Download cancelled")
        }
        if (tmp.length() == 0L) {
            tmp.delete()
            error("Downloaded file was empty")
        }
        if (!tmp.renameTo(dest)) {
            tmp.copyTo(dest, overwrite = true)
            tmp.delete()
        }
        synchronized(lock) {
            val existing = readIndexLocked().filter { it.id != track.id }.toMutableList()
            existing.add(0, track)
            writeIndexLocked(existing)
        }
    }

    fun remove(trackId: String) {
        synchronized(lock) {
            fileFor(trackId).delete()
            val updated = readIndexLocked().filter { it.id != trackId }
            writeIndexLocked(updated)
        }
    }

    fun clear() {
        synchronized(lock) {
            dir.listFiles()?.forEach { it.delete() }
        }
    }

    private fun readIndexLocked(): List<FfiTrack> {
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

    private fun writeIndexLocked(tracks: List<FfiTrack>) {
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
        val tmp = File(dir, "index.json.tmp")
        tmp.writeText(arr.toString())
        if (!tmp.renameTo(indexFile)) {
            indexFile.writeText(arr.toString())
            tmp.delete()
        }
    }
}

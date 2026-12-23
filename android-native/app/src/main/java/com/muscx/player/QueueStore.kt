package com.muscx.player

import android.content.Context
import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import uniffi.muscx_ffi.FfiArtistCredit
import uniffi.muscx_ffi.FfiTrack

/**
 * Local queue persistence stored in app-private `filesDir/local_queue.json`.
 *
 * Stores only track metadata and playback position — never credentials or stream URLs — so cold
 * launches restore where the user left off even when offline or without server queue sync.
 */
class QueueStore(context: Context) {
    private val file = File(context.applicationContext.filesDir, "local_queue.json")
    private val lock = Any()

    data class Snapshot(
        val tracks: List<FfiTrack>,
        val currentIndex: Int,
        val positionMs: Long,
        val shuffle: Boolean,
        val repeat: String,
    )

    fun save(snapshot: Snapshot) {
        runCatching {
            val tracksArr = JSONArray()
            snapshot.tracks.forEach { t ->
                val credits = JSONArray()
                t.artists.forEach { c ->
                    credits.put(JSONObject().put("id", c.id).put("name", c.name))
                }
                tracksArr.put(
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
            val root =
                JSONObject()
                    .put("tracks", tracksArr)
                    .put("currentIndex", snapshot.currentIndex)
                    .put("positionMs", snapshot.positionMs)
                    .put("shuffle", snapshot.shuffle)
                    .put("repeat", snapshot.repeat)
                    .put("savedAtMs", System.currentTimeMillis())
            synchronized(lock) {
                val tmp = File(file.parentFile, "${file.name}.tmp")
                tmp.writeText(root.toString())
                if (!tmp.renameTo(file)) {
                    file.writeText(root.toString())
                    tmp.delete()
                }
            }
        }
    }

    fun load(): Snapshot? {
        return runCatching {
            val text =
                synchronized(lock) {
                    if (!file.exists() || file.length() == 0L) return null
                    file.readText()
                }
            val root = JSONObject(text)
            val arr = root.optJSONArray("tracks") ?: return null
            if (arr.length() == 0) return null
            val tracks = ArrayList<FfiTrack>(arr.length())
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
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
                tracks.add(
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
                )
            }
            if (tracks.isEmpty()) return null
            val idx = root.optInt("currentIndex", 0).coerceIn(0, tracks.lastIndex)
            val pos = root.optLong("positionMs", 0L).coerceAtLeast(0L)
            val shuffle = root.optBoolean("shuffle", false)
            val repeat = root.optString("repeat", "off").takeIf { it in listOf("off", "all", "one") } ?: "off"
            Snapshot(tracks, idx, pos, shuffle, repeat)
        }
            .getOrNull()
    }

    fun clear() {
        runCatching {
            synchronized(lock) {
                file.delete()
            }
        }
    }
}

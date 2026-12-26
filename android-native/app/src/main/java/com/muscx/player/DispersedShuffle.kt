package com.muscx.player

import java.util.TreeMap
import uniffi.muscx_ffi.FfiTrack

/**
 * Balanced / dispersed shuffle matching `muscx_core::shuffle` (Martin Fiedler's algorithm).
 *
 * Groups tracks by artist (falling back to album when artist is blank), runs Fisher-Yates inside
 * each bucket, spaces each bucket's `k` tracks along `[0.0, 1.0)` at intervals of `1 / k` with a
 * random starting phase and bounded jitter, then sorts across all buckets by timeline position.
 */
object DispersedShuffle {
    private class SplitMix64(private var state: Long) {
        fun nextULong(): ULong {
            state += -0x61C8864680B583EB // 0x9E3779B97F4A7C15
            var z = state.toULong()
            z = (z xor (z shr 30)) * 0xBF58476D1CE4E5B9UL
            z = (z xor (z shr 27)) * 0x94D049BB133111EBUL
            return z xor (z shr 31)
        }

        fun nextDouble(): Double {
            val top53 = (nextULong() shr 11).toLong()
            return top53.toDouble() * (1.0 / (1L shl 53).toDouble())
        }
    }

    private data class Placed(val position: Double, val tie: ULong, val index: Int)

    fun bucketKey(track: FfiTrack): String {
        val artistId = track.artistId.trim()
        if (artistId.isNotEmpty()) return "id:${artistId.lowercase()}"
        val artist = track.artist.trim()
        if (artist.isNotEmpty()) return "ar:${artist.lowercase()}"
        val albumId = track.albumId.trim()
        if (albumId.isNotEmpty()) return "al:${albumId.lowercase()}"
        val album = track.album.trim()
        if (album.isNotEmpty()) return "ab:${album.lowercase()}"
        return "__unknown__"
    }

    fun indices(keys: List<String>, seed: Long = System.nanoTime()): List<Int> {
        val n = keys.size
        if (n <= 1) return (0 until n).toList()
        val rng = SplitMix64(seed)
        val buckets = TreeMap<String, MutableList<Int>>()
        keys.forEachIndexed { idx, key ->
            buckets.getOrPut(key) { mutableListOf() }.add(idx)
        }
        val placed = ArrayList<Placed>(n)
        for (bucket in buckets.values) {
            // Fisher-Yates shuffle inside each artist bucket.
            for (i in bucket.size - 1 downTo 1) {
                val j = (rng.nextULong() % (i + 1).toULong()).toInt()
                val tmp = bucket[i]
                bucket[i] = bucket[j]
                bucket[j] = tmp
            }
            val k = bucket.size
            val interval = 1.0 / k.toDouble()
            val phase = rng.nextDouble() * interval
            val maxJitter = interval * 0.28
            for (slot in bucket.indices) {
                val jitter = (rng.nextDouble() - 0.5) * 2.0 * maxJitter
                val raw = phase + slot.toDouble() * interval + jitter
                val wrapped = ((raw % 1.0) + 1.0) % 1.0
                val tie = rng.nextULong()
                placed.add(Placed(wrapped, tie, bucket[slot]))
            }
        }
        placed.sortWith(
            compareBy<Placed>({ it.position }, { it.tie }, { it.index })
        )
        return placed.map { it.index }
    }

    fun shuffle(tracks: List<FfiTrack>, seed: Long = System.nanoTime()): List<FfiTrack> {
        if (tracks.size <= 1) return tracks
        val keys = tracks.map { bucketKey(it) }
        return indices(keys, seed).map { tracks[it] }
    }
}

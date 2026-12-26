package com.muscx.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.muscx_ffi.FfiTrack

class DispersedShuffleTest {
    private fun track(id: String, artist: String, artistId: String) =
        FfiTrack(
            id, id, artist, artistId, emptyList(), "Album", "al-1", 180u, 1u, 1u, "", "flac",
            "audio/flac", 0u, 16u, 44100u, 0u, "", 0u,
        )

    @Test
    fun spreadsFiveTracksOfOneArtistAcrossHundred() {
        val tracks = buildList {
            repeat(5) { i -> add(track("a-$i", "Repeat Artist", "ar-repeat")) }
            repeat(95) { i -> add(track("s-$i", "Solo $i", "ar-$i")) }
        }
        for (seed in listOf(1L, 42L, 999L, 123_456L, 0xDEADBEEFL)) {
            val shuffled = DispersedShuffle.shuffle(tracks, seed)
            assertEquals(100, shuffled.size)
            val positions =
                shuffled.mapIndexedNotNull { i, t -> if (t.artistId == "ar-repeat") i else null }
            assertEquals(5, positions.size)
            for (i in 0 until positions.lastIndex) {
                val gap = positions[i + 1] - positions[i]
                assertTrue("seed=$seed: tracks too close ($positions, gap=$gap)", gap >= 6)
            }
        }
    }

    @Test
    fun preservesDuplicatesAndMatchesDeterministicOrder() {
        val tracks =
            listOf(
                track("dup", "Artist A", "a"),
                track("dup", "Artist A", "a"),
                track("b1", "Artist B", "b"),
                track("c1", "Artist C", "c"),
            )
        val first = DispersedShuffle.shuffle(tracks, 7L)
        val second = DispersedShuffle.shuffle(tracks, 7L)
        assertEquals(first.map { it.id }, second.map { it.id })
        assertEquals(4, first.size)
        assertEquals(2, first.count { it.id == "dup" })
    }

    @Test
    fun startingArtistVariesAcrossSeeds() {
        val keys = (0 until 10).map { i -> "ar:artist-${i % 3}" }
        val starters = (0L until 30L).map { seed -> keys[DispersedShuffle.indices(keys, seed)[0]] }.toSet()
        assertTrue("Expected starting artist to vary across seeds, got $starters", starters.size > 1)
    }

    @Test
    fun emptyAndSingleAreSafe() {
        assertTrue(DispersedShuffle.indices(emptyList(), 1L).isEmpty())
        assertEquals(listOf(0), DispersedShuffle.indices(listOf("a"), 1L))
    }
}

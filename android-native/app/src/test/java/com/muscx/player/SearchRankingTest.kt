package com.muscx.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.muscx_ffi.FfiAlbum
import uniffi.muscx_ffi.FfiArtist
import uniffi.muscx_ffi.FfiSearchResults
import uniffi.muscx_ffi.FfiTrack

class SearchRankingTest {
    private fun artist(id: String, name: String) = FfiArtist(id, name, 1u, "", "", emptyList())

    private fun album(id: String, name: String, artist: String) =
        FfiAlbum(id, name, artist, "", emptyList(), 2024u, 1u, 100u, "", "", "", "", emptyList())

    private fun track(id: String, title: String, artist: String) =
        FfiTrack(
            id, title, artist, "", emptyList(), "Album", "", 180u, 1u, 1u, "", "flac",
            "audio/flac", 0u, 16u, 44100u, 0u, "", 0u,
        )

    @Test
    fun exactArtistMatchRanksFirst() {
        val raw =
            FfiSearchResults(
                tracks = listOf(track("t1", "Song", "Pritam")),
                albums = listOf(album("al1", "Pritam Hits", "Various")),
                artists =
                    listOf(
                        artist("1", "Arijit Singh & Pritam"),
                        artist("2", "Pritam, Amitabh Bhattacharya"),
                        artist("3", "K.K. & Pritam"),
                        artist("4", "Pritam Chakraborty"),
                        artist("5", "Pritam"),
                    ),
                playlists = emptyList(),
            )
        val ranked = SearchRanking.rankResults(raw, "pritam")
        assertEquals("Pritam", ranked.artists.first().name)
        assertEquals("Pritam Chakraborty", ranked.artists[1].name)

        val top = SearchRanking.pickBestResult(ranked, emptyList(), "pritam")
        assertTrue(top is SearchTopHit.Artist)
        assertEquals("Pritam", (top as SearchTopHit.Artist).artist.name)
    }

    @Test
    fun normalizationHandlesPunctuationAndSpacing() {
        assertEquals("pritam", SearchRanking.normalize("  Pritam!  "))
        assertEquals("a r rahman", SearchRanking.normalize("A.R. Rahman"))
        assertEquals(0, SearchRanking.matchScore("A.R. Rahman", SearchRanking.normalize("a r rahman")))
    }

    @Test
    fun allEntitiesRemainPreservedWhenRanking() {
        val raw =
            FfiSearchResults(
                tracks = emptyList(),
                albums = emptyList(),
                artists = listOf(artist("a", "Pritam"), artist("b", "Pritam & Arijit")),
                playlists = emptyList(),
            )
        val ranked = SearchRanking.rankResults(raw, "pritam")
        assertEquals(2, ranked.artists.size)
        assertEquals(listOf("a", "b"), ranked.artists.map { it.id })
    }
}

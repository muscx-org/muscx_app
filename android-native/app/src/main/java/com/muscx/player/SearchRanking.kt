package com.muscx.player

import java.text.Normalizer
import uniffi.muscx_ffi.FfiAlbum
import uniffi.muscx_ffi.FfiArtist
import uniffi.muscx_ffi.FfiPlaylist
import uniffi.muscx_ffi.FfiSearchResults
import uniffi.muscx_ffi.FfiTrack

sealed class SearchTopHit(val rankScore: Int, val normalizedLength: Int) {
    class Artist(val artist: FfiArtist, rankScore: Int, normalizedLength: Int) :
        SearchTopHit(rankScore, normalizedLength)

    class Album(val album: FfiAlbum, rankScore: Int, normalizedLength: Int) :
        SearchTopHit(rankScore, normalizedLength)

    class Song(val track: FfiTrack, rankScore: Int, normalizedLength: Int) :
        SearchTopHit(rankScore, normalizedLength)

    class Playlist(val playlist: FfiPlaylist, rankScore: Int, normalizedLength: Int) :
        SearchTopHit(rankScore, normalizedLength)
}

/**
 * Deterministic relevance ranking for OpenSubsonic search results so exact matches (e.g. "Pritam"
 * for query "pritam") always lead before partial or collaboration matches.
 */
object SearchRanking {
    private val NON_ALNUM = Regex("[^\\p{L}\\p{N}\\s]+")
    private val WHITESPACE = Regex("\\s+")

    fun normalize(input: String): String {
        val decomposed = Normalizer.normalize(input, Normalizer.Form.NFKD)
        val stripped =
            decomposed
                .replace(Regex("\\p{InCombiningDiacriticalMarks}+"), "")
                .lowercase()
                .replace(NON_ALNUM, " ")
                .replace(WHITESPACE, " ")
                .trim()
        return stripped
    }

    /**
     * Lower score is a better match:
     * 0 = exact normalized match
     * 1 = prefix word match ("pritam chakraborty")
     * 2 = prefix match ("pritam...")
     * 3 = whole-word match inside string ("arijit pritam")
     * 4 = substring match
     * 5 = fallback / non-matching name (e.g. matched via artist or album field)
     */
    fun matchScore(candidate: String, normalizedQuery: String): Int {
        if (normalizedQuery.isEmpty()) return 5
        val norm = normalize(candidate)
        if (norm.isEmpty()) return 5
        if (norm == normalizedQuery) return 0
        if (norm.startsWith("$normalizedQuery ")) return 1
        if (norm.startsWith(normalizedQuery)) return 2
        val padded = " $norm "
        if (padded.contains(" $normalizedQuery ")) return 3
        if (norm.contains(normalizedQuery)) return 4
        return 5
    }

    fun rankResults(results: FfiSearchResults, query: String): FfiSearchResults {
        val nq = normalize(query)
        if (nq.isEmpty()) return results
        val artists =
            results.artists.sortedWith(
                compareBy<FfiArtist>(
                    { matchScore(it.name, nq) },
                    { normalize(it.name).length },
                    { it.name.lowercase() },
                )
            )
        val albums =
            results.albums.sortedWith(
                compareBy<FfiAlbum>(
                    { minOf(matchScore(it.name, nq), matchScore(it.artist, nq) + 1) },
                    { matchScore(it.name, nq) },
                    { normalize(it.name).length },
                    { it.name.lowercase() },
                )
            )
        val tracks =
            results.tracks.sortedWith(
                compareBy<FfiTrack>(
                    { minOf(matchScore(it.title, nq), matchScore(it.artist, nq) + 1) },
                    { matchScore(it.title, nq) },
                    { normalize(it.title).length },
                    { it.title.lowercase() },
                )
            )
        return FfiSearchResults(
            tracks = tracks,
            albums = albums,
            artists = artists,
            playlists = results.playlists,
        )
    }

    fun pickBestResult(
        results: FfiSearchResults,
        matchingPlaylists: List<FfiPlaylist>,
        query: String,
    ): SearchTopHit? {
        val nq = normalize(query)
        if (nq.isEmpty()) return null
        val candidates = mutableListOf<Pair<Int, SearchTopHit>>()
        results.artists.firstOrNull()?.let { a ->
            val s = matchScore(a.name, nq)
            if (s <= 4) {
                candidates += (s * 10 + 0) to SearchTopHit.Artist(a, s, normalize(a.name).length)
            }
        }
        results.albums.firstOrNull()?.let { al ->
            val s = matchScore(al.name, nq)
            if (s <= 4) {
                candidates += (s * 10 + 1) to SearchTopHit.Album(al, s, normalize(al.name).length)
            }
        }
        results.tracks.firstOrNull()?.let { tr ->
            val s = matchScore(tr.title, nq)
            if (s <= 4) {
                candidates += (s * 10 + 2) to SearchTopHit.Song(tr, s, normalize(tr.title).length)
            }
        }
        matchingPlaylists.firstOrNull()?.let { pl ->
            val s = matchScore(pl.name, nq)
            if (s <= 4) {
                candidates +=
                    (s * 10 + 3) to SearchTopHit.Playlist(pl, s, normalize(pl.name).length)
            }
        }
        return candidates
            .minWithOrNull(compareBy({ it.first }, { it.second.normalizedLength }))
            ?.second
    }
}

package com.muscx.player

import android.content.Context
import org.json.JSONArray

enum class LibrarySort(val label: String) {
    RECENT("Recently added"),
    NAME_ASC("Name (A–Z)"),
    NAME_DESC("Name (Z–A)"),
    YEAR_DESC("Newest first"),
    ARTIST("Artist"),
}

/** Lightweight SharedPreferences store for non-sensitive UI preferences and recent searches. */
class UiPrefs(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    var libraryView: LibraryKind
        get() {
            val raw = prefs.getString(KEY_LIB_VIEW, LibraryKind.Albums.name)
            return runCatching { LibraryKind.valueOf(raw ?: "") }.getOrDefault(LibraryKind.Albums)
        }
        set(value) {
            prefs.edit().putString(KEY_LIB_VIEW, value.name).apply()
        }

    var librarySort: LibrarySort
        get() {
            val raw = prefs.getString(KEY_LIB_SORT, LibrarySort.RECENT.name)
            return runCatching { LibrarySort.valueOf(raw ?: "") }.getOrDefault(LibrarySort.RECENT)
        }
        set(value) {
            prefs.edit().putString(KEY_LIB_SORT, value.name).apply()
        }

    var libraryGrid: Boolean
        get() = prefs.getBoolean(KEY_LIB_GRID, true)
        set(value) {
            prefs.edit().putBoolean(KEY_LIB_GRID, value).apply()
        }

    fun loadRecentSearches(): List<String> {
        val raw = prefs.getString(KEY_RECENT_SEARCHES, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).mapNotNull { arr.optString(it).takeIf { s -> s.isNotBlank() } }
        }
            .getOrDefault(emptyList())
    }

    fun saveRecentSearch(query: String): List<String> {
        val trimmed = query.trim()
        if (trimmed.length < 2) return loadRecentSearches()
        val updated =
            (listOf(trimmed) +
                    loadRecentSearches().filterNot { it.equals(trimmed, ignoreCase = true) })
                .take(MAX_RECENT)
        val arr = JSONArray()
        updated.forEach { arr.put(it) }
        prefs.edit().putString(KEY_RECENT_SEARCHES, arr.toString()).apply()
        return updated
    }

    fun clearRecentSearches() {
        prefs.edit().remove(KEY_RECENT_SEARCHES).apply()
    }

    companion object {
        private const val PREFS_NAME = "muscx_ui_prefs"
        private const val KEY_LIB_VIEW = "library_view"
        private const val KEY_LIB_SORT = "library_sort"
        private const val KEY_LIB_GRID = "library_grid"
        private const val KEY_RECENT_SEARCHES = "recent_searches"
        private const val MAX_RECENT = 8
    }
}

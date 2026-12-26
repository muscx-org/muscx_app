package com.muscx.player

import android.content.ComponentName
import android.content.Context
import android.graphics.BitmapFactory
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Bundle
import android.util.LruCache
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.content.ContextCompat
import androidx.lifecycle.ViewModel
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionToken
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import uniffi.muscx_ffi.FfiAlbum
import uniffi.muscx_ffi.FfiArtist
import uniffi.muscx_ffi.FfiConnectEvent
import uniffi.muscx_ffi.FfiFavoriteKind
import uniffi.muscx_ffi.FfiLyrics
import uniffi.muscx_ffi.FfiPlaylist
import uniffi.muscx_ffi.FfiRemoteAction
import uniffi.muscx_ffi.FfiSearchResults
import uniffi.muscx_ffi.FfiTrack
import uniffi.muscx_ffi.MuscxClient
import uniffi.muscx_ffi.coverColorRgb
import uniffi.muscx_ffi.lastFmUrl

enum class AppTab {
    Home,
    Search,
    Library,
    AlbumDetail,
    PlaylistDetail,
    ArtistDetail,
    NowPlaying,
    Lyrics,
    Queue,
    Connect,
    Settings,
    Collection,
}

enum class LibraryKind(val label: String) {
    Playlists("Playlists"),
    Artists("Artists"),
    Albums("Albums"),
    Songs("Songs"),
    Downloads("Downloads"),
    Favorites("Favorites"),
}

enum class SearchFilter(val label: String) {
    All("All"),
    Artists("Artists"),
    Albums("Albums"),
    Songs("Songs"),
    Playlists("Playlists"),
}

enum class DownloadStatus {
    Queued,
    Downloading,
    Failed,
}

data class DownloadTask(
    val track: FfiTrack,
    val status: DownloadStatus,
    val bytesRead: Long = 0L,
    val totalBytes: Long = -1L,
    val errorMessage: String? = null,
)

data class PlayerUiState(
    val serverName: String? = null,
    val serverAddress: String? = null,
    val serverUsername: String? = null,
    val busy: Boolean = false,
    val refreshing: Boolean = false,
    val status: String = "",
    val error: Boolean = false,
    val statusActionLabel: String? = null,
    val statusActionId: String? = null,
    val showDevicesSheet: Boolean = false,
    val albums: List<FfiAlbum> = emptyList(),
    val recentAlbums: List<FfiAlbum> = emptyList(),
    val frequentAlbums: List<FfiAlbum> = emptyList(),
    val randomAlbums: List<FfiAlbum> = emptyList(),
    val favoriteArtists: List<FfiArtist> = emptyList(),
    val artists: List<FfiArtist> = emptyList(),
    val playlists: List<FfiPlaylist> = emptyList(),
    val selectedAlbum: FfiAlbum? = null,
    val selectedPlaylist: FfiPlaylist? = null,
    val selectedArtist: FfiArtist? = null,
    val artistAlbums: List<FfiAlbum> = emptyList(),
    val artistTopTracks: List<FfiTrack> = emptyList(),
    val artistAppearsOn: List<FfiAlbum> = emptyList(),
    val artistFavoriteOverrides: Map<String, Boolean> = emptyMap(),
    val relatedArtists: List<FfiArtist> = emptyList(),
    val artistBio: String = "",
    val artistLastFmUrl: String = "",
    val similarArtistsFromServer: Boolean = false,
    val moreByArtist: List<FfiAlbum> = emptyList(),
    val favoriteOverrides: Map<String, Boolean> = emptyMap(),
    val trackFavoriteOverrides: Map<String, Boolean> = emptyMap(),
    val searchQuery: String = "",
    val searchFilter: SearchFilter = SearchFilter.All,
    val searchResults: FfiSearchResults? = null,
    val searchError: String? = null,
    val searchLoadingMore: Boolean = false,
    val searchHasMoreSongs: Boolean = false,
    val searchHasMoreAlbums: Boolean = false,
    val searchHasMoreArtists: Boolean = false,
    val recentSearches: List<String> = emptyList(),
    val libraryView: LibraryKind = LibraryKind.Albums,
    val librarySort: LibrarySort = LibrarySort.RECENT,
    val libraryGrid: Boolean = true,
    val libraryFilterFavorites: Boolean = false,
    val libraryFilterDownloaded: Boolean = false,
    val sleepTimerEndMs: Long = 0L,
    val sleepTimerEndOfTrack: Boolean = false,
    val sleepTimerLabel: String? = null,
    val collectionKind: LibraryKind = LibraryKind.Albums,
    val collectionQuery: String = "",
    val collectionResults: FfiSearchResults? = null,
    val collectionBusy: Boolean = false,
    val collectionLoadingMore: Boolean = false,
    val collectionHasMoreSongs: Boolean = false,
    val searchBusy: Boolean = false,
    val currentLyrics: List<FfiLyrics> = emptyList(),
    val lyricsTrackId: String? = null,
    val lyricsBusy: Boolean = false,
    val queue: List<FfiTrack> = emptyList(),
    val currentIndex: Int? = null,
    val playing: Boolean = false,
    val positionMs: Long = 0L,
    val shuffle: Boolean = false,
    val repeat: String = "off",
    val volume: Int = 75,
    val replayGainMode: String = "album",
    val wifiQuality: StreamQuality = StreamQuality.RAW,
    val cellularQuality: StreamQuality = StreamQuality.OPUS_192,
    val downloadedIds: Set<String> = emptySet(),
    val downloadedTracks: List<FfiTrack> = emptyList(),
    val downloadingIds: Set<String> = emptySet(),
    val downloadTasks: Map<String, DownloadTask> = emptyMap(),
    val downloadsTotalBytes: Long = 0L,
    val tab: AppTab = AppTab.Home,
    val previousTab: AppTab = AppTab.Home,
    val relayUrl: String = "ws://127.0.0.1:8787/ws?room=test",
    val coverColors: Map<String, Long> = emptyMap(),
) {
    val currentTrack: FfiTrack?
        get() = currentIndex?.let { queue.getOrNull(it) }
}

/**
 * Coordinates `MuscxClient` (OpenSubsonic), `SessionStore` (Keystore), `ConnectBridge` (live
 * WebSocket handoff), and in-memory artwork + color cache.
 */
class MuscxViewModel(context: Context) : ViewModel() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val requests = AccountRequests(scope)
    private val appContext = context.applicationContext
    private var controller: MediaController? = null
    private val controllerFuture =
        MediaController.Builder(
                appContext,
                SessionToken(
                    appContext,
                    ComponentName(appContext, MuscxPlaybackService::class.java),
                ),
            )
            .buildAsync()
    private val queueSaveLock = Mutex()
    private val localQueueSaveLock = Mutex()
    private var localSaveVersion = 0L
    private var saveVersion = 0L
    private var playbackVersion = 0L
    private var searchGeneration = 0L
    private var sessionExpiresAt = 0L
    private var pendingClaim = false
    private var pendingAutoplay = false
    private var incoming: PendingIncoming? = null
    private var outgoing = false
    private var visible = false

    private data class PendingIncoming(
        val id: String,
        val revision: ULong,
        val generation: Long,
        val index: Int,
        val position: Long,
        var ready: Boolean = false,
    )

    private val sessionStore = SessionStore(context.applicationContext)
    private val relayPrefs = RelayPrefs(context.applicationContext)
    private val audioPrefs = AudioPrefs(context.applicationContext)
    private val uiPrefs = UiPrefs(context.applicationContext)
    private val downloadStore = DownloadStore(context.applicationContext)
    private val activeDownloadCalls = ConcurrentHashMap<String, okhttp3.Call>()
    private val activeDownloadJobs = ConcurrentHashMap.newKeySet<Job>()
    private val cancelledDownloads = ConcurrentHashMap.newKeySet<String>()
    @Volatile private var downloadBatchGeneration = 0L
    private var clearedQueueBackup: QueueStore.Snapshot? = null
    private var removedQueueTrackBackup: Pair<Int, FfiTrack>? = null
    private var removedPlaylistTrackBackup: Triple<String, Int, FfiTrack>? = null
    private var sleepTimerTrackKey: String? = null
    private val coverDiskCache = CoverDiskCache(context.applicationContext)
    private val queueStore = QueueStore(context.applicationContext)
    private var localQueueRestored = false
    private var client: MuscxClient? = null
    private var indexBasedQueue: Boolean? = null
    private val trackCache = ConcurrentHashMap<String, FfiTrack>()
    private val coverCache = LruCache<String, ImageBitmap>(64)
    private val coverBytesCache = LruCache<String, ByteArray>(32)
    private val failedCovers = ConcurrentHashMap<String, Long>()
    private var scrobbleNowPlayingKey: String? = null
    private var scrobbleSubmittedKey: String? = null
    private var artworkUpdatedKey: String? = null
    private var timerJob: Job? = null
    private var searchJob: Job? = null
    private var collectionJob: Job? = null
    private val history = ArrayDeque<PlayerUiState>()

    private val _ui = MutableStateFlow(PlayerUiState())
    val ui: StateFlow<PlayerUiState> = _ui.asStateFlow()

    val connectBridge = ConnectBridge(onEvent = { event -> handleConnectEvent(event) })

    private val playerListener =
        object : Player.Listener {
            override fun onEvents(player: Player, events: Player.Events) {
                syncPlayer()
                acknowledgeReadyTransfer()
            }

            override fun onPlayerError(error: PlaybackException) {
                val transfer = incoming
                incoming = null
                pendingAutoplay = false
                if (transfer != null)
                    connectBridge.sendTransferFailed(
                        transfer.id,
                        "Target audio engine could not load the stream",
                    )
                _ui.value =
                    _ui.value.copy(
                        playing = false,
                        status = "Could not play this track. Check the server or file format.",
                        error = true,
                        statusActionLabel = "Retry",
                        statusActionId = "retry_playback",
                    )
            }
        }

    init {
        _ui.value =
            _ui.value.copy(
                replayGainMode = audioPrefs.replayGainMode,
                wifiQuality = audioPrefs.wifiQuality,
                cellularQuality = audioPrefs.cellularQuality,
                libraryView = uiPrefs.libraryView,
                librarySort = uiPrefs.librarySort,
                libraryGrid = uiPrefs.libraryGrid,
                recentSearches = uiPrefs.loadRecentSearches(),
            )
        relayPrefs.loadUrl()?.let { savedUrl ->
            _ui.value = _ui.value.copy(relayUrl = savedUrl)
        }
        refreshDownloadsState()
        controllerFuture.addListener(
            {
                runCatching { controllerFuture.get() }
                    .onSuccess { c ->
                        controller = c
                        c.addListener(playerListener)
                        syncPlayer()
                        restoreLocalQueueIfEmpty()
                    }
                    .onFailure { toast("Audio service could not be initialized", true) }
            },
            ContextCompat.getMainExecutor(appContext),
        )
        restoreSavedSession()
        scope.launch {
            var stateTicks = 0
            while (isActive) {
                delay(250)
                syncPlayer()
                acknowledgeReadyTransfer()
                if (
                    sessionExpiresAt > 0L && System.currentTimeMillis() / 1000 >= sessionExpiresAt
                ) {
                    signOut()
                    toast("Saved sign-in expired. Connect again.", true)
                }
                if (++stateTicks >= 4) {
                    stateTicks = 0
                    if (
                        !outgoing &&
                            incoming == null &&
                            !pendingClaim &&
                            connectBridge.state.value.connected &&
                            connectBridge.isLocalActive()
                    )
                        connectBridge.sendState(_ui.value)
                }
            }
        }
    }

    fun cachedCover(coverId: String): ImageBitmap? {
        if (coverId.isBlank()) return null
        return coverCache.get(coverId)
    }

    suspend fun loadCover(coverId: String): ImageBitmap? {
        if (coverId.isBlank()) return null
        coverCache.get(coverId)?.let {
            return it
        }
        val lastFail = failedCovers[coverId]
        if (lastFail != null && System.currentTimeMillis() - lastFail < 30_000L) return null
        val c = client ?: return null
        val loaded = requests.io {
            runCatching {
                val diskBytes = coverDiskCache.get(coverId)
                val bytes =
                    diskBytes
                        ?: c.coverArt(coverId).also { downloaded ->
                            coverDiskCache.put(coverId, downloaded)
                        }
                val bitmap =
                    CoverDiskCache.decodeSampled(bytes, 512) ?: return@runCatching null
                val color = coverColorRgb(bytes)?.toLong() ?: 0x282828L
                Triple(bitmap.asImageBitmap(), color, bytes)
            }
                .getOrNull()
        }
        if (loaded == null) {
            failedCovers[coverId] = System.currentTimeMillis()
            return null
        }
        val (img, rgb, bytes) = loaded
        coverCache.put(coverId, img)
        coverBytesCache.put(coverId, bytes)
        _ui.value = _ui.value.copy(coverColors = _ui.value.coverColors + (coverId to rgb))
        return img
    }

    private fun accountKeyFor(c: MuscxClient): String = "${c.address()}\u0000${c.username()}"

    private fun restoreSavedSession() {
        val savedJson = sessionStore.load() ?: return
        requests.scope.launch {
            _ui.value =
                _ui.value.copy(busy = true, status = "Restoring saved sign-in…", error = false)
            val localClient = requests.io {
                runCatching {
                    val savedAddress = org.json.JSONObject(savedJson).optString("address")
                    TransportPolicy.validateServerUrl(savedAddress)
                    val nowSecs = (System.currentTimeMillis() / 1000L).toULong()
                    MuscxClient.fromSessionJson(savedJson, nowSecs)
                }
            }
            val c = localClient.getOrElse { err ->
                _ui.value =
                    _ui.value.copy(
                        busy = false,
                        status = "Could not restore session: ${err.message}",
                        error = true,
                    )
                return@launch
            }
            client = c
            sessionExpiresAt = org.json.JSONObject(savedJson).optLong("expires_at", 0L)
            indexBasedQueue = null
            _ui.value =
                _ui.value.copy(
                    serverName = c.name(),
                    serverAddress = c.address(),
                    serverUsername = c.username(),
                    busy = true,
                    status = "Connecting…",
                    error = false,
                    tab = AppTab.Home,
                )
            refreshDownloadsState()
            restoreLocalQueueIfEmpty()

            val remote = requests.io {
                runCatching {
                    c.ping()
                    c.library()
                }
            }
            remote
                .onSuccess { lib ->
                    _ui.value =
                        _ui.value.copy(
                            albums = lib.albums,
                            artists = lib.artists,
                            playlists = lib.playlists,
                            busy = false,
                            status = "",
                            error = false,
                        )
                    refreshDownloadsState()
                    refreshHome()
                }
                .onFailure { err ->
                    _ui.value =
                        _ui.value.copy(
                            busy = false,
                            status = "Offline — showing downloaded library",
                            error = false,
                        )
                }
        }
    }

    fun connectServer(
        name: String,
        address: String,
        username: String,
        secret: String,
        apiKey: Boolean,
        testOnly: Boolean,
    ) {
        if (name.isBlank()) {
            toast("Enter a name for your server", true)
            return
        }
        runCatching { TransportPolicy.validateServerUrl(address) }
            .onFailure { err ->
                toast(err.message ?: "Invalid server URL", true)
                return
            }
        if (!testOnly) resetAccountState()
        requests.scope.launch {
            _ui.value =
                _ui.value.copy(
                    busy = true,
                    status = if (testOnly) "Testing connection…" else "Connecting…",
                    error = false,
                )
            val result = requests.io {
                runCatching {
                    TransportPolicy.validateServerUrl(address)
                    val c = MuscxClient(address, username, secret, apiKey, name)
                    val ping = c.ping()
                    if (testOnly) {
                        Triple(c, ping, null)
                    } else {
                        val lib = c.library()
                        val saved = c.savedSessionJson()
                        Triple(c, saved, lib)
                    }
                }
            }
            result
                .onSuccess { (c, infoOrJson, lib) ->
                    if (lib == null) {
                        toast("Connection OK · $infoOrJson", false)
                        _ui.value = _ui.value.copy(busy = false)
                    } else {
                        client = c
                        indexBasedQueue = null
                        coverCache.evictAll()
                        failedCovers.clear()
                        runCatching { sessionStore.save(infoOrJson) }
                            .onFailure {
                                toast("Connected, but saved sign-in could not be stored", true)
                            }
                        sessionExpiresAt = org.json.JSONObject(infoOrJson).optLong("expires_at", 0L)
                        _ui.value =
                            _ui.value.copy(
                                serverName = c.name(),
                                serverAddress = c.address(),
                                serverUsername = c.username(),
                                albums = lib.albums,
                                artists = lib.artists,
                                playlists = lib.playlists,
                                selectedAlbum = null,
                                selectedPlaylist = null,
                                busy = false,
                                status = "Connected to ${c.name()} · ${lib.albums.size} albums",
                                error = false,
                                tab = AppTab.Home,
                            )
                        refreshDownloadsState()
                        refreshHome()
                    }
                }
                .onFailure { err ->
                    _ui.value =
                        _ui.value.copy(
                            busy = false,
                            status = err.message ?: "Connection failed",
                            error = true,
                        )
                }
        }
    }

    fun refreshHome() {
        val c = client ?: return
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    val recent = runCatching { c.albums("recent", 4u) }.getOrDefault(emptyList())
                    val frequent = runCatching {
                        c.albums("frequent", 8u)
                    }
                        .getOrDefault(emptyList())
                    val random = runCatching { c.albums("random", 8u) }.getOrDefault(emptyList())
                    val artists = runCatching { c.starred().artists }.getOrDefault(emptyList())
                    arrayOf(recent, frequent, random) to artists
                }
            }
            result.onSuccess { (lists, artists) ->
                _ui.value =
                    _ui.value.copy(
                        recentAlbums = lists[0],
                        frequentAlbums = lists[1],
                        randomAlbums = lists[2],
                        favoriteArtists = artists,
                    )
            }
        }
    }

    fun refreshLibrary() {
        val c = client ?: return
        if (_ui.value.refreshing) return
        _ui.value = _ui.value.copy(refreshing = true)
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    val lib = c.library()
                    val recent = runCatching { c.albums("recent", 4u) }.getOrDefault(emptyList())
                    val frequent = runCatching { c.albums("frequent", 8u) }.getOrDefault(emptyList())
                    val random = runCatching { c.albums("random", 8u) }.getOrDefault(emptyList())
                    val artists = runCatching { c.starred().artists }.getOrDefault(emptyList())
                    Triple(lib, arrayOf(recent, frequent, random), artists)
                }
            }
            result
                .onSuccess { (lib, lists, artists) ->
                    _ui.value =
                        _ui.value.copy(
                            albums = lib.albums,
                            artists = lib.artists,
                            playlists = lib.playlists,
                            recentAlbums = lists[0],
                            frequentAlbums = lists[1],
                            randomAlbums = lists[2],
                            favoriteArtists = artists,
                            refreshing = false,
                        )
                }
                .onFailure { err ->
                    _ui.value = _ui.value.copy(refreshing = false)
                    toast(err.message ?: "Could not refresh library", true)
                }
        }
    }

    fun saveLocalQueue() {
        val s = _ui.value
        val tracks = s.queue
        val idx = s.currentIndex ?: 0
        if (tracks.isEmpty()) return
        val version = ++localSaveVersion
        val snap =
            QueueStore.Snapshot(
                tracks = tracks,
                currentIndex = idx.coerceIn(0, tracks.lastIndex),
                positionMs = s.positionMs.coerceAtLeast(0L),
                shuffle = s.shuffle,
                repeat = s.repeat,
            )
        scope.launch(Dispatchers.IO) {
            localQueueSaveLock.withLock {
                if (version != localSaveVersion) return@withLock
                queueStore.save(snap)
            }
        }
    }

    private fun restoreLocalQueueIfEmpty() {
        if (localQueueRestored) return
        if (client == null || controller == null) return
        if (_ui.value.queue.isNotEmpty() || (controller?.mediaItemCount ?: 0) > 0) {
            localQueueRestored = true
            return
        }
        localQueueRestored = true
        requests.scope.launch {
            val snap = requests.io { queueStore.load() } ?: return@launch
            if (_ui.value.queue.isNotEmpty() || incoming != null || (controller?.mediaItemCount ?: 0) > 0) return@launch
            _ui.value = _ui.value.copy(shuffle = snap.shuffle, repeat = snap.repeat)
            loadPlayback(
                tracks = snap.tracks,
                startIndex = snap.currentIndex,
                positionMs = snap.positionMs,
                autoplay = false,
                claim = false,
            )
        }
    }

    fun shuffleLibrary(targetCount: Int = 50) {
        val c = client ?: return
        toast("Building a $targetCount-song mix…", false)
        requests.scope.launch {
            val loaded = requests.io {
                runCatching {
                    val freshRandom = runCatching { c.albums("random", 40u) }.getOrDefault(emptyList())
                    val fallbackPool = (_ui.value.randomAlbums + _ui.value.albums).shuffled()
                    val candidateIds =
                        (freshRandom.map { it.id } + fallbackPool.map { it.id }).distinct()
                    val albumTracks = ArrayList<List<FfiTrack>>()
                    val seenTracks = HashSet<String>()
                    // Fetch random albums in small batches until we have enough unique songs to
                    // build a genuinely diverse 50-track mix (preferring ~2 tracks per album).
                    var batchStart = 0
                    val desiredUnique = (targetCount * 2).coerceAtLeast(targetCount)
                    while (batchStart < candidateIds.size && seenTracks.size < desiredUnique) {
                        val batch =
                            candidateIds.subList(
                                batchStart,
                                (batchStart + 8).coerceAtMost(candidateIds.size),
                            )
                        batchStart += batch.size
                        for (id in batch) {
                            val tracks = runCatching { c.album(id).tracks }.getOrDefault(emptyList())
                            if (tracks.isNotEmpty()) {
                                albumTracks.add(tracks)
                                tracks.forEach { seenTracks.add(it.id) }
                            }
                        }
                        if (albumTracks.size >= 25 && seenTracks.size >= targetCount) break
                    }
                    DispersedShuffle.selectDiverseMix(albumTracks, target = targetCount)
                }
            }
            loaded
                .onSuccess { mix ->
                    if (mix.isEmpty()) {
                        toast("No tracks found in your library", true)
                    } else {
                        playShuffled(mix)
                    }
                }
                .onFailure { toast("Could not load a mix from your library", true) }
        }
    }

    private fun cancelActiveDownloads() {
        downloadBatchGeneration++
        downloadStore.invalidate()
        activeDownloadJobs.forEach { it.cancel() }
        activeDownloadJobs.clear()
        activeDownloadCalls.values.forEach { it.cancel() }
        activeDownloadCalls.clear()
        cancelledDownloads.clear()
    }

    private fun resetAccountState() {
        cancelActiveDownloads()
        requests.reset()
        history.clear()
        playbackVersion++
        saveVersion++
        pendingClaim = false
        pendingAutoplay = false
        incoming = null
        outgoing = false
        controller?.stop()
        controller?.clearMediaItems()
        client = null
        indexBasedQueue = null
        sessionExpiresAt = 0L
        trackCache.clear()
        coverCache.evictAll()
        coverBytesCache.evictAll()
        coverDiskCache.clear()
        queueStore.clear()
        downloadStore.clear()
        localQueueRestored = false
        failedCovers.clear()
        scrobbleNowPlayingKey = null
        scrobbleSubmittedKey = null
        artworkUpdatedKey = null
        connectBridge.resetAccount()
        _ui.value = PlayerUiState(relayUrl = _ui.value.relayUrl)
    }

    fun signOut() {
        resetAccountState()
        sessionStore.clear()
        toast("Signed out", false)
    }

    fun openDevicesSheet() {
        _ui.value = _ui.value.copy(showDevicesSheet = true)
    }

    fun dismissDevicesSheet() {
        _ui.value = _ui.value.copy(showDevicesSheet = false)
    }

    fun updateSearch(query: String) {
        searchGeneration++
        _ui.value =
            _ui.value.copy(
                searchQuery = query,
                searchError = null,
                searchLoadingMore = false,
                searchHasMoreSongs = false,
                searchHasMoreAlbums = false,
                searchHasMoreArtists = false,
            )
        searchJob?.cancel()
        val c = client ?: return
        if (query.trim().isEmpty()) {
            _ui.value = _ui.value.copy(searchResults = null, searchBusy = false, searchError = null)
            return
        }
        searchJob =
            requests.scope.launch {
                delay(320)
                runSearch(c, query.trim())
            }
    }

    fun retrySearch() {
        val c = client ?: return
        val q = _ui.value.searchQuery.trim()
        if (q.isEmpty()) return
        searchGeneration++
        _ui.value = _ui.value.copy(searchLoadingMore = false)
        searchJob?.cancel()
        searchJob = requests.scope.launch { runSearch(c, q) }
    }

    private suspend fun runSearch(c: MuscxClient, query: String) {
        val gen = searchGeneration
        _ui.value = _ui.value.copy(searchBusy = true, searchError = null)
        val result = requests.io { runCatching { c.searchPaged(query, 100u, 0u, 100u, 0u, 100u, 0u) } }
        if (gen != searchGeneration || _ui.value.searchQuery.trim() != query) return
        result
            .onSuccess { raw ->
                val res = SearchRanking.rankResults(raw, query)
                res.tracks.forEach { trackCache[it.id] = it }
                val recents =
                    if (res.artists.isNotEmpty() || res.albums.isNotEmpty() || res.tracks.isNotEmpty()) {
                        uiPrefs.saveRecentSearch(query)
                    } else {
                        _ui.value.recentSearches
                    }
                _ui.value =
                    _ui.value.copy(
                        searchResults = res,
                        searchBusy = false,
                        searchError = null,
                        searchHasMoreSongs = raw.tracks.size >= 100,
                        searchHasMoreAlbums = raw.albums.size >= 100,
                        searchHasMoreArtists = raw.artists.size >= 100,
                        recentSearches = recents,
                    )
            }
            .onFailure { err ->
                _ui.value =
                    _ui.value.copy(
                        searchBusy = false,
                        searchError = err.message ?: "Search failed. Check your connection.",
                    )
            }
    }

    fun applyRecentSearch(query: String) {
        val c = client
        searchGeneration++
        _ui.value =
            _ui.value.copy(
                searchQuery = query,
                searchFilter = SearchFilter.All,
                searchError = null,
                searchLoadingMore = false,
            )
        searchJob?.cancel()
        if (c == null || query.isBlank()) return
        searchJob = requests.scope.launch { runSearch(c, query.trim()) }
    }

    fun clearRecentSearches() {
        uiPrefs.clearRecentSearches()
        _ui.value = _ui.value.copy(recentSearches = emptyList())
    }

    fun setLibraryView(kind: LibraryKind) {
        uiPrefs.libraryView = kind
        _ui.value = _ui.value.copy(libraryView = kind)
        if (kind == LibraryKind.Songs && _ui.value.collectionResults == null) {
            loadLibrarySongs()
        }
    }

    fun setLibrarySort(sort: LibrarySort) {
        uiPrefs.librarySort = sort
        _ui.value = _ui.value.copy(librarySort = sort)
    }

    fun toggleLibraryGrid() {
        val next = !_ui.value.libraryGrid
        uiPrefs.libraryGrid = next
        _ui.value = _ui.value.copy(libraryGrid = next)
    }

    fun toggleLibraryFilterFavorites() {
        val next = !_ui.value.libraryFilterFavorites
        _ui.value = _ui.value.copy(libraryFilterFavorites = next)
        if (next && _ui.value.collectionResults == null) loadLibrarySongs()
    }

    fun toggleLibraryFilterDownloaded() {
        _ui.value = _ui.value.copy(libraryFilterDownloaded = !_ui.value.libraryFilterDownloaded)
    }

    fun loadLibrarySongs(query: String = "") {
        val c = client ?: return
        collectionJob?.cancel()
        collectionJob =
            requests.scope.launch {
                _ui.value = _ui.value.copy(collectionBusy = true, collectionLoadingMore = false)
                val result = requests.io {
                    runCatching { c.searchPaged(query, 100u, 0u, 0u, 0u, 0u, 0u) }
                }
                result
                    .onSuccess { res ->
                        res.tracks.forEach { trackCache[it.id] = it }
                        _ui.value =
                            _ui.value.copy(
                                collectionResults = res,
                                collectionBusy = false,
                                collectionHasMoreSongs = res.tracks.size >= 100,
                            )
                    }
                    .onFailure {
                        _ui.value = _ui.value.copy(collectionBusy = false)
                    }
            }
    }

    fun loadMoreCollectionSongs() {
        val c = client ?: return
        val current = _ui.value.collectionResults ?: return
        if (_ui.value.collectionLoadingMore || !_ui.value.collectionHasMoreSongs) return
        val query = _ui.value.collectionQuery
        val offset = current.tracks.size.toUInt()
        _ui.value = _ui.value.copy(collectionLoadingMore = true)
        requests.scope.launch {
            val result = requests.io {
                runCatching { c.searchPaged(query, 100u, offset, 0u, 0u, 0u, 0u) }
            }
            result
                .onSuccess { page ->
                    if (_ui.value.collectionQuery != query) return@onSuccess
                    page.tracks.forEach { trackCache[it.id] = it }
                    val merged =
                        FfiSearchResults(
                            tracks = (current.tracks + page.tracks).distinctBy { it.id },
                            albums = current.albums,
                            artists = current.artists,
                            playlists = current.playlists,
                        )
                    _ui.value =
                        _ui.value.copy(
                            collectionResults = merged,
                            collectionLoadingMore = false,
                            collectionHasMoreSongs = page.tracks.size >= 100,
                        )
                }
                .onFailure { err ->
                    _ui.value = _ui.value.copy(collectionLoadingMore = false)
                    toast(err.message ?: "Could not load more songs", true)
                }
        }
    }

    fun setSleepTimerMinutes(minutes: Int) {
        if (minutes <= 0) {
            cancelSleepTimer()
            return
        }
        val endMs = System.currentTimeMillis() + minutes * 60_000L
        sleepTimerTrackKey = null
        _ui.value =
            _ui.value.copy(
                sleepTimerEndMs = endMs,
                sleepTimerEndOfTrack = false,
                sleepTimerLabel = "$minutes min",
            )
        toast("Sleep timer set for $minutes min", false)
    }

    fun setSleepTimerEndOfTrack() {
        val idx = _ui.value.currentIndex
        val currentId = _ui.value.currentTrack?.id
        if (idx == null || currentId == null) {
            toast("Nothing is playing right now", true)
            return
        }
        sleepTimerTrackKey = "$idx:$currentId"
        _ui.value =
            _ui.value.copy(
                sleepTimerEndMs = 0L,
                sleepTimerEndOfTrack = true,
                sleepTimerLabel = "End of track",
            )
        toast("Playback will pause after this track", false)
    }

    fun cancelSleepTimer() {
        sleepTimerTrackKey = null
        _ui.value =
            _ui.value.copy(
                sleepTimerEndMs = 0L,
                sleepTimerEndOfTrack = false,
                sleepTimerLabel = null,
            )
        toast("Sleep timer turned off", false)
    }

    fun loadMoreSearch(filter: SearchFilter) {
        val c = client ?: return
        val current = _ui.value.searchResults ?: return
        val q = _ui.value.searchQuery.trim()
        if (q.isEmpty() || _ui.value.searchLoadingMore) return
        val sc = if (filter == SearchFilter.Songs) 100u else 0u
        val so = if (filter == SearchFilter.Songs) current.tracks.size.toUInt() else 0u
        val ac = if (filter == SearchFilter.Albums) 100u else 0u
        val ao = if (filter == SearchFilter.Albums) current.albums.size.toUInt() else 0u
        val rc = if (filter == SearchFilter.Artists) 100u else 0u
        val ro = if (filter == SearchFilter.Artists) current.artists.size.toUInt() else 0u
        if (sc == 0u && ac == 0u && rc == 0u) return
        val gen = searchGeneration
        _ui.value = _ui.value.copy(searchLoadingMore = true)
        requests.scope.launch {
            val result = requests.io { runCatching { c.searchPaged(q, sc, so, ac, ao, rc, ro) } }
            if (gen != searchGeneration || _ui.value.searchQuery.trim() != q) return@launch
            result
                .onSuccess { page ->
                    page.tracks.forEach { trackCache[it.id] = it }
                    val merged =
                        SearchRanking.rankResults(
                            FfiSearchResults(
                                tracks = (current.tracks + page.tracks).distinctBy { it.id },
                                albums = (current.albums + page.albums).distinctBy { it.id },
                                artists = (current.artists + page.artists).distinctBy { it.id },
                                playlists = current.playlists,
                            ),
                            q,
                        )
                    _ui.value =
                        _ui.value.copy(
                            searchResults = merged,
                            searchLoadingMore = false,
                            searchHasMoreSongs =
                                if (filter == SearchFilter.Songs) page.tracks.size >= 100
                                else _ui.value.searchHasMoreSongs,
                            searchHasMoreAlbums =
                                if (filter == SearchFilter.Albums) page.albums.size >= 100
                                else _ui.value.searchHasMoreAlbums,
                            searchHasMoreArtists =
                                if (filter == SearchFilter.Artists) page.artists.size >= 100
                                else _ui.value.searchHasMoreArtists,
                        )
                }
                .onFailure { err ->
                    _ui.value = _ui.value.copy(searchLoadingMore = false)
                    toast(err.message ?: "Could not load more results", true)
                }
        }
    }

    fun openAlbum(album: FfiAlbum) {
        val c = client ?: return
        rememberPage()
        val prev =
            if (_ui.value.tab in listOf(AppTab.Home, AppTab.Search, AppTab.Library)) _ui.value.tab
            else _ui.value.previousTab
        val localMore =
            _ui.value.albums.filter { other ->
                other.id != album.id &&
                    ((album.artistId.isNotBlank() && other.artistId == album.artistId) ||
                        other.artist.equals(album.artist, ignoreCase = true))
            }
        _ui.value =
            _ui.value.copy(
                busy = true,
                selectedAlbum = album,
                selectedPlaylist = null,
                moreByArtist = localMore,
                previousTab = prev,
                tab = AppTab.AlbumDetail,
            )
        requests.scope.launch {
            val loaded = requests.io { runCatching { c.album(album.id) } }
            if (_ui.value.tab != AppTab.AlbumDetail || _ui.value.selectedAlbum?.id != album.id)
                return@launch
            loaded
                .onSuccess { full ->
                    full.tracks.forEach { trackCache[it.id] = it }
                    val mergedLocal =
                        _ui.value.albums.filter { other ->
                            other.id != full.id &&
                                ((full.artistId.isNotBlank() && other.artistId == full.artistId) ||
                                    other.artist.equals(full.artist, ignoreCase = true))
                        }
                    _ui.value =
                        _ui.value.copy(
                            selectedAlbum = full,
                            moreByArtist = mergedLocal,
                            busy = false,
                        )
                    val artistId = full.artistId.ifBlank { album.artistId }
                    if (artistId.isNotBlank()) {
                        val artistResult = requests.io { runCatching { c.artist(artistId) } }
                        artistResult.onSuccess { artist ->
                            if (_ui.value.selectedAlbum?.id == full.id) {
                                val remoteMore =
                                    artist.albums.filter { it.id != full.id }.distinctBy { it.id }
                                if (remoteMore.isNotEmpty()) {
                                    _ui.value = _ui.value.copy(moreByArtist = remoteMore)
                                }
                            }
                        }
                    }
                }
                .onFailure { err ->
                    _ui.value = _ui.value.copy(busy = false)
                    toast(err.message ?: "Could not load album", true)
                }
        }
    }

    fun openArtist(artistId: String, artistName: String, fallbackCover: String = "") {
        val c = client ?: return
        rememberPage()
        val known =
            _ui.value.artists.firstOrNull {
                (artistId.isNotBlank() && it.id == artistId) ||
                    it.name.equals(artistName, ignoreCase = true)
            }
        val initialArtist =
            known
                ?: FfiArtist(
                    id = artistId,
                    name = artistName,
                    albumCount = 0u,
                    coverArt = fallbackCover,
                    starred = "",
                    albums = emptyList(),
                )
        val localAlbums =
            _ui.value.albums
                .filter { album ->
                    (initialArtist.id.isNotBlank() && album.artistId == initialArtist.id) ||
                        album.artist.equals(artistName, ignoreCase = true)
                }
                .sortedByDescending { it.year }
        val appearsOn = computeAppearsOn(initialArtist, localAlbums)
        val cachedTracks =
            trackCache.values
                .filter { track ->
                    (initialArtist.id.isNotBlank() && track.artistId == initialArtist.id) ||
                        track.artist.contains(artistName, ignoreCase = true) ||
                        track.artists.any {
                            (initialArtist.id.isNotBlank() && it.id == initialArtist.id) ||
                                it.name.equals(artistName, ignoreCase = true)
                        }
                }
                .distinctBy { it.title.trim().lowercase() }
                .take(15)
        val prev =
            if (_ui.value.tab in listOf(AppTab.Home, AppTab.Search, AppTab.Library)) _ui.value.tab
            else _ui.value.previousTab
        _ui.value =
            _ui.value.copy(
                busy = true,
                selectedArtist = initialArtist,
                artistAlbums = localAlbums,
                artistTopTracks = cachedTracks,
                artistAppearsOn = appearsOn,
                relatedArtists = computeRelatedArtists(initialArtist, localAlbums),
                artistBio = "",
                artistLastFmUrl = "",
                similarArtistsFromServer = false,
                previousTab = prev,
                tab = AppTab.ArtistDetail,
            )
        requests.scope.launch {
            val resolvedId = requests.io {
                if (initialArtist.id.isNotBlank()) {
                    initialArtist.id
                } else {
                    runCatching {
                        c.search(artistName)
                            .artists
                            .firstOrNull { it.name.equals(artistName, ignoreCase = true) }
                            ?.id
                    }
                        .getOrNull()
                        .orEmpty()
                }
            }
            if (resolvedId.isBlank()) {
                _ui.value = _ui.value.copy(busy = false)
                return@launch
            }
            val loaded = requests.io {
                runCatching {
                    val full = c.artist(resolvedId)
                    val searchRes = runCatching { c.search(artistName) }.getOrNull()
                    val info = runCatching { c.artistInfo(resolvedId, 16u, false) }.getOrNull()
                    Triple(full, searchRes, info)
                }
            }
            if (_ui.value.tab != AppTab.ArtistDetail) return@launch
            loaded
                .onSuccess { (full, searchRes, info) ->
                    val searchTracks = searchRes?.tracks.orEmpty()
                    val searchAlbums = searchRes?.albums.orEmpty()
                    if (
                        _ui.value.selectedArtist?.name.equals(artistName, ignoreCase = true) ||
                            _ui.value.selectedArtist?.id == resolvedId
                    ) {
                        val mergedAlbums =
                            full.albums.ifEmpty { localAlbums }.sortedByDescending { it.year }
                        val hydrated =
                            if (full.coverArt.isBlank() && fallbackCover.isNotBlank()) {
                                full.copy(coverArt = fallbackCover)
                            } else {
                                full
                            }
                        val matchesArtist: (FfiTrack) -> Boolean = { track ->
                            (resolvedId.isNotBlank() && track.artistId == resolvedId) ||
                                track.artist.contains(artistName, ignoreCase = true) ||
                                track.artists.any {
                                    (resolvedId.isNotBlank() && it.id == resolvedId) ||
                                        it.name.equals(artistName, ignoreCase = true)
                                }
                        }
                        val filteredTracks =
                            searchTracks
                                .filter(matchesArtist)
                                .onEach { trackCache[it.id] = it }
                                .sortedByDescending { it.starred.isNotBlank() }
                                .distinctBy { it.title.trim().lowercase() }
                                .toMutableList()
                        if (filteredTracks.size < 5 && mergedAlbums.isNotEmpty()) {
                            val extra = requests.io {
                                mergedAlbums.take(2).flatMap { alb ->
                                    runCatching { c.album(alb.id).tracks }
                                        .getOrDefault(emptyList())
                                }
                            }
                            extra
                                .filter(matchesArtist)
                                .onEach { trackCache[it.id] = it }
                                .forEach { tr ->
                                    val key = tr.title.trim().lowercase()
                                    if (filteredTracks.none { it.title.trim().lowercase() == key }) {
                                        filteredTracks.add(tr)
                                    }
                                }
                        }
                        val topTracks = filteredTracks.take(15)
                        val updatedAppearsOn =
                            computeAppearsOn(hydrated, mergedAlbums, searchAlbums)
                        val serverSimilar =
                            info?.similarArtists.orEmpty().map { sim ->
                                if (sim.coverArt.isNotBlank()) {
                                    sim
                                } else {
                                    val known =
                                        _ui.value.artists.firstOrNull {
                                            (sim.id.isNotBlank() && it.id == sim.id) ||
                                                it.name.equals(sim.name, ignoreCase = true)
                                        }
                                    if (known != null && known.coverArt.isNotBlank()) {
                                        sim.copy(coverArt = known.coverArt)
                                    } else {
                                        sim
                                    }
                                }
                            }
                        val fromServer = serverSimilar.isNotEmpty()
                        val resolvedSimilar =
                            if (fromServer) serverSimilar
                            else computeRelatedArtists(hydrated, mergedAlbums)
                        val cleanBio =
                            info?.biography
                                .orEmpty()
                                .replace(Regex("<a[^>]*>.*?</a>", RegexOption.IGNORE_CASE), "")
                                .replace(Regex("<[^>]+>"), "")
                                .replace("&amp;", "&")
                                .replace("&quot;", "\"")
                                .replace("&#39;", "'")
                                .replace("&nbsp;", " ")
                                .trim()
                        _ui.value =
                            _ui.value.copy(
                                selectedArtist = hydrated,
                                artistAlbums = mergedAlbums,
                                artistTopTracks = topTracks,
                                artistAppearsOn = updatedAppearsOn,
                                relatedArtists = resolvedSimilar,
                                artistBio = cleanBio,
                                artistLastFmUrl = info?.lastFmUrl.orEmpty(),
                                similarArtistsFromServer = fromServer,
                                busy = false,
                            )
                    }
                }
                .onFailure { err ->
                    _ui.value = _ui.value.copy(busy = false)
                    toast(err.message ?: "Could not load artist", true)
                }
        }
    }

    private fun computeAppearsOn(
        artist: FfiArtist,
        ownAlbums: List<FfiAlbum>,
        extraAlbums: List<FfiAlbum> = emptyList(),
    ): List<FfiAlbum> {
        val ownIds = ownAlbums.map { it.id }.toSet()
        val combined = (_ui.value.albums + extraAlbums).distinctBy { it.id }
        val fromLibrary =
            combined.filter { album ->
                if (album.id in ownIds) return@filter false
                val isPrimary =
                    (artist.id.isNotBlank() && album.artistId == artist.id) ||
                        album.artist.equals(artist.name, ignoreCase = true)
                if (isPrimary) return@filter false
                album.artists.any {
                    (artist.id.isNotBlank() && it.id == artist.id) ||
                        it.name.equals(artist.name, ignoreCase = true)
                } ||
                    (artist.name.length >= 4 &&
                        album.artist.contains(artist.name, ignoreCase = true))
            }
        val extraMatches =
            extraAlbums.filter { album ->
                album.id !in ownIds &&
                    !((artist.id.isNotBlank() && album.artistId == artist.id) ||
                        album.artist.equals(artist.name, ignoreCase = true))
            }
        return (fromLibrary + extraMatches)
            .distinctBy { it.id }
            .sortedByDescending { it.year }
            .take(12)
    }

    fun toggleArtistFavorite(artist: FfiArtist) {
        val c = client ?: return
        if (artist.id.isBlank()) {
            toast("Artist ID unavailable", true)
            return
        }
        val currentlyStarred =
            _ui.value.artistFavoriteOverrides[artist.id] ?: artist.starred.isNotBlank()
        val next = !currentlyStarred
        _ui.value =
            _ui.value.copy(
                artistFavoriteOverrides = _ui.value.artistFavoriteOverrides + (artist.id to next)
            )
        requests.scope.launch {
            val result = requests.io {
                runCatching { c.setFavorite(artist.id, next, FfiFavoriteKind.ARTIST) }
            }
            result
                .onSuccess {
                    toast(if (next) "Added artist to favorites" else "Removed from favorites", false)
                }
                .onFailure { err ->
                    _ui.value =
                        _ui.value.copy(
                            artistFavoriteOverrides =
                                _ui.value.artistFavoriteOverrides + (artist.id to currentlyStarred)
                        )
                    toast(err.message ?: "Could not update favorite", true)
                }
        }
    }

    fun shareArtist(context: Context, artist: FfiArtist) {
        val url =
            _ui.value.artistLastFmUrl
                .takeIf { it.isNotBlank() && _ui.value.selectedArtist?.id == artist.id }
                ?: lastFmUrl(artist.name, null)
        if (url == null) {
            toast("Artist info unavailable for sharing", true)
            return
        }
        val clipboard =
            context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
        clipboard.setPrimaryClip(android.content.ClipData.newPlainText("muscx link", url))
        toast("Last.fm link copied", false)
    }

    fun playAlbumNow(album: FfiAlbum, shuffle: Boolean = false) {
        val c = client ?: return
        val version = playbackVersion
        requests.scope.launch {
            val loaded = requests.io {
                if (album.tracks.isNotEmpty()) Result.success(album.tracks)
                else runCatching { c.album(album.id).tracks }
            }
            if (version != playbackVersion) return@launch
            loaded
                .onSuccess { tracks ->
                    if (tracks.isEmpty()) {
                        toast("No playable tracks in ${album.name}", true)
                    } else if (shuffle) {
                        playShuffled(tracks)
                    } else {
                        playTracks(tracks, 0, 0L, autoplay = true)
                    }
                }
                .onFailure { err -> toast(err.message ?: "Could not load album", true) }
        }
    }

    fun addAlbumToQueue(album: FfiAlbum) {
        val c = client ?: return
        requests.scope.launch {
            val loaded = requests.io {
                if (album.tracks.isNotEmpty()) Result.success(album.tracks)
                else runCatching { c.album(album.id).tracks }
            }
            loaded
                .onSuccess { tracks ->
                    if (tracks.isEmpty()) {
                        toast("No tracks to queue", true)
                    } else if (_ui.value.queue.isEmpty()) {
                        playTracks(tracks, 0, 0L, autoplay = false)
                        toast("Queued \"${album.name}\"", false)
                    } else {
                        tracks.forEach { tr ->
                            trackCache[tr.id] = tr
                            controller?.addMediaItem(mediaItem(tr))
                        }
                        _ui.value = _ui.value.copy(queue = _ui.value.queue + tracks)
                        saveLocalQueue()
                        toast("Added \"${album.name}\" to queue", false)
                    }
                }
                .onFailure { err -> toast(err.message ?: "Could not queue album", true) }
        }
    }

    private fun computeRelatedArtists(artist: FfiArtist, albums: List<FfiAlbum>): List<FfiArtist> {
        val currentGenres =
            albums.mapNotNull { it.genre.trim().lowercase().takeIf { g -> g.isNotEmpty() } }.toSet()
        val seen = linkedMapOf<String, FfiArtist>()
        val isSelf: (String, String) -> Boolean = { id, name ->
            (artist.id.isNotBlank() && id == artist.id) ||
                name.equals(artist.name, ignoreCase = true)
        }
        // 1. Collaborating artists credited on this artist's albums
        albums.forEach { album ->
            album.artists.forEach { credit ->
                if (credit.name.isNotBlank() && !isSelf(credit.id, credit.name)) {
                    val known =
                        _ui.value.artists.firstOrNull {
                            (credit.id.isNotBlank() && it.id == credit.id) ||
                                it.name.equals(credit.name, ignoreCase = true)
                        }
                    val key =
                        known?.id?.ifBlank { null } ?: credit.id.ifBlank { credit.name.lowercase() }
                    seen.putIfAbsent(
                        key,
                        known
                            ?: FfiArtist(
                                id = credit.id,
                                name = credit.name,
                                albumCount = 0u,
                                coverArt = album.coverArt,
                                starred = "",
                                albums = emptyList(),
                            ),
                    )
                }
            }
        }
        // 2. Artists sharing genres in the loaded library
        if (currentGenres.isNotEmpty()) {
            _ui.value.albums.forEach { other ->
                if (
                    other.genre.trim().lowercase() in currentGenres &&
                        !isSelf(other.artistId, other.artist)
                ) {
                    val known =
                        _ui.value.artists.firstOrNull {
                            (other.artistId.isNotBlank() && it.id == other.artistId) ||
                                it.name.equals(other.artist, ignoreCase = true)
                        }
                    if (known != null) {
                        seen.putIfAbsent(known.id, known)
                    } else if (other.artist.isNotBlank()) {
                        val key = other.artistId.ifBlank { other.artist.lowercase() }
                        seen.putIfAbsent(
                            key,
                            FfiArtist(
                                id = other.artistId,
                                name = other.artist,
                                albumCount = 1u,
                                coverArt = other.coverArt,
                                starred = "",
                                albums = emptyList(),
                            ),
                        )
                    }
                }
            }
        }
        // 3. Fallback to popular artists from the library if the server lacks genre/credit metadata
        if (seen.size < 4) {
            _ui.value.artists
                .filter { !isSelf(it.id, it.name) }
                .sortedByDescending { it.albumCount }
                .take(10)
                .forEach { seen.putIfAbsent(it.id, it) }
        }
        return seen.values.take(12).toList()
    }

    fun openTrackAlbum(track: FfiTrack) {
        val known =
            _ui.value.albums.firstOrNull {
                (track.albumId.isNotBlank() && it.id == track.albumId) ||
                    (track.album.isNotBlank() && it.name.equals(track.album, ignoreCase = true))
            }
        if (known != null) {
            openAlbum(known)
        } else if (track.albumId.isNotBlank()) {
            openAlbum(
                FfiAlbum(
                    id = track.albumId,
                    name = track.album.ifBlank { "Album" },
                    artist = track.artist,
                    artistId = track.artistId,
                    artists = track.artists,
                    year = 0u,
                    songCount = 0u,
                    duration = 0u,
                    coverArt = track.coverArt,
                    genre = "",
                    starred = "",
                    created = "",
                    tracks = emptyList(),
                )
            )
        } else {
            toast("Album unavailable for this track", true)
        }
    }

    fun addTrackToPlaylist(playlistId: String, playlistName: String, track: FfiTrack) {
        val c = client ?: return
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    c.updatePlaylist(
                        playlistId = playlistId,
                        name = null,
                        comment = null,
                        public = null,
                        songIdsToAdd = listOf(track.id),
                        songIndicesToRemove = emptyList(),
                    )
                }
            }
            result
                .onSuccess {
                    toast("Added \"${track.title}\" to $playlistName", false)
                }
                .onFailure { err ->
                    toast(err.message ?: "Could not add to playlist", true)
                }
        }
    }

    fun removeTrackFromPlaylist(playlistId: String, index: Int, title: String) {
        val c = client ?: return
        val currentTracks =
            _ui.value.selectedPlaylist?.takeIf { it.id == playlistId }?.tracks ?: return
        val expected = currentTracks.map { it.id }
        if (index !in expected.indices) return
        val removedTrack = currentTracks[index]
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    val latest = c.playlist(playlistId)
                    require(latest.tracks.map { it.id } == expected) {
                        "Playlist changed on another device. Reopen it before removing tracks."
                    }
                    c.updatePlaylist(
                        playlistId = playlistId,
                        name = null,
                        comment = null,
                        public = null,
                        songIdsToAdd = emptyList(),
                        songIndicesToRemove = listOf(index.toUInt()),
                    )
                    c.playlist(playlistId)
                }
            }
            result
                .onSuccess { updated ->
                    removedPlaylistTrackBackup = Triple(playlistId, index, removedTrack)
                    if (_ui.value.selectedPlaylist?.id == playlistId) {
                        _ui.value = _ui.value.copy(selectedPlaylist = updated)
                    }
                    toastWithAction(
                        "Removed \"$title\" from playlist",
                        "Undo",
                        "undo_remove_playlist_track",
                    )
                }
                .onFailure { err ->
                    toast(err.message ?: "Could not remove from playlist", true)
                }
        }
    }

    fun shareTrack(context: Context, track: FfiTrack) {
        val url =
            lastFmUrl(track.artist, track.album.takeIf { it.isNotBlank() })
                ?: lastFmUrl(track.artist, null)
        if (url == null) {
            toast("Artist info unavailable for sharing", true)
            return
        }
        val clipboard =
            context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
        clipboard.setPrimaryClip(android.content.ClipData.newPlainText("muscx link", url))
        toast("Last.fm link copied", false)
    }

    fun openPlaylist(playlist: FfiPlaylist) {
        val c = client ?: return
        rememberPage()
        val prev =
            if (_ui.value.tab in listOf(AppTab.Home, AppTab.Search, AppTab.Library)) _ui.value.tab
            else _ui.value.previousTab
        _ui.value =
            _ui.value.copy(
                busy = true,
                selectedPlaylist = playlist,
                selectedAlbum = null,
                previousTab = prev,
                tab = AppTab.PlaylistDetail,
            )
        requests.scope.launch {
            val loaded = requests.io { runCatching { c.playlist(playlist.id) } }
            if (
                _ui.value.tab != AppTab.PlaylistDetail ||
                    _ui.value.selectedPlaylist?.id != playlist.id
            )
                return@launch
            loaded
                .onSuccess { full ->
                    full.tracks.forEach { trackCache[it.id] = it }
                    _ui.value = _ui.value.copy(selectedPlaylist = full, busy = false)
                }
                .onFailure { err ->
                    _ui.value = _ui.value.copy(busy = false)
                    toast(err.message ?: "Could not load playlist", true)
                }
        }
    }

    private fun rememberPage() {
        if (history.size >= 64) history.removeFirst()
        history.addLast(_ui.value)
    }

    fun navigateBack() {
        val old = history.removeLastOrNull()
        if (old == null) {
            _ui.value = _ui.value.copy(tab = AppTab.Home)
            return
        }
        _ui.value =
            _ui.value.copy(
                tab = old.tab,
                previousTab = old.previousTab,
                selectedAlbum = old.selectedAlbum,
                selectedArtist = old.selectedArtist,
                selectedPlaylist = old.selectedPlaylist,
                artistAlbums = old.artistAlbums,
                artistTopTracks = old.artistTopTracks,
                artistAppearsOn = old.artistAppearsOn,
                relatedArtists = old.relatedArtists,
                artistBio = old.artistBio,
                artistLastFmUrl = old.artistLastFmUrl,
                similarArtistsFromServer = old.similarArtistsFromServer,
                moreByArtist = old.moreByArtist,
                collectionKind = old.collectionKind,
                collectionQuery = old.collectionQuery,
                collectionResults = old.collectionResults,
            )
    }

    fun openOverlay(tab: AppTab) {
        if (_ui.value.tab == tab) return
        rememberPage()
        _ui.value = _ui.value.copy(previousTab = _ui.value.tab, tab = tab)
    }

    fun setTab(tab: AppTab) {
        history.clear()
        _ui.value = _ui.value.copy(tab = tab, previousTab = tab)
    }

    fun openCollection(kind: LibraryKind) {
        rememberPage()
        _ui.value =
            _ui.value.copy(
                tab = AppTab.Collection,
                previousTab = AppTab.Library,
                collectionKind = kind,
                collectionQuery = "",
                collectionResults = null,
            )
        loadCollection()
    }

    fun updateCollectionQuery(query: String) {
        _ui.value = _ui.value.copy(collectionQuery = query)
        if (_ui.value.collectionKind == LibraryKind.Songs) loadCollection()
    }

    private fun loadCollection() {
        collectionJob?.cancel()
        val c = client ?: return
        val kind = _ui.value.collectionKind
        if (kind != LibraryKind.Songs && kind != LibraryKind.Favorites) return
        val query = _ui.value.collectionQuery
        collectionJob =
            requests.scope.launch {
                if (query.isNotBlank()) delay(300)
                _ui.value = _ui.value.copy(collectionBusy = true, collectionLoadingMore = false)
                val result = requests.io {
                    runCatching {
                        if (kind == LibraryKind.Favorites) c.starred()
                        else c.searchPaged(query, 100u, 0u, 0u, 0u, 0u, 0u)
                    }
                }
                result
                    .onSuccess { res ->
                        res.tracks.forEach { trackCache[it.id] = it }
                        _ui.value =
                            _ui.value.copy(
                                collectionResults = res,
                                collectionBusy = false,
                                collectionHasMoreSongs =
                                    kind == LibraryKind.Songs && res.tracks.size >= 100,
                            )
                    }
                    .onFailure {
                        _ui.value = _ui.value.copy(collectionBusy = false)
                        toast("Could not load this collection", true)
                    }
            }
    }

    fun setReplayGainMode(mode: String) {
        val safe = if (mode in listOf("album", "track", "off")) mode else "album"
        audioPrefs.replayGainMode = safe
        _ui.value = _ui.value.copy(replayGainMode = safe)
        val args = Bundle().apply { putString(MuscxPlaybackService.ARG_MODE, safe) }
        controller?.sendCustomCommand(
            SessionCommand(MuscxPlaybackService.CMD_SET_REPLAYGAIN, Bundle.EMPTY),
            args,
        )
    }

    fun setWifiQuality(quality: StreamQuality) {
        audioPrefs.wifiQuality = quality
        _ui.value = _ui.value.copy(wifiQuality = quality)
    }

    fun setCellularQuality(quality: StreamQuality) {
        audioPrefs.cellularQuality = quality
        _ui.value = _ui.value.copy(cellularQuality = quality)
    }

    private fun activeStreamQuality(): StreamQuality {
        val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        val caps = cm?.activeNetwork?.let { cm.getNetworkCapabilities(it) }
        val onCellular =
            caps != null &&
                caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) &&
                !caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                !caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
        return if (onCellular) audioPrefs.cellularQuality else audioPrefs.wifiQuality
    }

    fun refreshDownloadsState() {
        val acctKey = client?.let { accountKeyFor(it) }
        if (acctKey == null) {
            _ui.value =
                _ui.value.copy(
                    downloadedTracks = emptyList(),
                    downloadedIds = emptySet(),
                    downloadsTotalBytes = 0L,
                )
            return
        }
        scope.launch(Dispatchers.IO) {
            val list = downloadStore.listTracks(acctKey)
            val total = downloadStore.totalBytes(acctKey)
            _ui.value =
                _ui.value.copy(
                    downloadedTracks = list,
                    downloadedIds = list.map { it.id }.toSet(),
                    downloadsTotalBytes = total,
                )
        }
    }

    fun downloadTrack(track: FfiTrack) {
        downloadTracks(listOf(track), track.title)
    }

    fun downloadTracks(tracks: List<FfiTrack>, label: String) {
        val c = client ?: run {
            toast("Connect to a server first", true)
            return
        }
        val pending =
            tracks.filter {
                it.id !in _ui.value.downloadedIds &&
                    _ui.value.downloadTasks[it.id]?.status !in
                        listOf(DownloadStatus.Queued, DownloadStatus.Downloading)
            }
        if (pending.isEmpty()) {
            toast("$label is already downloaded", false)
            return
        }
        pending.forEach { cancelledDownloads.remove(it.id) }
        val queuedMap = pending.associate { it.id to DownloadTask(it, DownloadStatus.Queued) }
        _ui.value =
            _ui.value.copy(
                downloadingIds = _ui.value.downloadingIds + pending.map { it.id },
                downloadTasks = _ui.value.downloadTasks + queuedMap,
            )
        toast(
            if (pending.size == 1) "Downloading \"${pending.first().title}\"…"
            else "Queued ${pending.size} tracks for download",
            false,
        )
        val batchGen = downloadBatchGeneration
        val storeGen = downloadStore.currentGeneration()
        val acctKey = accountKeyFor(c)
        val job =
            requests.scope.launch {
                var ok = 0
                var failed = 0
                for (tr in pending) {
                    if (!isActive || batchGen != downloadBatchGeneration) break
                    if (cancelledDownloads.remove(tr.id)) {
                        removeTaskState(tr.id)
                        continue
                    }
                    updateDownloadTask(
                        tr.id,
                        DownloadTask(
                            tr,
                            DownloadStatus.Downloading,
                            0L,
                            tr.size.toLong().takeIf { it > 0L } ?: -1L,
                        ),
                    )
                    val res = requests.io {
                        runCatching {
                            val url = c.downloadUrl(tr.id)
                            downloadStore
                                .download(
                                    track = tr,
                                    url = url,
                                    accountKey = acctKey,
                                    expectedGeneration = storeGen,
                                    onCall = { call ->
                                        if (batchGen != downloadBatchGeneration) {
                                            call.cancel()
                                        } else {
                                            activeDownloadCalls[tr.id] = call
                                        }
                                    },
                                    isCancelled = {
                                        tr.id in cancelledDownloads ||
                                            batchGen != downloadBatchGeneration
                                    },
                                    onProgress = { read, total ->
                                        scope.launch {
                                            if (batchGen != downloadBatchGeneration) return@launch
                                            val existing =
                                                _ui.value.downloadTasks[tr.id] ?: return@launch
                                            if (existing.status == DownloadStatus.Downloading) {
                                                updateDownloadTask(
                                                    tr.id,
                                                    existing.copy(
                                                        bytesRead = read,
                                                        totalBytes = total,
                                                    ),
                                                )
                                            }
                                        }
                                    },
                                )
                                .getOrThrow()
                        }
                    }
                    activeDownloadCalls.remove(tr.id)
                    if (batchGen != downloadBatchGeneration) break
                    if (cancelledDownloads.remove(tr.id)) {
                        removeTaskState(tr.id)
                        continue
                    }
                    res
                        .onSuccess {
                            ok++
                            removeTaskState(tr.id)
                            refreshDownloadsState()
                        }
                        .onFailure { err ->
                            failed++
                            updateDownloadTask(
                                tr.id,
                                DownloadTask(
                                    track = tr,
                                    status = DownloadStatus.Failed,
                                    errorMessage = err.message ?: "Download failed",
                                ),
                            )
                        }
                }
                if (batchGen != downloadBatchGeneration) return@launch
                if (pending.size == 1 && ok == 1) {
                    toast("Downloaded \"${pending.first().title}\"", false)
                } else if (ok > 0 || failed > 0) {
                    val msg =
                        if (failed == 0) "Downloaded $ok tracks from $label"
                        else "Downloaded $ok tracks ($failed failed)"
                    toast(msg, failed > 0 && ok == 0)
                }
            }
        activeDownloadJobs.add(job)
        job.invokeOnCompletion { activeDownloadJobs.remove(job) }
    }

    private fun updateDownloadTask(trackId: String, task: DownloadTask) {
        _ui.value =
            _ui.value.copy(
                downloadTasks = _ui.value.downloadTasks + (trackId to task),
                downloadingIds =
                    if (task.status == DownloadStatus.Failed) _ui.value.downloadingIds - trackId
                    else _ui.value.downloadingIds + trackId,
            )
    }

    private fun removeTaskState(trackId: String) {
        _ui.value =
            _ui.value.copy(
                downloadTasks = _ui.value.downloadTasks - trackId,
                downloadingIds = _ui.value.downloadingIds - trackId,
            )
    }

    fun cancelDownload(trackId: String) {
        val status = _ui.value.downloadTasks[trackId]?.status
        val hasActive =
            activeDownloadCalls.containsKey(trackId) ||
                status == DownloadStatus.Queued ||
                status == DownloadStatus.Downloading
        if (hasActive) {
            cancelledDownloads.add(trackId)
        }
        activeDownloadCalls.remove(trackId)?.cancel()
        removeTaskState(trackId)
    }

    fun retryDownload(trackId: String) {
        val task = _ui.value.downloadTasks[trackId] ?: return
        removeTaskState(trackId)
        downloadTrack(task.track)
    }

    fun retryAllFailedDownloads() {
        val failed =
            _ui.value.downloadTasks.values
                .filter { it.status == DownloadStatus.Failed }
                .map { it.track }
        if (failed.isEmpty()) return
        failed.forEach { removeTaskState(it.id) }
        downloadTracks(failed, "failed downloads")
    }

    fun dismissFailedDownload(trackId: String) {
        removeTaskState(trackId)
    }

    fun removeDownload(trackId: String) {
        val acctKey = client?.let { accountKeyFor(it) }
        cancelDownload(trackId)
        scope.launch(Dispatchers.IO) {
            downloadStore.remove(trackId, acctKey)
            refreshDownloadsState()
        }
        toast("Removed download", false)
    }

    fun clearAllDownloads() {
        cancelActiveDownloads()
        _ui.value = _ui.value.copy(downloadTasks = emptyMap(), downloadingIds = emptySet())
        scope.launch(Dispatchers.IO) {
            downloadStore.clear(onlyIfPendingClear = true)
            refreshDownloadsState()
        }
        toast("Cleared all downloads", false)
    }

    fun createPlaylist(name: String, initialSongIds: List<String> = emptyList()) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) {
            toast("Enter a playlist name", true)
            return
        }
        val c = client ?: return
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    val created = c.createPlaylist(trimmed, initialSongIds)
                    val refreshed = runCatching { c.library().playlists }.getOrNull()
                    created to refreshed
                }
            }
            result
                .onSuccess { (created, refreshed) ->
                    val updatedList =
                        refreshed ?: (_ui.value.playlists + created).distinctBy { it.id }
                    _ui.value = _ui.value.copy(playlists = updatedList)
                    toast("Created playlist \"$trimmed\"", false)
                }
                .onFailure { err ->
                    toast(err.message ?: "Could not create playlist", true)
                }
        }
    }

    fun renamePlaylist(playlistId: String, newName: String) {
        val trimmed = newName.trim()
        if (trimmed.isEmpty()) {
            toast("Enter a playlist name", true)
            return
        }
        val c = client ?: return
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    c.updatePlaylist(
                        playlistId = playlistId,
                        name = trimmed,
                        comment = null,
                        public = null,
                        songIdsToAdd = emptyList(),
                        songIndicesToRemove = emptyList(),
                    )
                    c.playlist(playlistId)
                }
            }
            result
                .onSuccess { updated ->
                    _ui.value =
                        _ui.value.copy(
                            selectedPlaylist =
                                if (_ui.value.selectedPlaylist?.id == playlistId) updated
                                else _ui.value.selectedPlaylist,
                            playlists =
                                _ui.value.playlists.map {
                                    if (it.id == playlistId) it.copy(name = trimmed) else it
                                },
                        )
                    toast("Renamed playlist to \"$trimmed\"", false)
                }
                .onFailure { err ->
                    toast(err.message ?: "Could not rename playlist", true)
                }
        }
    }

    fun deletePlaylist(playlistId: String, playlistName: String) {
        val c = client ?: return
        requests.scope.launch {
            val result = requests.io { runCatching { c.deletePlaylist(playlistId) } }
            result
                .onSuccess {
                    _ui.value =
                        _ui.value.copy(
                            playlists = _ui.value.playlists.filterNot { it.id == playlistId },
                            selectedPlaylist =
                                if (_ui.value.selectedPlaylist?.id == playlistId) null
                                else _ui.value.selectedPlaylist,
                        )
                    toast("Deleted \"$playlistName\"", false)
                    if (_ui.value.tab == AppTab.PlaylistDetail) navigateBack()
                }
                .onFailure { err ->
                    toast(err.message ?: "Could not delete playlist", true)
                }
        }
    }

    fun setVolume(volume: Int) {
        val v = volume.coerceIn(0, 100)
        controller?.volume = v / 100f
        _ui.value = _ui.value.copy(volume = v)
    }

    fun clearStatus() {
        _ui.value =
            _ui.value.copy(
                status = "",
                error = false,
                statusActionLabel = null,
                statusActionId = null,
            )
    }

    fun toggleShuffle() {
        setShuffle(!_ui.value.shuffle)
    }

    fun setShuffle(enabled: Boolean) {
        // Keep Media3 sequential so our dispersed queue order and gapless prefetch are preserved.
        controller?.shuffleModeEnabled = false
        val s = _ui.value
        if (enabled && s.queue.size > 2) {
            val curIdx = s.currentIndex?.takeIf { it in s.queue.indices }
            if (curIdx != null) {
                val others = s.queue.filterIndexed { i, _ -> i != curIdx }
                val dispersed = DispersedShuffle.shuffle(others)
                val currentTrack = s.queue[curIdx]
                val reordered = listOf(currentTrack) + dispersed
                val player = controller
                if (player != null) {
                    val tailItems =
                        runCatching { dispersed.map { mediaItem(it) } }.getOrDefault(emptyList())
                    if (tailItems.size == dispersed.size) {
                        if (curIdx + 1 < s.queue.size) {
                            player.removeMediaItems(curIdx + 1, s.queue.size)
                        }
                        if (curIdx > 0) {
                            player.removeMediaItems(0, curIdx)
                        }
                        player.addMediaItems(1, tailItems)
                        _ui.value = s.copy(shuffle = true, queue = reordered, currentIndex = 0)
                        return
                    }
                } else {
                    _ui.value = s.copy(shuffle = true, queue = reordered, currentIndex = 0)
                    return
                }
            }
        }
        _ui.value = s.copy(shuffle = enabled)
    }

    fun cycleRepeat() {
        val next =
            when (_ui.value.repeat) {
                "off" -> "all"
                "all" -> "one"
                else -> "off"
            }
        setRepeat(next)
    }

    fun setRepeat(mode: String) {
        controller?.repeatMode =
            when (mode) {
                "all" -> Player.REPEAT_MODE_ALL
                "one" -> Player.REPEAT_MODE_ONE
                else -> Player.REPEAT_MODE_OFF
            }
        _ui.value = _ui.value.copy(repeat = mode)
    }

    fun setSearchFilter(filter: SearchFilter) {
        _ui.value = _ui.value.copy(searchFilter = filter)
    }

    fun toggleTrackFavorite(track: FfiTrack) {
        val c = client ?: return
        val currentlyStarred =
            _ui.value.trackFavoriteOverrides[track.id] ?: track.starred.isNotBlank()
        val next = !currentlyStarred
        _ui.value =
            _ui.value.copy(
                trackFavoriteOverrides = _ui.value.trackFavoriteOverrides + (track.id to next)
            )
        requests.scope.launch {
            val result = requests.io {
                runCatching { c.setFavorite(track.id, next, FfiFavoriteKind.TRACK) }
            }
            result.onFailure { err ->
                _ui.value =
                    _ui.value.copy(
                        trackFavoriteOverrides =
                            _ui.value.trackFavoriteOverrides + (track.id to currentlyStarred)
                    )
                toast(err.message ?: "Could not update favorite", true)
            }
        }
    }

    fun playNext(track: FfiTrack) {
        if (_ui.value.currentIndex == null) {
            playTracks(listOf(track), 0, autoplay = false)
            return
        }
        val s = _ui.value
        val index = (s.currentIndex!! + 1).coerceAtMost(s.queue.size)
        val items = s.queue.toMutableList().also { it.add(index, track) }
        trackCache[track.id] = track
        controller?.addMediaItem(index, mediaItem(track))
        _ui.value = s.copy(queue = items)
        saveLocalQueue()
        toast("Added to play next", false)
    }

    fun addToQueue(track: FfiTrack) {
        if (_ui.value.queue.isEmpty()) {
            playTracks(listOf(track), 0, autoplay = false)
            return
        }
        trackCache[track.id] = track
        controller?.addMediaItem(mediaItem(track))
        _ui.value = _ui.value.copy(queue = _ui.value.queue + track)
        saveLocalQueue()
        toast("Added to queue", false)
    }

    fun removeFromQueue(index: Int) {
        val s = _ui.value
        if (index !in s.queue.indices) return
        cancelIncomingPlayback()
        val removed = s.queue[index]
        removedQueueTrackBackup = index to removed
        val updated = s.queue.toMutableList().also { it.removeAt(index) }
        controller?.removeMediaItem(index)
        _ui.value =
            s.copy(
                queue = updated,
                currentIndex = controller?.currentMediaItemIndex?.takeIf { it in updated.indices },
                playing = controller?.isPlaying == true,
            )
        saveLocalQueue()
        toastWithAction("Removed \"${removed.title}\"", "Undo", "undo_remove_queue_track")
    }

    fun moveQueueItem(fromIndex: Int, toIndex: Int) {
        val s = _ui.value
        if (fromIndex !in s.queue.indices || toIndex !in s.queue.indices || fromIndex == toIndex) {
            return
        }
        val currentIdx = s.currentIndex ?: -1
        if (fromIndex <= currentIdx || toIndex <= currentIdx) return
        val updated = s.queue.toMutableList()
        val item = updated.removeAt(fromIndex)
        updated.add(toIndex, item)
        controller?.let { c ->
            c.removeMediaItem(fromIndex)
            c.addMediaItem(toIndex, mediaItem(item))
        }
        _ui.value = s.copy(queue = updated)
        saveLocalQueue()
    }

    fun clearQueue() {
        val s = _ui.value
        if (s.queue.isNotEmpty()) {
            clearedQueueBackup =
                QueueStore.Snapshot(
                    tracks = s.queue,
                    currentIndex = (s.currentIndex ?: 0).coerceIn(0, s.queue.lastIndex),
                    positionMs = s.positionMs.coerceAtLeast(0L),
                    shuffle = s.shuffle,
                    repeat = s.repeat,
                )
        }
        cancelIncomingPlayback()
        controller?.stop()
        controller?.clearMediaItems()
        _ui.value =
            _ui.value.copy(
                queue = emptyList(),
                currentIndex = null,
                playing = false,
                positionMs = 0L,
            )
        val version = ++localSaveVersion
        scope.launch(Dispatchers.IO) {
            localQueueSaveLock.withLock {
                if (version != localSaveVersion) return@withLock
                queueStore.clear()
            }
        }
        if (clearedQueueBackup != null) {
            toastWithAction("Queue cleared", "Undo", "undo_clear_queue")
        }
    }

    fun runStatusAction(actionId: String) {
        when (actionId) {
            "undo_clear_queue" -> {
                val snap = clearedQueueBackup ?: return
                clearedQueueBackup = null
                _ui.value = _ui.value.copy(shuffle = snap.shuffle, repeat = snap.repeat)
                loadPlayback(
                    tracks = snap.tracks,
                    startIndex = snap.currentIndex,
                    positionMs = snap.positionMs,
                    autoplay = false,
                    claim = false,
                )
            }
            "undo_remove_queue_track" -> {
                val (idx, track) = removedQueueTrackBackup ?: return
                removedQueueTrackBackup = null
                val s = _ui.value
                val target = idx.coerceIn(0, s.queue.size)
                val updated = s.queue.toMutableList().also { it.add(target, track) }
                controller?.addMediaItem(target, mediaItem(track))
                _ui.value =
                    s.copy(
                        queue = updated,
                        currentIndex =
                            controller?.currentMediaItemIndex?.takeIf { it in updated.indices }
                                ?: s.currentIndex,
                    )
            }
            "undo_remove_playlist_track" -> {
                val (playlistId, _, track) = removedPlaylistTrackBackup ?: return
                removedPlaylistTrackBackup = null
                val c = client ?: return
                requests.scope.launch {
                    val result = requests.io {
                        runCatching {
                            c.updatePlaylist(
                                playlistId = playlistId,
                                name = null,
                                comment = null,
                                public = null,
                                songIdsToAdd = listOf(track.id),
                                songIndicesToRemove = emptyList(),
                            )
                            c.playlist(playlistId)
                        }
                    }
                    result
                        .onSuccess { updated ->
                            if (_ui.value.selectedPlaylist?.id == playlistId) {
                                _ui.value = _ui.value.copy(selectedPlaylist = updated)
                            }
                            toast("Restored \"${track.title}\" to playlist", false)
                        }
                        .onFailure { err ->
                            toast(err.message ?: "Could not undo removal", true)
                        }
                }
            }
            "retry_playback" -> {
                val s = _ui.value
                val idx = s.currentIndex ?: return
                playTracks(s.queue, idx, s.positionMs, autoplay = true)
            }
        }
        clearStatus()
    }

    fun loadLyricsForCurrent() {
        val c = client ?: return
        val track = _ui.value.currentTrack ?: return
        if (_ui.value.lyricsTrackId == track.id && _ui.value.currentLyrics.isNotEmpty()) return
        _ui.value =
            _ui.value.copy(lyricsBusy = true, lyricsTrackId = track.id, currentLyrics = emptyList())
        requests.scope.launch {
            val result = requests.io {
                runCatching {
                    c.lyrics(track.id, track.artist, track.title, true)
                }
            }
            result
                .onSuccess { list ->
                    if (_ui.value.lyricsTrackId == track.id) {
                        _ui.value = _ui.value.copy(currentLyrics = list, lyricsBusy = false)
                    }
                }
                .onFailure {
                    if (_ui.value.lyricsTrackId == track.id) {
                        _ui.value = _ui.value.copy(lyricsBusy = false)
                    }
                }
        }
    }

    fun playShuffled(tracks: List<FfiTrack>) {
        if (tracks.isEmpty()) return
        val shuffled = DispersedShuffle.shuffle(tracks)
        _ui.value = _ui.value.copy(shuffle = true)
        controller?.shuffleModeEnabled = false
        playTracks(shuffled, 0, 0L, autoplay = true)
        toast(
            "Shuffled ${shuffled.size} ${if (shuffled.size == 1) "song" else "songs"} into queue",
            false,
        )
    }

    fun toggleAlbumFavorite(album: FfiAlbum) {
        val c = client ?: return
        val currentlyStarred = _ui.value.favoriteOverrides[album.id] ?: album.starred.isNotBlank()
        val next = !currentlyStarred
        _ui.value =
            _ui.value.copy(favoriteOverrides = _ui.value.favoriteOverrides + (album.id to next))
        requests.scope.launch {
            val result = requests.io {
                runCatching { c.setFavorite(album.id, next, FfiFavoriteKind.ALBUM) }
            }
            result
                .onSuccess {
                    toast(if (next) "Added album to favorites" else "Removed from favorites", false)
                }
                .onFailure { err ->
                    _ui.value =
                        _ui.value.copy(
                            favoriteOverrides =
                                _ui.value.favoriteOverrides + (album.id to currentlyStarred)
                        )
                    toast(err.message ?: "Could not update favorite", true)
                }
        }
    }

    private fun mediaItem(track: FfiTrack, artworkBytes: ByteArray? = null): MediaItem {
        val cachedBytes = artworkBytes ?: track.coverArt.takeIf { it.isNotBlank() }?.let { coverBytesCache.get(it) }
        val meta =
            MediaMetadata.Builder()
                .setTitle(track.title)
                .setArtist(track.artist)
                .setAlbumTitle(track.album)
                .apply {
                    if (cachedBytes != null) {
                        setArtworkData(cachedBytes, MediaMetadata.PICTURE_TYPE_FRONT_COVER)
                    }
                }
                .build()
        val clientRef = client ?: error("Connect to a server first")
        val localUri = downloadStore.localUri(track.id, accountKeyFor(clientRef))
        val uri =
            localUri
                ?: run {
                    val q = activeStreamQuality()
                    android.net.Uri.parse(clientRef.streamUrl(track.id, q.format, q.maxBitRate))
                }
        return MediaItem.Builder()
            .setMediaId(track.id)
            .setUri(uri)
            .setMediaMetadata(meta)
            .build()
    }

    private fun cancelIncomingPlayback() {
        playbackVersion++
        pendingClaim = false
        pendingAutoplay = false
        connectBridge.cancelIncoming()
        incoming = null
    }

    fun playTracks(
        tracks: List<FfiTrack>,
        startIndex: Int,
        positionMs: Long = 0L,
        autoplay: Boolean = true,
    ) {
        cancelIncomingPlayback()
        loadPlayback(tracks, startIndex, positionMs, autoplay, claim = true)
    }

    private fun loadPlayback(
        tracks: List<FfiTrack>,
        startIndex: Int,
        positionMs: Long,
        autoplay: Boolean,
        claim: Boolean,
    ): Boolean {
        if (tracks.isEmpty()) return false
        val player =
            controller
                ?: run {
                    toast("Audio service is still starting. Try again.", true)
                    return false
                }
        val items = runCatching {
            tracks.map { mediaItem(it) }
        }
            .getOrElse {
                toast("Could not prepare stream URLs", true)
                return false
            }
        tracks.forEach { trackCache[it.id] = it }
        val index = startIndex.coerceIn(0, tracks.lastIndex)
        _ui.value =
            _ui.value.copy(
                queue = tracks,
                currentIndex = index,
                positionMs = positionMs.coerceAtLeast(0),
                playing = false,
            )
        player.pause()
        player.setMediaItems(items, index, positionMs.coerceAtLeast(0))
        player.shuffleModeEnabled = false
        player.repeatMode =
            when (_ui.value.repeat) {
                "all" -> Player.REPEAT_MODE_ALL
                "one" -> Player.REPEAT_MODE_ONE
                else -> Player.REPEAT_MODE_OFF
            }
        player.volume = _ui.value.volume / 100f
        val needsClaim =
            claim &&
                connectBridge.state.value.connected &&
                (!connectBridge.isLocalActive() || outgoing)
        // When starting locally, set playWhenReady BEFORE prepare() so libmpv starts directly
        // with pause=no instead of loading paused and immediately unpausing.
        if (needsClaim) {
            player.playWhenReady = false
            player.prepare()
            pendingAutoplay = autoplay
            outgoing = false
            pendingClaim = true
            if (!connectBridge.sendState(_ui.value.copy(playing = autoplay), claim = true)) {
                pendingClaim = false
                pendingAutoplay = false
                toast("Relay unavailable. Reconnect to resume here.", true)
                return false
            }
        } else if (incoming == null) {
            player.playWhenReady = autoplay
            player.prepare()
            pendingAutoplay = false
        } else {
            player.playWhenReady = false
            player.prepare()
            pendingAutoplay = autoplay
        }
        saveLocalQueue()
        return true
    }

    fun togglePlay() {
        val player = controller ?: return
        if (_ui.value.currentTrack == null) return
        if (player.playWhenReady) {
            player.pause()
            pendingAutoplay = false
            saveLocalQueue()
            saveRemoteQueue(silent = true)
        } else {
            val s = _ui.value
            playTracks(s.queue, s.currentIndex ?: 0, s.positionMs, autoplay = true)
        }
    }

    fun seekTo(ms: Long) {
        if (incoming != null) cancelIncomingPlayback()
        controller?.seekTo(ms.coerceAtLeast(0))
        syncPlayer()
    }

    fun nextTrack() {
        cancelIncomingPlayback()
        controller?.seekToNextMediaItem()
        syncPlayer()
    }

    fun previousTrack() {
        cancelIncomingPlayback()
        controller?.seekToPrevious()
        syncPlayer()
    }

    private fun syncPlayer() {
        val player = controller ?: return
        if (_ui.value.queue.isEmpty()) {
            if (player.mediaItemCount > 0) {
                val adopted =
                    (0 until player.mediaItemCount).map { idx ->
                        val item = player.getMediaItemAt(idx)
                        trackCache[item.mediaId]
                            ?: FfiTrack(
                                id = item.mediaId,
                                title = item.mediaMetadata.title?.toString().orEmpty(),
                                artist = item.mediaMetadata.artist?.toString().orEmpty(),
                                album = item.mediaMetadata.albumTitle?.toString().orEmpty(),
                                albumId = "",
                                artistId = "",
                                duration = 0u,
                                size = 0u,
                                suffix = "",
                                contentType = "",
                                coverArt = "",
                                bitRate = 0u,
                                bitDepth = 0u,
                                samplingRate = 0u,
                                track = 0u,
                                discNumber = 0u,
                                starred = "",
                                artists = emptyList(),
                                userRating = 0u,
                            )
                    }
                val adoptedIndex =
                    player.currentMediaItemIndex.takeIf { it in adopted.indices } ?: 0
                val adoptedRepeat =
                    when (player.repeatMode) {
                        Player.REPEAT_MODE_ALL -> "all"
                        Player.REPEAT_MODE_ONE -> "one"
                        else -> "off"
                    }
                localQueueRestored = true
                _ui.value =
                    _ui.value.copy(
                        queue = adopted,
                        currentIndex = adoptedIndex,
                        positionMs = player.currentPosition.coerceAtLeast(0L),
                        playing = player.isPlaying,
                        shuffle = player.shuffleModeEnabled,
                        repeat = adoptedRepeat,
                        volume = (player.volume * 100f).toInt().coerceIn(0, 100),
                    )
            } else {
                return
            }
        }
        if (incoming != null && player.playWhenReady) player.pause()
        if (
            connectBridge.state.value.connected &&
                incoming == null &&
                player.playWhenReady &&
                (outgoing || pendingClaim || !connectBridge.isLocalActive())
        ) {
            player.pause()
            if (!pendingClaim) {
                outgoing = false
                pendingClaim = true
                pendingAutoplay = true
                if (!connectBridge.sendState(_ui.value.copy(playing = true), claim = true)) {
                    pendingClaim = false
                    pendingAutoplay = false
                }
            }
        }
        val index = player.currentMediaItemIndex.takeIf { it in _ui.value.queue.indices }
        val posMs = player.currentPosition.coerceAtLeast(0)
        val isPlayingNow = player.isPlaying
        val nowMs = System.currentTimeMillis()
        var timerEnd = _ui.value.sleepTimerEndMs
        var timerEot = _ui.value.sleepTimerEndOfTrack
        var timerLabel = _ui.value.sleepTimerLabel
        val currentTrack = index?.let { _ui.value.queue.getOrNull(it) }
        if (timerEnd > 0L && nowMs >= timerEnd) {
            player.pause()
            timerEnd = 0L
            timerLabel = null
            toast("Sleep timer paused playback", false)
        } else if (timerEnd > 0L) {
            val minsLeft = ((timerEnd - nowMs + 59_999L) / 60_000L).coerceAtLeast(1L)
            timerLabel = "$minsLeft min"
        } else if (timerEot && sleepTimerTrackKey != null && currentTrack != null && index != null && "$index:${currentTrack.id}" != sleepTimerTrackKey) {
            player.pause()
            timerEot = false
            sleepTimerTrackKey = null
            timerLabel = null
            toast("Sleep timer paused at end of track", false)
        }
        _ui.value =
            _ui.value.copy(
                currentIndex = index,
                positionMs = posMs,
                playing = isPlayingNow,
                sleepTimerEndMs = timerEnd,
                sleepTimerEndOfTrack = timerEot,
                sleepTimerLabel = timerLabel,
            )
        if (index != null) {
            if (currentTrack != null) {
                maybeUpdateNotificationArtwork(index, currentTrack)
                maybeScrobble(index, currentTrack, isPlayingNow, posMs)
            }
        }
    }

    private fun maybeUpdateNotificationArtwork(index: Int, track: FfiTrack) {
        val coverId = track.coverArt
        if (coverId.isBlank()) return
        val key = "$index:${track.id}:$coverId"
        if (artworkUpdatedKey == key) return
        artworkUpdatedKey = key
        val existing = coverBytesCache.get(coverId)
        if (existing != null) {
            controller?.replaceMediaItem(index, mediaItem(track, existing))
            return
        }
        val c = client ?: return
        requests.scope.launch {
            val bytes = requests.io { runCatching { c.coverArt(coverId) }.getOrNull() } ?: return@launch
            coverBytesCache.put(coverId, bytes)
            if (
                _ui.value.currentIndex == index &&
                    _ui.value.queue.getOrNull(index)?.id == track.id
            ) {
                controller?.replaceMediaItem(index, mediaItem(track, bytes))
            }
        }
    }

    private fun maybeScrobble(index: Int, track: FfiTrack, playing: Boolean, posMs: Long) {
        if (!playing) return
        val c = client ?: return
        val sessionKey = "$index:${track.id}"
        if (scrobbleNowPlayingKey != sessionKey) {
            scrobbleNowPlayingKey = sessionKey
            val nowMs = System.currentTimeMillis().toULong()
            requests.scope.launch {
                requests.io { runCatching { c.scrobble(track.id, nowMs, false) } }
            }
        }
        val durSecs = track.duration.toLong()
        if (durSecs >= 30L && scrobbleSubmittedKey != sessionKey) {
            val thresholdMs = (durSecs * 500L).coerceAtMost(240_000L)
            if (posMs >= thresholdMs) {
                scrobbleSubmittedKey = sessionKey
                val nowMs = System.currentTimeMillis().toULong()
                requests.scope.launch {
                    requests.io { runCatching { c.scrobble(track.id, nowMs, true) } }
                }
            }
        }
    }

    private fun acknowledgeReadyTransfer() {
        val pending = incoming ?: return
        val player = controller ?: return
        if (
            pending.ready ||
                pending.generation != playbackVersion ||
                !connectBridge.incomingIsCurrent(pending.id)
        )
            return
        val current = _ui.value.currentTrack ?: return
        if (
            player.playbackState == Player.STATE_READY &&
                player.currentMediaItem?.mediaId == current.id &&
                player.currentMediaItemIndex == pending.index &&
                kotlin.math.abs(player.currentPosition - pending.position) < 750L
        ) {
            pending.ready = true
            if (!connectBridge.sendTransferAck(pending.id)) {
                incoming = null
                player.pause()
                toast("Handoff could not be confirmed", true)
            }
        }
    }

    fun setRelayUrl(url: String) {
        _ui.value = _ui.value.copy(relayUrl = url)
        relayPrefs.saveUrl(url)
    }

    fun saveRemoteQueue(silent: Boolean = false) {
        val c =
            client
                ?: run {
                    if (!silent) toast("Connect to a server first", true)
                    return
                }
        if (!connectBridge.canPersistQueue() || pendingClaim || outgoing || incoming != null) {
            if (!silent) toast("Resume playback here before saving this queue", true)
            return
        }
        val version = ++saveVersion
        val s = _ui.value
        if (silent && s.queue.isEmpty()) return
        val ids = s.queue.map { it.id }
        val currentIdx = s.currentIndex?.toUInt()
        val posMs = s.positionMs.toULong()
        val cached = indexBasedQueue
        requests.scope.launch {
            val result = queueSaveLock.withLock {
                if (version != saveVersion) return@withLock Result.success<Boolean?>(null)
                requests.io {
                    runCatching {
                        val useIndex = cached ?: c.supportsIndexBasedQueue()
                        c.savePlayQueue(ids, currentIdx, posMs, useIndex)
                        useIndex
                    }
                }
            }
            result
                .onSuccess { useIndex ->
                    if (useIndex != null) {
                        indexBasedQueue = useIndex
                        if (!silent) toast("Saved ${ids.size} tracks to server", false)
                    }
                }
                .onFailure { err ->
                    toast(err.message ?: "Failed to save queue", true)
                }
        }
    }

    fun loadRemoteQueue() {
        val c =
            client
                ?: run {
                    toast("Connect to a server first", true)
                    return
                }
        val cached = indexBasedQueue
        val version = playbackVersion
        requests.scope.launch {
            toast("Loading queue from server…", false)
            val result = requests.io {
                runCatching {
                    val useIndex = cached ?: c.supportsIndexBasedQueue()
                    useIndex to c.playQueue(useIndex)
                }
            }
            if (version != playbackVersion) return@launch
            result
                .onSuccess { (useIndex, remote) ->
                    indexBasedQueue = useIndex
                    if (remote == null) {
                        toast("No saved queue on server", false)
                    } else {
                        val start = remote.currentIndex?.toInt() ?: 0
                        playTracks(
                            remote.tracks,
                            start,
                            remote.positionMs.toLong(),
                            autoplay = false,
                        )
                        val from = remote.changedBy.ifBlank { "server" }
                        toast("Loaded ${remote.tracks.size} tracks from $from", false)
                        openOverlay(AppTab.Queue)
                    }
                }
                .onFailure { err ->
                    toast(err.message ?: "Failed to load queue", true)
                }
        }
    }

    fun handoffTo(targetDeviceId: String, targetName: String) {
        if (outgoing || incoming != null || !connectBridge.isLocalActive()) {
            toast("Start playback here before handing off", true)
            return
        }
        val s = _ui.value
        if (s.queue.isEmpty()) return
        controller?.pause()
        saveVersion++
        outgoing = true
        requests.scope.launch {
            queueSaveLock.withLock {}
            val error = connectBridge.sendTransfer(targetDeviceId, s)
            if (error != null) {
                outgoing = false
                toast(error, true)
            } else toast("Preparing playback on $targetName…", false)
        }
    }

    private fun handleConnectEvent(event: FfiConnectEvent) {
        when (event) {
            is FfiConnectEvent.TransferReceived -> handleIncomingTransfer(event)
            is FfiConnectEvent.RemoteStateUpdated -> {
                val state = event.state
                if (state.activeDeviceId != connectBridge.deviceId) {
                    saveVersion++
                    controller?.pause()
                    if (incoming?.let { state.revision > it.revision } == true) {
                        incoming = null
                        pendingAutoplay = false
                        playbackVersion++
                    }
                } else if (incoming?.let { it.ready && state.revision > it.revision } == true) {
                    incoming = null
                    pendingAutoplay = false
                    controller?.playWhenReady = state.playing
                    toast("Playback handed off to this device", false)
                }
            }
            is FfiConnectEvent.LocalPlaybackGranted -> {
                if (pendingClaim) {
                    pendingClaim = false
                    controller?.playWhenReady = pendingAutoplay
                    pendingAutoplay = false
                }
            }
            is FfiConnectEvent.TransferAcknowledged -> {
                outgoing = false
                toast("Playback moved to ${event.deviceId}", false)
            }
            is FfiConnectEvent.TransferFailed -> {
                outgoing = false
                incoming = null
                pendingAutoplay = false
                controller?.pause()
                toast("Handoff failed: ${event.reason}. Press Play to resume here.", true)
            }
            is FfiConnectEvent.TransferRejected ->
                connectBridge.sendTransferFailed(event.transferId, event.reason)
            is FfiConnectEvent.ControlReceived ->
                if (connectBridge.isLocalActive() && incoming == null)
                    handleIncomingControl(event.action)
            is FfiConnectEvent.Error -> {
                if (!connectBridge.state.value.connected) {
                    if (incoming != null) controller?.pause()
                    incoming = null
                    pendingClaim = false
                    pendingAutoplay = false
                    outgoing = false
                }
                toast(event.message, true)
            }
            else -> {}
        }
    }

    private fun handleIncomingTransfer(transfer: FfiConnectEvent.TransferReceived) {
        if (transfer.autoplay && !visible) {
            connectBridge.sendTransferFailed(
                transfer.transferId,
                "Open muscx on this device to accept playback",
            )
            return
        }
        val c =
            client
                ?: run {
                    connectBridge.sendTransferFailed(
                        transfer.transferId,
                        "Connect to your music server first",
                    )
                    return
                }
        playbackVersion++
        val version = playbackVersion
        pendingClaim = false
        pendingAutoplay = false
        controller?.pause()
        saveVersion++
        incoming =
            PendingIncoming(
                transfer.transferId,
                transfer.state.revision,
                version,
                transfer.state.currentIndex?.toInt() ?: 0,
                transfer.estimatedPositionMs.toLong(),
            )
        requests.scope.launch {
            val resolved = requests.io {
                runCatching { transfer.state.trackIds.map { id -> trackCache[id] ?: c.song(id) } }
            }
            if (version != playbackVersion || !connectBridge.incomingIsCurrent(transfer.transferId))
                return@launch
            resolved
                .onSuccess { tracks ->
                    if (tracks.isEmpty()) {
                        incoming = null
                        connectBridge.sendTransferFailed(transfer.transferId, "Empty queue")
                        return@onSuccess
                    }
                    _ui.value =
                        _ui.value.copy(
                            shuffle = transfer.state.shuffle,
                            repeat = transfer.state.repeat,
                            volume = transfer.state.volume.toInt().coerceIn(0, 100),
                        )
                    if (
                        !loadPlayback(
                            tracks,
                            transfer.state.currentIndex?.toInt() ?: 0,
                            transfer.estimatedPositionMs.toLong(),
                            autoplay = false,
                            claim = false,
                        )
                    ) {
                        incoming = null
                        connectBridge.sendTransferFailed(
                            transfer.transferId,
                            "Target audio service is unavailable",
                        )
                    }
                }
                .onFailure {
                    incoming = null
                    connectBridge.sendTransferFailed(transfer.transferId, "Track lookup failed")
                    toast("Handoff track lookup failed", true)
                }
        }
    }

    private fun handleIncomingControl(action: FfiRemoteAction) {
        when (action) {
            FfiRemoteAction.Play -> if (controller?.playWhenReady != true) togglePlay()
            FfiRemoteAction.Pause -> controller?.pause()
            FfiRemoteAction.Toggle -> togglePlay()
            FfiRemoteAction.Next -> nextTrack()
            FfiRemoteAction.Previous -> previousTrack()
            is FfiRemoteAction.Seek -> seekTo(action.positionMs.toLong())
            is FfiRemoteAction.SetVolume -> {
                val volume = action.volume.toInt().coerceIn(0, 100)
                controller?.volume = volume / 100f
                _ui.value = _ui.value.copy(volume = volume)
            }
            is FfiRemoteAction.SetShuffle -> {
                setShuffle(action.enabled)
            }
            is FfiRemoteAction.SetRepeat -> setRepeat(action.mode)
        }
    }

    private fun toast(message: String, error: Boolean) {
        _ui.value =
            _ui.value.copy(
                status = message,
                error = error,
                statusActionLabel = null,
                statusActionId = null,
            )
    }

    private fun toastWithAction(message: String, actionLabel: String, actionId: String) {
        _ui.value =
            _ui.value.copy(
                status = message,
                error = false,
                statusActionLabel = actionLabel,
                statusActionId = actionId,
            )
    }

    fun dispose() {
        requests.cancel()
        scope.cancel()
        controller?.removeListener(playerListener)
        MediaController.releaseFuture(controllerFuture)
        connectBridge.dispose()
    }

    fun setVisible(value: Boolean) {
        visible = value
        if (!value && incoming != null) {
            val id = incoming!!.id
            incoming = null
            pendingAutoplay = false
            playbackVersion++
            controller?.pause()
            connectBridge.sendTransferFailed(id, "Open muscx on this device to accept playback")
        }
    }

    override fun onCleared() {
        dispose()
        super.onCleared()
    }
}

package com.muscx.player.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.muscx.player.*
import com.muscx.player.R
import uniffi.muscx_ffi.FfiTrack

@Composable
private fun PageHeading(
    title: String,
    onBack: (() -> Unit)? = null,
    trailing: @Composable () -> Unit = {},
) {
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (onBack != null) CircleIconButton(R.drawable.ic_arrow_back, "Back", onBack)
        Text(title, style = MaterialTheme.typography.headlineMedium, modifier = Modifier.weight(1f))
        trailing()
    }
}

@Composable
fun LibraryLink(
    title: String,
    detail: String? = null,
    @DrawableRes icon: Int? = null,
    onClick: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = 54.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (icon != null)
            Icon(
                painterResource(icon),
                null,
                tint = MuscxColors.OnSurface,
                modifier = Modifier.size(26.dp),
            )
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge.copy(fontSize = 17.sp))
            if (detail != null)
                Text(
                    detail,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
        }
        Icon(
            painterResource(R.drawable.ic_chevron_right),
            null,
            tint = MuscxColors.OnSurfaceVariant,
            modifier = Modifier.size(22.dp),
        )
    }
    HorizontalDivider(thickness = 0.5.dp, color = MuscxColors.OutlineVariant.copy(alpha = 0.4f))
}

@Composable
private fun EmptyCollection(
    title: String,
    detail: String,
    vm: MuscxViewModel,
    connect: Boolean = false,
) {
    Column(
        Modifier.fillMaxWidth().padding(vertical = 32.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(title, style = MaterialTheme.typography.headlineSmall)
        Text(
            detail,
            style = MaterialTheme.typography.bodyMedium,
            color = MuscxColors.OnSurfaceVariant,
        )
        if (connect)
            PillButton(
                "Connect a server",
                primary = true,
                onClick = { vm.openOverlay(AppTab.Connect) },
            )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LibraryHubScreen(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    gridState: LazyGridState = rememberLazyGridState(),
) {
    val columns = (LocalConfiguration.current.screenWidthDp / 200).coerceAtLeast(2)
    val width =
        ((LocalConfiguration.current.screenWidthDp - 40 - (columns - 1) * 16).toFloat() / columns)
            .dp
    var options by remember { mutableStateOf(false) }
    var showCreatePlaylist by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }
    var showSortSheet by remember { mutableStateOf(false) }
    var menuTrack by remember { mutableStateOf<FfiTrack?>(null) }

    val activeView = ui.libraryView
    LaunchedEffect(activeView) {
        if (activeView == LibraryKind.Songs && ui.collectionResults == null && ui.serverName != null) {
            vm.loadLibrarySongs()
        }
    }

    val sortedAlbums =
        remember(ui.albums, ui.librarySort, ui.libraryFilterFavorites, ui.favoriteOverrides) {
            val base =
                if (ui.libraryFilterFavorites) {
                    ui.albums.filter { ui.favoriteOverrides[it.id] ?: it.starred.isNotBlank() }
                } else {
                    ui.albums
                }
            when (ui.librarySort) {
                LibrarySort.RECENT -> base
                LibrarySort.NAME_ASC -> base.sortedBy { it.name.lowercase() }
                LibrarySort.NAME_DESC -> base.sortedByDescending { it.name.lowercase() }
                LibrarySort.YEAR_DESC -> base.sortedByDescending { it.year }
                LibrarySort.ARTIST -> base.sortedBy { it.artist.lowercase() }
            }
        }
    val sortedArtists =
        remember(ui.artists, ui.librarySort, ui.libraryFilterFavorites, ui.artistFavoriteOverrides) {
            val base =
                if (ui.libraryFilterFavorites) {
                    ui.artists.filter {
                        ui.artistFavoriteOverrides[it.id] ?: it.starred.isNotBlank()
                    }
                } else {
                    ui.artists
                }
            when (ui.librarySort) {
                LibrarySort.NAME_DESC -> base.sortedByDescending { it.name.lowercase() }
                else -> base.sortedBy { it.name.lowercase() }
            }
        }
    val sortedPlaylists =
        remember(ui.playlists, ui.librarySort) {
            when (ui.librarySort) {
                LibrarySort.NAME_ASC -> ui.playlists.sortedBy { it.name.lowercase() }
                LibrarySort.NAME_DESC -> ui.playlists.sortedByDescending { it.name.lowercase() }
                else -> ui.playlists
            }
        }
    val sortedSongs =
        remember(
            ui.collectionResults,
            ui.downloadedTracks,
            ui.librarySort,
            ui.libraryFilterFavorites,
            ui.libraryFilterDownloaded,
            ui.trackFavoriteOverrides,
        ) {
            val source =
                if (ui.libraryFilterDownloaded) ui.downloadedTracks
                else ui.collectionResults?.tracks.orEmpty()
            val filtered =
                if (ui.libraryFilterFavorites) {
                    source.filter { ui.trackFavoriteOverrides[it.id] ?: it.starred.isNotBlank() }
                } else {
                    source
                }
            when (ui.librarySort) {
                LibrarySort.NAME_ASC -> filtered.sortedBy { it.title.lowercase() }
                LibrarySort.NAME_DESC -> filtered.sortedByDescending { it.title.lowercase() }
                LibrarySort.ARTIST -> filtered.sortedBy { it.artist.lowercase() }
                else -> filtered
            }
        }

    val itemCountLabel =
        when (activeView) {
            LibraryKind.Albums ->
                "${sortedAlbums.size} ${if (sortedAlbums.size == 1) "album" else "albums"}"
            LibraryKind.Artists ->
                "${sortedArtists.size} ${if (sortedArtists.size == 1) "artist" else "artists"}"
            LibraryKind.Playlists ->
                "${sortedPlaylists.size} ${if (sortedPlaylists.size == 1) "playlist" else "playlists"}"
            LibraryKind.Songs ->
                "${sortedSongs.size} ${if (sortedSongs.size == 1) "song" else "songs"}"
            else -> ""
        }

    PullToRefreshBox(
        isRefreshing = ui.refreshing,
        onRefresh = { vm.refreshLibrary() },
        modifier = Modifier.fillMaxSize(),
    ) {
        LazyVerticalGrid(
            GridCells.Fixed(columns),
            state = gridState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 20.dp, bottom = bottomChromePadding()),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    PageHeading(
                        "Library",
                        trailing = {
                            CircleIconButton(
                                R.drawable.ic_add,
                                "New playlist",
                                {
                                    newPlaylistName = ""
                                    showCreatePlaylist = true
                                },
                            )
                            Box {
                                CircleIconButton(
                                    R.drawable.ic_more_vert,
                                    "Library options",
                                    { options = true },
                                )
                                DropdownMenu(
                                    expanded = options,
                                    onDismissRequest = { options = false },
                                    modifier = Modifier.background(MuscxColors.SurfaceContainerHigh),
                                ) {
                                    DropdownMenuItem(
                                        text = { Text("Favorites") },
                                        onClick = {
                                            options = false
                                            vm.openCollection(LibraryKind.Favorites)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Downloads") },
                                        onClick = {
                                            options = false
                                            vm.openCollection(LibraryKind.Downloads)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Playback queue") },
                                        onClick = {
                                            options = false
                                            vm.openOverlay(AppTab.Queue)
                                        },
                                    )
                                }
                            }
                            CircleIconButton(
                                R.drawable.ic_settings,
                                "Account and settings",
                                { vm.openOverlay(AppTab.Settings) },
                            )
                        },
                    )

                    if (ui.serverName == null) {
                        EmptyCollection(
                            "Your music lives here",
                            "Connect your server to browse albums, artists, songs, and playlists.",
                            vm,
                            connect = true,
                        )
                    } else {
                        // Direct collection switcher pills
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(
                                listOf(
                                    LibraryKind.Albums,
                                    LibraryKind.Artists,
                                    LibraryKind.Playlists,
                                    LibraryKind.Songs,
                                )
                            ) { kind ->
                                val isSelected = activeView == kind
                                Box(
                                    modifier =
                                        Modifier.minimumInteractiveComponentSize()
                                            .height(38.dp)
                                            .clip(RoundedCornerShape(MuscxRadius.Pill))
                                            .background(
                                                if (isSelected) MuscxColors.PrimaryContainer
                                                else MuscxColors.SurfaceContainer
                                            )
                                            .semantics {
                                                selected = isSelected
                                                role = Role.Tab
                                            }
                                            .clickable { vm.setLibraryView(kind) }
                                            .padding(horizontal = 16.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        kind.label,
                                        style = MaterialTheme.typography.labelLarge,
                                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                                        color =
                                            if (isSelected) MuscxColors.OnPrimaryContainer
                                            else MuscxColors.OnSurface,
                                    )
                                }
                            }
                            item {
                                val favActive = ui.libraryFilterFavorites
                                Box(
                                    modifier =
                                        Modifier.minimumInteractiveComponentSize()
                                            .height(38.dp)
                                            .clip(RoundedCornerShape(MuscxRadius.Pill))
                                            .background(
                                                if (favActive) MuscxColors.Tertiary.copy(alpha = 0.2f)
                                                else MuscxColors.SurfaceContainer
                                            )
                                            .clickable { vm.toggleLibraryFilterFavorites() }
                                            .padding(horizontal = 14.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        "Favorites",
                                        style = MaterialTheme.typography.labelMedium,
                                        color =
                                            if (favActive) MuscxColors.Tertiary
                                            else MuscxColors.OnSurfaceVariant,
                                    )
                                }
                            }
                            item {
                                val dlCount = ui.downloadedTracks.size
                                Box(
                                    modifier =
                                        Modifier.minimumInteractiveComponentSize()
                                            .height(38.dp)
                                            .clip(RoundedCornerShape(MuscxRadius.Pill))
                                            .background(MuscxColors.SurfaceContainer)
                                            .clickable { vm.openCollection(LibraryKind.Downloads) }
                                            .padding(horizontal = 14.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        if (dlCount > 0) "Downloads ($dlCount)" else "Downloads",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = MuscxColors.OnSurfaceVariant,
                                    )
                                }
                            }
                        }

                        // Count + Sort + View mode bar
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                itemCountLabel,
                                style = MaterialTheme.typography.labelMedium,
                                color = MuscxColors.OnSurfaceVariant,
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Row(
                                    modifier =
                                        Modifier.clip(RoundedCornerShape(MuscxRadius.Pill))
                                            .clickable { showSortSheet = true }
                                            .padding(horizontal = 10.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_sort),
                                        contentDescription = "Sort library",
                                        tint = MuscxColors.OnSurfaceVariant,
                                        modifier = Modifier.size(16.dp),
                                    )
                                    Text(
                                        ui.librarySort.label,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MuscxColors.OnSurface,
                                    )
                                }
                                if (activeView == LibraryKind.Albums) {
                                    IconButton(onClick = { vm.toggleLibraryGrid() }) {
                                        Icon(
                                            painter =
                                                painterResource(
                                                    if (ui.libraryGrid) R.drawable.ic_list_view
                                                    else R.drawable.ic_grid_view
                                                ),
                                            contentDescription =
                                                if (ui.libraryGrid) "Switch to list view"
                                                else "Switch to grid view",
                                            tint = MuscxColors.OnSurfaceVariant,
                                            modifier = Modifier.size(20.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if (ui.serverName != null) {
                when (activeView) {
                    LibraryKind.Albums -> {
                        if (ui.libraryGrid) {
                            items(sortedAlbums, key = { "album-${it.id}" }) { album ->
                                AlbumRailCard(vm, album, { vm.openAlbum(album) }, width)
                            }
                        } else {
                            items(
                                sortedAlbums,
                                key = { "album-row-${it.id}" },
                                span = { GridItemSpan(maxLineSpan) },
                            ) { album ->
                                CatalogRow(vm, album.name, album.artist, album.coverArt) {
                                    vm.openAlbum(album)
                                }
                            }
                        }
                    }
                    LibraryKind.Artists -> {
                        items(
                            sortedArtists,
                            key = { "artist-${it.id}" },
                            span = { GridItemSpan(maxLineSpan) },
                        ) { artist ->
                            CatalogRow(
                                vm,
                                artist.name,
                                "${artist.albumCount} ${if (artist.albumCount == 1u) "album" else "albums"}",
                                artist.coverArt,
                                true,
                            ) {
                                vm.openArtist(artist.id, artist.name, artist.coverArt)
                            }
                        }
                    }
                    LibraryKind.Playlists -> {
                        items(
                            sortedPlaylists,
                            key = { "playlist-${it.id}" },
                            span = { GridItemSpan(maxLineSpan) },
                        ) { playlist ->
                            CatalogRow(
                                vm,
                                playlist.name,
                                "${playlist.songCount} ${if (playlist.songCount == 1u) "song" else "songs"}",
                                playlist.coverArt,
                            ) {
                                vm.openPlaylist(playlist)
                            }
                        }
                    }
                    LibraryKind.Songs -> {
                        if (ui.collectionBusy && sortedSongs.isEmpty()) {
                            item(span = { GridItemSpan(maxLineSpan) }) {
                                LinearProgressIndicator(
                                    Modifier.fillMaxWidth(),
                                    color = MuscxColors.Primary,
                                )
                            }
                        }
                        items(
                            sortedSongs,
                            key = { "song-${it.id}" },
                            span = { GridItemSpan(maxLineSpan) },
                        ) { track ->
                            TrackRow(
                                vm = vm,
                                track = track,
                                index = null,
                                active = ui.currentTrack?.id == track.id,
                                showCover = true,
                                onClick = { vm.playTracks(sortedSongs, sortedSongs.indexOf(track)) },
                                onMore = { menuTrack = track },
                            )
                        }
                    }
                    else -> {}
                }
            }
        }
    }

    menuTrack?.let { tr ->
        TrackOptionsSheet(vm = vm, ui = ui, track = tr, onDismiss = { menuTrack = null })
    }

    if (showSortSheet) {
        SingleChoiceSheet(
            title = "Sort by",
            options =
                LibrarySort.entries.map { sort ->
                    Triple(
                        sort.name,
                        sort.label,
                        when (sort) {
                            LibrarySort.RECENT -> "Keep your server's recent order."
                            LibrarySort.NAME_ASC -> "Sort alphabetically from A to Z."
                            LibrarySort.NAME_DESC -> "Sort reverse alphabetically from Z to A."
                            LibrarySort.YEAR_DESC -> "Show newer releases first."
                            LibrarySort.ARTIST -> "Group items by artist name."
                        },
                    )
                },
            selectedKey = ui.librarySort.name,
            onSelect = {
                vm.setLibrarySort(LibrarySort.valueOf(it))
                showSortSheet = false
            },
            onDismiss = { showSortSheet = false },
        )
    }

    if (showCreatePlaylist) {
        AlertDialog(
            onDismissRequest = { showCreatePlaylist = false },
            containerColor = MuscxColors.SurfaceContainerHigh,
            title = { Text("New playlist") },
            text = {
                OutlinedTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    label = { Text("Playlist name") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        vm.createPlaylist(newPlaylistName)
                        showCreatePlaylist = false
                    }
                ) {
                    Text("Create", color = MuscxColors.Tertiary)
                }
            },
            dismissButton = {
                TextButton(onClick = { showCreatePlaylist = false }) {
                    Text("Cancel")
                }
            },
        )
    }
}

private fun formatBytes(bytes: Long): String {
    val mb = bytes / (1024.0 * 1024.0)
    return if (mb >= 1024.0) "%.1f GB".format(mb / 1024.0)
    else if (mb >= 1.0) "%.1f MB".format(mb)
    else "${bytes / 1024L} KB"
}

@Composable
fun LibraryCollectionScreen(vm: MuscxViewModel, ui: PlayerUiState) {
    val query = ui.collectionQuery.trim()
    val matches: (String) -> Boolean = { it.contains(query, ignoreCase = true) }
    val albums =
        if (ui.collectionKind == LibraryKind.Favorites) ui.collectionResults?.albums.orEmpty()
        else ui.albums
    val artists =
        if (ui.collectionKind == LibraryKind.Favorites) ui.collectionResults?.artists.orEmpty()
        else ui.artists
    val tracks = ui.collectionResults?.tracks.orEmpty()
    val columns = (LocalConfiguration.current.screenWidthDp / 200).coerceAtLeast(2)
    val width =
        ((LocalConfiguration.current.screenWidthDp - 40 - (columns - 1) * 16).toFloat() / columns)
            .dp
    var showCreatePlaylist by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }
    var showClearDownloadsConfirm by remember { mutableStateOf(false) }
    var menuTrack by remember { mutableStateOf<FfiTrack?>(null) }
    val showSearchField =
        ui.collectionKind != LibraryKind.Downloads ||
            ui.downloadedTracks.isNotEmpty() ||
            ui.downloadTasks.isNotEmpty()
    Column(
        Modifier.fillMaxSize().padding(horizontal = 20.dp).padding(top = 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        PageHeading(
            ui.collectionKind.label,
            { vm.navigateBack() },
            trailing = {
                when (ui.collectionKind) {
                    LibraryKind.Playlists -> {
                        CircleIconButton(R.drawable.ic_add, "New playlist", {
                            newPlaylistName = ""
                            showCreatePlaylist = true
                        })
                    }
                    LibraryKind.Downloads -> {
                        if (ui.downloadedTracks.isNotEmpty() || ui.downloadTasks.isNotEmpty()) {
                            TextButton(onClick = { showClearDownloadsConfirm = true }) {
                                Text("Clear all", color = MuscxColors.Error)
                            }
                        }
                    }
                    else -> {}
                }
            },
        )
        if (showSearchField) {
            TextField(
                value = ui.collectionQuery,
                onValueChange = { vm.updateCollectionQuery(it) },
                placeholder = { Text("Search ${ui.collectionKind.label.lowercase()}") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(12.dp),
                colors =
                    TextFieldDefaults.colors(
                        focusedContainerColor = MuscxColors.SurfaceContainer,
                        unfocusedContainerColor = MuscxColors.SurfaceContainer,
                        focusedIndicatorColor = Color.Transparent,
                        unfocusedIndicatorColor = Color.Transparent,
                    ),
            )
        }
        if (ui.serverName == null && ui.collectionKind != LibraryKind.Downloads) {
            EmptyCollection(
                "Your collection starts here",
                "Connect your music server to explore this collection.",
                vm,
                true,
            )
            return@Column
        }
        if (ui.collectionBusy)
            LinearProgressIndicator(Modifier.fillMaxWidth(), color = MuscxColors.Primary)
        when (ui.collectionKind) {
            LibraryKind.Albums ->
                LazyVerticalGrid(
                    GridCells.Fixed(columns),
                    horizontalArrangement = Arrangement.spacedBy(16.dp),
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                    contentPadding = PaddingValues(bottom = bottomChromePadding()),
                ) {
                    items(
                        albums.filter { matches(it.name) || matches(it.artist) },
                        key = { it.id },
                    ) {
                        AlbumRailCard(vm, it, { vm.openAlbum(it) }, width)
                    }
                }
            LibraryKind.Artists ->
                LazyColumn(contentPadding = PaddingValues(bottom = bottomChromePadding())) {
                    items(artists.filter { matches(it.name) }, key = { it.id }) { artist ->
                        CatalogRow(
                            vm,
                            artist.name,
                            "${artist.albumCount} albums",
                            artist.coverArt,
                            true,
                        ) {
                            vm.openArtist(artist.id, artist.name, artist.coverArt)
                        }
                    }
                }
            LibraryKind.Playlists ->
                LazyColumn(contentPadding = PaddingValues(bottom = bottomChromePadding())) {
                    items(ui.playlists.filter { matches(it.name) }, key = { it.id }) { playlist ->
                        CatalogRow(
                            vm,
                            playlist.name,
                            "${playlist.songCount} songs",
                            playlist.coverArt,
                        ) {
                            vm.openPlaylist(playlist)
                        }
                    }
                }
            LibraryKind.Downloads -> {
                val activeTasks =
                    ui.downloadTasks.values.filter {
                        it.status in listOf(DownloadStatus.Queued, DownloadStatus.Downloading)
                    }
                val failedTasks =
                    ui.downloadTasks.values.filter { it.status == DownloadStatus.Failed }
                val downloaded =
                    ui.downloadedTracks.filter { matches(it.title) || matches(it.artist) }
                LazyColumn(
                    contentPadding = PaddingValues(bottom = bottomChromePadding()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (activeTasks.isNotEmpty()) {
                        item { SectionHeader("Downloading (${activeTasks.size})") }
                        items(activeTasks, key = { "act-${it.track.id}" }) { task ->
                            Column(
                                modifier =
                                    Modifier.fillMaxWidth()
                                        .clip(RoundedCornerShape(MuscxRadius.Md))
                                        .background(MuscxColors.SurfaceContainer)
                                        .padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    CoverArt(vm, task.track.coverArt, task.track.album, 40.dp, 6.dp)
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            task.track.title,
                                            style = MaterialTheme.typography.labelLarge,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        val progressText =
                                            when {
                                                task.status == DownloadStatus.Queued -> "Queued"
                                                task.totalBytes > 0L ->
                                                    "${formatBytes(task.bytesRead)} / ${formatBytes(task.totalBytes)}"
                                                task.bytesRead > 0L -> formatBytes(task.bytesRead)
                                                else -> "Starting…"
                                            }
                                        Text(progressText, style = MaterialTheme.typography.labelSmall)
                                    }
                                    TextButton(onClick = { vm.cancelDownload(task.track.id) }) {
                                        Text("Cancel", color = MuscxColors.OnSurfaceVariant)
                                    }
                                }
                                if (task.status == DownloadStatus.Downloading && task.totalBytes > 0L) {
                                    val frac =
                                        (task.bytesRead.toFloat() / task.totalBytes.toFloat())
                                            .coerceIn(0f, 1f)
                                    LinearProgressIndicator(
                                        progress = { frac },
                                        modifier = Modifier.fillMaxWidth(),
                                        color = MuscxColors.Tertiary,
                                    )
                                } else {
                                    LinearProgressIndicator(
                                        modifier = Modifier.fillMaxWidth(),
                                        color = MuscxColors.Tertiary,
                                    )
                                }
                            }
                        }
                    }
                    if (failedTasks.isNotEmpty()) {
                        item {
                            SpacerH(4.dp)
                            SectionHeader(
                                "Failed (${failedTasks.size})",
                                actionLabel = "Retry all",
                                onAction = { vm.retryAllFailedDownloads() },
                            )
                        }
                        items(failedTasks, key = { "fail-${it.track.id}" }) { task ->
                            Row(
                                modifier =
                                    Modifier.fillMaxWidth()
                                        .clip(RoundedCornerShape(MuscxRadius.Md))
                                        .background(Color(0xFF331815))
                                        .padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        task.track.title,
                                        style = MaterialTheme.typography.labelLarge,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        task.errorMessage ?: "Download failed",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MuscxColors.Error,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                TextButton(onClick = { vm.retryDownload(task.track.id) }) {
                                    Text("Retry", color = MuscxColors.Tertiary)
                                }
                                IconButton(onClick = { vm.dismissFailedDownload(task.track.id) }) {
                                    Icon(
                                        painterResource(R.drawable.ic_close),
                                        contentDescription = "Dismiss ${task.track.title}",
                                        tint = MuscxColors.OnSurfaceVariant,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                        }
                    }
                    if (downloaded.isNotEmpty()) {
                        item {
                            SpacerH(4.dp)
                            SectionHeader(
                                "Downloaded (${downloaded.size} · ${formatBytes(ui.downloadsTotalBytes)})"
                            )
                        }
                    }
                    items(downloaded, key = { "dl-${it.id}" }) { track ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(Modifier.weight(1f)) {
                                TrackRow(
                                    vm,
                                    track,
                                    null,
                                    ui.currentTrack?.id == track.id,
                                    true,
                                    onClick = {
                                        vm.playTracks(downloaded, downloaded.indexOf(track))
                                    },
                                )
                            }
                            IconButton(onClick = { vm.removeDownload(track.id) }) {
                                Icon(
                                    painterResource(R.drawable.ic_delete),
                                    contentDescription = "Remove download for ${track.title}",
                                    tint = MuscxColors.OnSurfaceVariant,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                    if (downloaded.isEmpty() && activeTasks.isEmpty() && failedTasks.isEmpty()) {
                        item {
                            Column(
                                modifier =
                                    Modifier.fillMaxWidth()
                                        .clip(RoundedCornerShape(16.dp))
                                        .background(MuscxColors.SurfaceContainer)
                                        .padding(24.dp),
                                verticalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Text(
                                    "Offline listening",
                                    style = MaterialTheme.typography.titleSmall,
                                )
                                Text(
                                    "Download songs, albums, or playlists from their menu to listen without an internet connection.",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MuscxColors.OnSurfaceVariant,
                                )
                                PillButton(
                                    "Browse music",
                                    primary = true,
                                    onClick = { vm.setTab(AppTab.Library) },
                                )
                            }
                        }
                    }
                }
                if (showClearDownloadsConfirm) {
                    AlertDialog(
                        onDismissRequest = { showClearDownloadsConfirm = false },
                        containerColor = MuscxColors.SurfaceContainerHigh,
                        title = { Text("Clear all downloads?") },
                        text = {
                            Text(
                                "This cancels active downloads and removes ${ui.downloadedTracks.size} offline track(s) (${formatBytes(ui.downloadsTotalBytes)})."
                            )
                        },
                        confirmButton = {
                            TextButton(
                                onClick = {
                                    showClearDownloadsConfirm = false
                                    vm.clearAllDownloads()
                                }
                            ) {
                                Text("Clear all", color = MuscxColors.Error)
                            }
                        },
                        dismissButton = {
                            TextButton(onClick = { showClearDownloadsConfirm = false }) {
                                Text("Cancel")
                            }
                        },
                    )
                }
            }
            LibraryKind.Songs,
            LibraryKind.Favorites ->
                LazyColumn(
                    contentPadding = PaddingValues(bottom = bottomChromePadding()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (ui.collectionKind == LibraryKind.Favorites) {
                        items(albums.filter { matches(it.name) }, key = { "a-${it.id}" }) { album ->
                            CatalogRow(vm, album.name, album.artist, album.coverArt) {
                                vm.openAlbum(album)
                            }
                        }
                        items(artists.filter { matches(it.name) }, key = { "r-${it.id}" }) { artist
                            ->
                            CatalogRow(vm, artist.name, "Artist", artist.coverArt, true) {
                                vm.openArtist(artist.id, artist.name, artist.coverArt)
                            }
                        }
                    }
                    items(
                        tracks.filter { matches(it.title) || matches(it.artist) },
                        key = { "t-${it.id}" },
                    ) { track ->
                        TrackRow(
                            vm,
                            track,
                            null,
                            ui.currentTrack?.id == track.id,
                            true,
                            onClick = { vm.playTracks(tracks, tracks.indexOf(track)) },
                            onMore = { menuTrack = track },
                        )
                    }
                    if (
                        !ui.collectionBusy &&
                            tracks.isEmpty() &&
                            albums.isEmpty() &&
                            artists.isEmpty()
                    )
                        item {
                            EmptyCollection(
                                "Nothing here yet",
                                "Music in this collection will appear here.",
                                vm,
                            )
                        }
                }
        }
    }
    menuTrack?.let { tr ->
        TrackOptionsSheet(vm = vm, ui = ui, track = tr, onDismiss = { menuTrack = null })
    }
    if (showCreatePlaylist) {
        AlertDialog(
            onDismissRequest = { showCreatePlaylist = false },
            containerColor = MuscxColors.SurfaceContainerHigh,
            title = { Text("New playlist") },
            text = {
                OutlinedTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    label = { Text("Playlist name") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        vm.createPlaylist(newPlaylistName)
                        showCreatePlaylist = false
                    }
                ) {
                    Text("Create", color = MuscxColors.Tertiary)
                }
            },
            dismissButton = {
                TextButton(onClick = { showCreatePlaylist = false }) {
                    Text("Cancel")
                }
            },
        )
    }
}

@Composable
private fun CatalogRow(
    vm: MuscxViewModel,
    title: String,
    detail: String,
    cover: String,
    circle: Boolean = false,
    onClick: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        CoverArt(vm, cover, title, 48.dp, if (circle) 24.dp else 4.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(
                title,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                detail,
                style = MaterialTheme.typography.bodyMedium,
                color = MuscxColors.OnSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Icon(
            painterResource(R.drawable.ic_chevron_right),
            null,
            tint = MuscxColors.OnSurfaceVariant,
            modifier = Modifier.size(22.dp),
        )
    }
    HorizontalDivider(thickness = 0.5.dp, color = MuscxColors.OutlineVariant.copy(alpha = 0.33f))
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(vm: MuscxViewModel, ui: PlayerUiState, connect: ConnectUiState) {
    var activePicker by remember { mutableStateOf<String?>(null) }
    var showHandoffDialog by remember { mutableStateOf(false) }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        PageHeading("Settings", { vm.navigateBack() })
        SettingsSection("Server") {
            Text(ui.serverName ?: "Your music server", style = MaterialTheme.typography.titleSmall)
            Text(
                if (ui.serverName != null) "Connected · OpenSubsonic"
                else "Connect your personal music collection",
                style = MaterialTheme.typography.bodyMedium,
                color =
                    if (ui.serverName != null) MuscxColors.Tertiary
                    else MuscxColors.OnSurfaceVariant,
            )
            if (ui.serverAddress != null)
                Text(
                    ui.serverAddress,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
            PillButton(
                if (ui.serverName == null) "Connect a server" else "Manage connection",
                onClick = { vm.openOverlay(AppTab.Connect) },
                modifier = Modifier.fillMaxWidth(),
            )
        }
        SettingsSection("Playback") {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("Volume", style = MaterialTheme.typography.titleSmall)
                Text("${ui.volume}%", style = MaterialTheme.typography.bodyMedium)
            }
            Slider(
                value = ui.volume.toFloat(),
                onValueChange = { vm.setVolume(it.toInt()) },
                valueRange = 0f..100f,
            )
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Shuffle",
                    style = MaterialTheme.typography.titleSmall,
                    modifier = Modifier.weight(1f),
                )
                Switch(checked = ui.shuffle, onCheckedChange = { vm.toggleShuffle() })
            }
            LibraryLink("Repeat", ui.repeat.replaceFirstChar { it.uppercase() }) {
                activePicker = "repeat"
            }
            LibraryLink(
                "ReplayGain",
                when (ui.replayGainMode) {
                    "album" -> "Album"
                    "track" -> "Track"
                    else -> "Off"
                },
            ) {
                activePicker = "replaygain"
            }
            LibraryLink("Wi-Fi streaming", ui.wifiQuality.label) {
                activePicker = "wifi"
            }
            LibraryLink("Mobile data streaming", ui.cellularQuality.label) {
                activePicker = "cellular"
            }
            LibraryLink(
                "Downloads",
                if (ui.downloadedTracks.isEmpty() && ui.downloadTasks.isEmpty()) "No offline tracks"
                else "${ui.downloadedTracks.size} tracks · ${formatBytes(ui.downloadsTotalBytes)}",
            ) {
                vm.openCollection(LibraryKind.Downloads)
            }
            LibraryLink(
                "Playback devices",
                if (connect.connected) "${connect.devices.size} other devices available"
                else "Switch playback to another device",
            ) {
                vm.openDevicesSheet()
            }
            LibraryLink("Playback queue", "Save or restore your queue") {
                vm.openOverlay(AppTab.Queue)
            }
        }
        SettingsSection("Advanced") {
            LibraryLink(
                "Cross-device handoff",
                if (connect.connected) "Connected · ${connect.devices.size} other devices"
                else "Not connected",
            ) {
                showHandoffDialog = true
            }
            Text(
                "Move active playback between your phone and desktop app over a handoff relay.",
                style = MaterialTheme.typography.labelSmall,
                color = MuscxColors.OnSurfaceVariant,
            )
        }
        if (ui.serverName != null)
            SettingsSection("Account") {
                Text(
                    ui.serverUsername ?: "API key session",
                    style = MaterialTheme.typography.titleSmall,
                )
                PillButton(
                    "Sign out",
                    onClick = { vm.signOut() },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        SettingsSection("About") {
            Text("muscx", style = MaterialTheme.typography.headlineSmall)
            Text(
                "Your music, in its original form.",
                style = MaterialTheme.typography.bodyMedium,
                color = MuscxColors.OnSurfaceVariant,
            )
        }
        Spacer(Modifier.height(24.dp))
    }

    if (showHandoffDialog) {
        AlertDialog(
            onDismissRequest = { showHandoffDialog = false },
            containerColor = MuscxColors.SurfaceContainerHigh,
            title = { Text("Cross-device handoff") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        "Connect to a muscx-relay server to transfer your queue and playback between devices. This URL is stored securely in Android Keystore.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MuscxColors.OnSurfaceVariant,
                    )
                    Text(
                        connect.status,
                        style = MaterialTheme.typography.labelMedium,
                        color =
                            if (connect.connected) MuscxColors.Tertiary
                            else MuscxColors.OnSurfaceVariant,
                    )
                    OutlinedTextField(
                        value = ui.relayUrl,
                        onValueChange = { vm.setRelayUrl(it) },
                        label = { Text("Relay WebSocket URL") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        PillButton(
                            text = if (connect.connected) "Reconnect" else "Connect",
                            primary = true,
                            onClick = { vm.connectBridge.connect(ui.relayUrl) },
                        )
                        if (connect.connected) {
                            PillButton(
                                text = "Disconnect",
                                onClick = { vm.connectBridge.disconnect() },
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showHandoffDialog = false }) {
                    Text("Done", color = MuscxColors.Tertiary)
                }
            },
        )
    }

    when (activePicker) {
        "repeat" ->
            SingleChoiceSheet(
                title = "Repeat mode",
                options =
                    listOf(
                        Triple("off", "Off", "Stop after the last track in the queue."),
                        Triple("all", "All", "Loop back to the beginning when the queue finishes."),
                        Triple("one", "One", "Repeat the current track indefinitely."),
                    ),
                selectedKey = ui.repeat,
                onSelect = {
                    vm.setRepeat(it)
                    activePicker = null
                },
                onDismiss = { activePicker = null },
            )
        "replaygain" ->
            SingleChoiceSheet(
                title = "ReplayGain",
                options =
                    listOf(
                        Triple("album", "Album", "Matches loudness across albums while keeping dynamics between tracks."),
                        Triple("track", "Track", "Normalizes each track individually for mixed playlists."),
                        Triple("off", "Off", "Play audio at its exact unmodified level."),
                    ),
                selectedKey = ui.replayGainMode,
                onSelect = {
                    vm.setReplayGainMode(it)
                    activePicker = null
                },
                onDismiss = { activePicker = null },
            )
        "wifi" ->
            SingleChoiceSheet(
                title = "Wi-Fi streaming quality",
                options =
                    listOf(
                        Triple(StreamQuality.RAW.key, "Original (Lossless)", "Direct stream with no transcoding."),
                        Triple(StreamQuality.OPUS_192.key, "Opus 192 kbps", "Transparent compression with lower bandwidth."),
                        Triple(StreamQuality.MP3_320.key, "MP3 320 kbps", "High-bitrate universal compatibility."),
                        Triple(StreamQuality.OPUS_128.key, "Opus 128 kbps", "Lightweight streaming for slow connections."),
                    ),
                selectedKey = ui.wifiQuality.key,
                onSelect = {
                    vm.setWifiQuality(StreamQuality.fromKey(it))
                    activePicker = null
                },
                onDismiss = { activePicker = null },
            )
        "cellular" ->
            SingleChoiceSheet(
                title = "Mobile data streaming quality",
                options =
                    listOf(
                        Triple(StreamQuality.OPUS_192.key, "Opus 192 kbps", "Recommended balance of fidelity and data usage."),
                        Triple(StreamQuality.OPUS_128.key, "Opus 128 kbps", "Saves mobile data on metered plans."),
                        Triple(StreamQuality.MP3_320.key, "MP3 320 kbps", "High-bitrate fallback if Opus is unsupported."),
                        Triple(StreamQuality.RAW.key, "Original (Lossless)", "Full source files — uses significant mobile data."),
                    ),
                selectedKey = ui.cellularQuality.key,
                onSelect = {
                    vm.setCellularQuality(StreamQuality.fromKey(it))
                    activePicker = null
                },
                onDismiss = { activePicker = null },
            )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SingleChoiceSheet(
    title: String,
    options: List<Triple<String, String, String>>,
    selectedKey: String,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Color(0xFF141414),
        contentColor = MuscxColors.OnSurface,
        dragHandle = { BottomSheetDefaults.DragHandle(color = Color.White.copy(alpha = 0.28f)) },
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 22.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(title, style = MaterialTheme.typography.headlineSmall)
            SpacerH(4.dp)
            options.forEach { (key, label, detail) ->
                val isSelected = key == selectedKey
                Row(
                    modifier =
                        Modifier.fillMaxWidth()
                            .clip(RoundedCornerShape(MuscxRadius.Md))
                            .background(
                                if (isSelected) MuscxColors.SurfaceContainerHigh
                                else Color.Transparent
                            )
                            .clickable { onSelect(key) }
                            .padding(horizontal = 12.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    RadioButton(
                        selected = isSelected,
                        onClick = { onSelect(key) },
                        colors =
                            RadioButtonDefaults.colors(selectedColor = MuscxColors.Tertiary),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(label, style = MaterialTheme.typography.labelLarge)
                        Text(
                            detail,
                            style = MaterialTheme.typography.labelSmall,
                            color = MuscxColors.OnSurfaceVariant,
                        )
                    }
                }
            }
            SpacerH(4.dp)
        }
    }
}

@Composable
private fun SettingsSection(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            title.uppercase(),
            style = MaterialTheme.typography.labelSmall,
            color = MuscxColors.OnSurfaceVariant,
        )
        Column(
            Modifier.fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(MuscxColors.SurfaceContainer)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            content = content,
        )
    }
}

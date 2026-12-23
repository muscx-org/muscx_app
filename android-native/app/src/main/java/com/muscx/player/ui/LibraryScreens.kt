package com.muscx.player.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.muscx.player.*
import com.muscx.player.R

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
    PullToRefreshBox(
        isRefreshing = ui.refreshing,
        onRefresh = { vm.refreshLibrary() },
        modifier = Modifier.fillMaxSize(),
    ) {
        LazyVerticalGrid(
            GridCells.Fixed(columns),
            state = gridState,
            modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 20.dp, bottom = 200.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            Column(verticalArrangement = Arrangement.spacedBy(24.dp)) {
                PageHeading(
                    "Library",
                    trailing = {
                        Box {
                            CircleIconButton(
                                R.drawable.ic_more_vert,
                                "Library options",
                                { options = true },
                            )
                            DropdownMenu(
                                expanded = options,
                                onDismissRequest = { options = false },
                            ) {
                                DropdownMenuItem(
                                    text = { Text("New playlist") },
                                    onClick = {
                                        options = false
                                        newPlaylistName = ""
                                        showCreatePlaylist = true
                                    },
                                )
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
                Column {
                    listOf(
                            Triple(LibraryKind.Playlists, R.drawable.ic_queue_music, "Playlists"),
                            Triple(LibraryKind.Artists, R.drawable.ic_mic, "Artists"),
                            Triple(LibraryKind.Albums, R.drawable.ic_album, "Albums"),
                            Triple(LibraryKind.Songs, R.drawable.ic_music_note, "Songs"),
                            Triple(LibraryKind.Downloads, R.drawable.ic_download, "Downloads"),
                        )
                        .forEach { (kind, icon, label) ->
                            val detail =
                                if (kind == LibraryKind.Downloads && ui.downloadedTracks.isNotEmpty()) {
                                    "${ui.downloadedTracks.size} tracks · ${formatBytes(ui.downloadsTotalBytes)}"
                                } else {
                                    null
                                }
                            LibraryLink(label, detail = detail, icon = icon) {
                                vm.openCollection(kind)
                            }
                        }
                }
                if (ui.serverName != null) SectionHeader("Recently added")
                else
                    EmptyCollection(
                        "Your music lives here",
                        "Connect your server to browse albums, artists and playlists.",
                        vm,
                        connect = true,
                    )
            }
        }
        items(ui.albums.take(10), key = { "album-${it.id}" }) { album ->
            AlbumRailCard(vm, album, { vm.openAlbum(album) }, width)
        }
        items(ui.playlists.take(6), key = { "playlist-${it.id}" }) { playlist ->
            Column(
                Modifier.width(width).clickable { vm.openPlaylist(playlist) },
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                CoverArt(vm, playlist.coverArt, playlist.name, width, 10.dp)
                Text(
                    playlist.name,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    "${playlist.songCount} songs",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
            }
        }
    }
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
    Column(
        Modifier.fillMaxSize().padding(horizontal = 20.dp).padding(top = 20.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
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
                        if (ui.downloadedTracks.isNotEmpty()) {
                            TextButton(onClick = { vm.clearAllDownloads() }) {
                                Text("Clear all", color = MuscxColors.Error)
                            }
                        }
                    }
                    else -> {}
                }
            },
        )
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
                    contentPadding = PaddingValues(bottom = 200.dp),
                ) {
                    items(
                        albums.filter { matches(it.name) || matches(it.artist) },
                        key = { it.id },
                    ) {
                        AlbumRailCard(vm, it, { vm.openAlbum(it) }, width)
                    }
                }
            LibraryKind.Artists ->
                LazyColumn(contentPadding = PaddingValues(bottom = 200.dp)) {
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
                LazyColumn(contentPadding = PaddingValues(bottom = 200.dp)) {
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
                val downloaded = ui.downloadedTracks.filter { matches(it.title) || matches(it.artist) }
                LazyColumn(
                    contentPadding = PaddingValues(bottom = 200.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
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
                                    contentDescription = "Remove download",
                                    tint = MuscxColors.OnSurfaceVariant,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                    if (downloaded.isEmpty()) {
                        item {
                            EmptyCollection(
                                "No downloads yet",
                                "Download songs, albums, or playlists from their menu for offline playback.",
                                vm,
                            )
                        }
                    }
                }
            }
            LibraryKind.Songs,
            LibraryKind.Favorites ->
                LazyColumn(
                    contentPadding = PaddingValues(bottom = 200.dp),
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

@Composable
fun SettingsScreen(vm: MuscxViewModel, ui: PlayerUiState, connect: ConnectUiState) {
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
                vm.cycleRepeat()
            }
            LibraryLink(
                "ReplayGain",
                when (ui.replayGainMode) {
                    "album" -> "Album"
                    "track" -> "Track"
                    else -> "Off"
                },
            ) {
                val next =
                    when (ui.replayGainMode) {
                        "album" -> "track"
                        "track" -> "off"
                        else -> "album"
                    }
                vm.setReplayGainMode(next)
            }
            LibraryLink("Wi-Fi streaming", ui.wifiQuality.label) {
                val values = StreamQuality.entries
                val next = values[(values.indexOf(ui.wifiQuality) + 1) % values.size]
                vm.setWifiQuality(next)
            }
            LibraryLink("Mobile data streaming", ui.cellularQuality.label) {
                val values = listOf(
                    StreamQuality.OPUS_192,
                    StreamQuality.OPUS_128,
                    StreamQuality.MP3_320,
                    StreamQuality.RAW,
                )
                val next = values[(values.indexOf(ui.cellularQuality) + 1) % values.size]
                vm.setCellularQuality(next)
            }
            LibraryLink(
                "Downloads",
                if (ui.downloadedTracks.isEmpty()) "No offline tracks"
                else "${ui.downloadedTracks.size} tracks · ${formatBytes(ui.downloadsTotalBytes)}",
            ) {
                vm.openCollection(LibraryKind.Downloads)
            }
            LibraryLink(
                "Playback devices",
                if (connect.connected) "${connect.devices.size} other devices available"
                else "Continue listening on another device",
            ) {
                vm.openOverlay(AppTab.Connect)
            }
            LibraryLink("Playback queue", "Save or continue your queue") {
                vm.openOverlay(AppTab.Queue)
            }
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

package com.muscx.player.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.muscx.player.AppTab
import com.muscx.player.ConnectUiState
import com.muscx.player.LibraryKind
import com.muscx.player.MuscxViewModel
import com.muscx.player.PlayerUiState
import com.muscx.player.R
import com.muscx.player.SearchFilter
import com.muscx.player.SearchRanking
import com.muscx.player.SearchTopHit
import uniffi.muscx_ffi.FfiTrack

/** Clamp bright sampled cover colors so white text always maintains strong contrast. */
private fun safeHeroColor(rgb: Long?): Color {
    val raw = Color((0xFF000000L or (rgb ?: 0x222222L)).toInt())
    val lum = 0.2126f * raw.red + 0.7152f * raw.green + 0.0722f * raw.blue
    val scale = if (lum > 0.28f) (0.28f / lum) else 1f
    return Color(
        red = (raw.red * scale).coerceIn(0f, 1f),
        green = (raw.green * scale).coerceIn(0f, 1f),
        blue = (raw.blue * scale).coerceIn(0f, 1f),
        alpha = 1f,
    )
}

private fun songsLabel(count: Int): String = if (count == 1) "1 song" else "$count songs"

private fun qualityBadgeText(track: FfiTrack?): String? {
    val suffix = track?.suffix?.takeIf { it.isNotBlank() }?.uppercase() ?: return null
    val depth = if (track.bitDepth > 0u) " ${track.bitDepth}-bit" else ""
    return "$suffix$depth"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    scrollState: ScrollState = rememberScrollState(),
) {
    PullToRefreshBox(
        isRefreshing = ui.refreshing,
        onRefresh = { vm.refreshLibrary() },
        modifier = Modifier.fillMaxSize(),
    ) {
        Column(
            modifier =
                Modifier.fillMaxSize()
                    .verticalScroll(scrollState)
                    .padding(horizontal = 20.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp),
        ) {
        Column {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    greetingForNow(ui.serverUsername),
                    style = MaterialTheme.typography.headlineMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                CircleIconButton(
                    R.drawable.ic_settings,
                    "Settings",
                    { vm.openOverlay(AppTab.Settings) },
                )
            }
            Spacer(Modifier.height(16.dp))
            Text(
                ui.serverName ?: "Your music, in its original form",
                style = MaterialTheme.typography.bodyMedium,
                color = MuscxColors.Tertiary,
            )
        }

        if (ui.serverName == null) {
            Column(
                modifier =
                    Modifier.fillMaxWidth()
                        .clip(RoundedCornerShape(MuscxRadius.Lg))
                        .background(MuscxColors.SurfaceContainer)
                        .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    "A home for your music",
                    style =
                        MaterialTheme.typography.headlineSmall.copy(
                            fontSize = 18.sp,
                            lineHeight = 24.sp,
                        ),
                )
                Text(
                    "Connect your personal OpenSubsonic server to start listening.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
                PillButton(
                    text = "Connect a server",
                    primary = true,
                    onClick = { vm.openOverlay(AppTab.Connect) },
                )
            }
            return@Column
        }

        val cardWidth = ((LocalConfiguration.current.screenWidthDp - 52) / 2f).coerceAtMost(220f).dp
        val quickAlbums = ui.recentAlbums.take(4)
        if (quickAlbums.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                SectionHeader("Recently played")
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    quickAlbums.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            pair.forEach { album ->
                                QuickAlbumBanner(
                                    vm = vm,
                                    album = album,
                                    onClick = { vm.openAlbum(album) },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                            if (pair.size == 1) Spacer(Modifier.weight(1f))
                        }
                    }
                }
            }
        }

        // Compact shuffle action instead of a tall hero card above listening continuity.
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .clip(RoundedCornerShape(MuscxRadius.Md))
                    .background(MuscxColors.SurfaceContainer)
                    .clickable { vm.shuffleLibrary() }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_shuffle),
                contentDescription = null,
                tint = MuscxColors.Tertiary,
                modifier = Modifier.size(20.dp),
            )
            Column(modifier = Modifier.weight(1f)) {
                Text("Shuffle your library", style = MaterialTheme.typography.labelLarge)
                Text(
                    "Rediscover something from your collection",
                    style = MaterialTheme.typography.labelSmall,
                )
            }
            Icon(
                painter = painterResource(R.drawable.ic_play),
                contentDescription = "Play shuffled",
                tint = MuscxColors.OnSurface,
                modifier = Modifier.size(20.dp),
            )
        }

        val addedAlbums = ui.albums.take(8)
        if (addedAlbums.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                SectionHeader("Recently added", "See all") {
                    vm.openCollection(com.muscx.player.LibraryKind.Albums)
                }
                LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(addedAlbums, key = { it.id }) { album ->
                        AlbumRailCard(
                            vm = vm,
                            album = album,
                            onClick = { vm.openAlbum(album) },
                            cardSize = cardWidth,
                        )
                    }
                }
            }
        }

        if (ui.randomAlbums.isNotEmpty())
            AlbumShelf("Rediscover your library", ui.randomAlbums, vm, cardWidth)
        if (ui.favoriteArtists.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                SectionHeader("Favorite artists")
                LazyRow(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    items(ui.favoriteArtists, key = { it.id }) { artist ->
                        Column(
                            Modifier.width(88.dp).clickable {
                                vm.openArtist(artist.id, artist.name, artist.coverArt)
                            },
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            CoverArt(vm, artist.coverArt, artist.name, 72.dp, 36.dp)
                            Text(
                                artist.name,
                                style = MaterialTheme.typography.labelLarge,
                                textAlign = TextAlign.Center,
                                maxLines = 2,
                            )
                        }
                    }
                }
            }
        }
        if (ui.frequentAlbums.isNotEmpty())
            AlbumShelf("Most played", ui.frequentAlbums, vm, cardWidth)

        SpacerH(bottomChromePadding())
    }
    }
}

@Composable
fun SearchScreen(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    listState: LazyListState = rememberLazyListState(),
) {
    Column(
        modifier = Modifier.fillMaxSize().padding(horizontal = 20.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text("Search", style = MaterialTheme.typography.headlineMedium)
        TextField(
            value = ui.searchQuery,
            onValueChange = { vm.updateSearch(it) },
            placeholder = { Text("Search songs, albums, artists…") },
            leadingIcon = {
                Icon(
                    painter = painterResource(R.drawable.ic_search),
                    contentDescription = null,
                    tint = MuscxColors.OnSurfaceVariant,
                    modifier = Modifier.size(20.dp),
                )
            },
            trailingIcon = {
                if (ui.searchQuery.isNotEmpty()) {
                    Icon(
                        painter = painterResource(R.drawable.ic_close),
                        contentDescription = "Clear",
                        tint = MuscxColors.OnSurfaceVariant,
                        modifier = Modifier.size(20.dp).clickable { vm.updateSearch("") },
                    )
                }
            },
            singleLine = true,
            shape = RoundedCornerShape(12.dp),
            colors =
                TextFieldDefaults.colors(
                    focusedContainerColor = MuscxColors.SurfaceContainer,
                    unfocusedContainerColor = MuscxColors.SurfaceContainer,
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent,
                ),
            modifier = Modifier.fillMaxWidth(),
        )

        // Filter pills with explicit selection semantics and >= 48dp touch height.
        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(SearchFilter.entries) { filter ->
                val active = ui.searchFilter == filter
                Box(
                    modifier =
                        Modifier.minimumInteractiveComponentSize()
                            .height(40.dp)
                            .clip(RoundedCornerShape(MuscxRadius.Pill))
                            .background(
                                if (active) MuscxColors.PrimaryContainer
                                else MuscxColors.SurfaceContainer
                            )
                            .semantics {
                                selected = active
                                role = Role.Tab
                            }
                            .clickable { vm.setSearchFilter(filter) }
                            .padding(horizontal = 16.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = filter.label,
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                        color =
                            if (active) MuscxColors.OnPrimaryContainer else MuscxColors.OnSurface,
                    )
                }
            }
        }

        val results = ui.searchResults
        val matchingPlaylists =
            remember(ui.searchQuery, ui.playlists) {
                val q = ui.searchQuery.trim().lowercase()
                if (q.isEmpty()) emptyList()
                else ui.playlists.filter { it.name.lowercase().contains(q) }
            }

        if (ui.searchQuery.isBlank()) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                contentPadding = PaddingValues(bottom = bottomChromePadding()),
            ) {
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(
                            "Search your music",
                            style = MaterialTheme.typography.titleSmall,
                        )
                        Text(
                            "Find artists, albums, songs, and playlists instantly.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MuscxColors.OnSurfaceVariant,
                        )
                    }
                }
                if (ui.recentSearches.isNotEmpty()) {
                    item {
                        SectionHeader(
                            "Recent searches",
                            actionLabel = "Clear",
                            onAction = { vm.clearRecentSearches() },
                        )
                    }
                    items(ui.recentSearches, key = { "recent-$it" }) { recent ->
                        Row(
                            modifier =
                                Modifier.fillMaxWidth()
                                    .minimumInteractiveComponentSize()
                                    .clip(RoundedCornerShape(MuscxRadius.Md))
                                    .background(MuscxColors.SurfaceContainer)
                                    .clickable { vm.applyRecentSearch(recent) }
                                    .padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_search),
                                contentDescription = null,
                                tint = MuscxColors.OnSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                            Text(
                                recent,
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Icon(
                                painter = painterResource(R.drawable.ic_chevron_right),
                                contentDescription = null,
                                tint = MuscxColors.OnSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
                item {
                    SpacerH(4.dp)
                    SectionHeader("Browse your collection")
                }
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(
                                Triple(LibraryKind.Artists, R.drawable.ic_mic, "Artists"),
                                Triple(LibraryKind.Albums, R.drawable.ic_album, "Albums"),
                                Triple(LibraryKind.Songs, R.drawable.ic_music_note, "Songs"),
                                Triple(LibraryKind.Playlists, R.drawable.ic_queue_music, "Playlists"),
                                Triple(LibraryKind.Downloads, R.drawable.ic_download, "Downloads"),
                            )
                            .forEach { (kind, iconRes, label) ->
                                Row(
                                    modifier =
                                        Modifier.fillMaxWidth()
                                            .minimumInteractiveComponentSize()
                                            .clip(RoundedCornerShape(MuscxRadius.Md))
                                            .background(MuscxColors.SurfaceContainer)
                                            .clickable {
                                                if (kind == LibraryKind.Downloads) {
                                                    vm.openCollection(LibraryKind.Downloads)
                                                } else {
                                                    vm.setLibraryView(kind)
                                                    vm.setTab(AppTab.Library)
                                                }
                                            }
                                            .padding(horizontal = 14.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Icon(
                                        painter = painterResource(iconRes),
                                        contentDescription = null,
                                        tint = MuscxColors.Tertiary,
                                        modifier = Modifier.size(20.dp),
                                    )
                                    Text(
                                        label,
                                        style = MaterialTheme.typography.labelLarge,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Icon(
                                        painter = painterResource(R.drawable.ic_chevron_right),
                                        contentDescription = null,
                                        tint = MuscxColors.OnSurfaceVariant,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                    }
                }
            }
        } else if (ui.searchError != null && results == null) {
            Column(
                modifier = Modifier.fillMaxSize().padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    ui.searchError,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.Error,
                    textAlign = TextAlign.Center,
                )
                SpacerH(12.dp)
                PillButton(text = "Retry", primary = true, onClick = { vm.retrySearch() })
            }
        } else if (ui.searchBusy && results == null) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Searching…", color = MuscxColors.OnSurfaceVariant)
            }
        } else if (results != null) {
            val showArtists = ui.searchFilter in listOf(SearchFilter.All, SearchFilter.Artists)
            val showAlbums = ui.searchFilter in listOf(SearchFilter.All, SearchFilter.Albums)
            val showSongs = ui.searchFilter in listOf(SearchFilter.All, SearchFilter.Songs)
            val showPlaylists = ui.searchFilter in listOf(SearchFilter.All, SearchFilter.Playlists)
            val noMatches =
                (!showArtists || results.artists.isEmpty()) &&
                    (!showAlbums || results.albums.isEmpty()) &&
                    (!showSongs || results.tracks.isEmpty()) &&
                    (!showPlaylists || matchingPlaylists.isEmpty())

            if (noMatches && !ui.searchBusy) {
                Column(
                    modifier = Modifier.fillMaxSize().padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        "No results for \"${ui.searchQuery.trim()}\"",
                        style = MaterialTheme.typography.titleSmall,
                        textAlign = TextAlign.Center,
                    )
                    SpacerH(6.dp)
                    Text(
                        "Try a different spelling or switch the category filter above.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MuscxColors.OnSurfaceVariant,
                        textAlign = TextAlign.Center,
                    )
                }
            } else {
            val topHit =
                remember(results, matchingPlaylists, ui.searchQuery, ui.searchFilter) {
                    if (ui.searchFilter == SearchFilter.All) {
                        SearchRanking.pickBestResult(results, matchingPlaylists, ui.searchQuery)
                    } else null
                }
            LazyColumn(
                state = listState,
                verticalArrangement = Arrangement.spacedBy(8.dp),
                contentPadding = PaddingValues(bottom = bottomChromePadding()),
            ) {
                if (ui.searchError != null) {
                    item {
                        Row(
                            modifier =
                                Modifier.fillMaxWidth()
                                    .clip(RoundedCornerShape(MuscxRadius.Md))
                                    .background(Color(0xFF471B16))
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                ui.searchError,
                                style = MaterialTheme.typography.labelMedium,
                                color = MuscxColors.Error,
                                modifier = Modifier.weight(1f),
                            )
                            TextButton(onClick = { vm.retrySearch() }) {
                                Text("Retry", color = MuscxColors.OnSurface)
                            }
                        }
                    }
                }
                if (topHit != null) {
                    item(key = "top-hit") {
                        SectionHeader("Top result")
                        SpacerH(8.dp)
                        when (topHit) {
                            is SearchTopHit.Artist -> {
                                val a = topHit.artist
                                Row(
                                    modifier =
                                        Modifier.fillMaxWidth()
                                            .clip(RoundedCornerShape(MuscxRadius.Lg))
                                            .background(MuscxColors.SurfaceContainerHigh)
                                            .clickable { vm.openArtist(a.id, a.name, a.coverArt) }
                                            .padding(14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    CoverArt(vm, a.coverArt, a.name, 64.dp, MuscxRadius.Pill)
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            a.name,
                                            style = MaterialTheme.typography.titleMedium,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            "Artist · ${a.albumCount} albums",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MuscxColors.Tertiary,
                                        )
                                    }
                                    Icon(
                                        painter = painterResource(R.drawable.ic_chevron_right),
                                        contentDescription = "Open artist",
                                        tint = MuscxColors.OnSurfaceVariant,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                            }
                            is SearchTopHit.Album -> {
                                val al = topHit.album
                                Row(
                                    modifier =
                                        Modifier.fillMaxWidth()
                                            .clip(RoundedCornerShape(MuscxRadius.Lg))
                                            .background(MuscxColors.SurfaceContainerHigh)
                                            .clickable { vm.openAlbum(al) }
                                            .padding(14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    CoverArt(vm, al.coverArt, al.name, 64.dp, MuscxRadius.Art)
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            al.name,
                                            style = MaterialTheme.typography.titleMedium,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            "Album · ${al.artist}",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MuscxColors.Tertiary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    Icon(
                                        painter = painterResource(R.drawable.ic_chevron_right),
                                        contentDescription = "Open album",
                                        tint = MuscxColors.OnSurfaceVariant,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                            }
                            is SearchTopHit.Song -> {
                                val tr = topHit.track
                                Row(
                                    modifier =
                                        Modifier.fillMaxWidth()
                                            .clip(RoundedCornerShape(MuscxRadius.Lg))
                                            .background(MuscxColors.SurfaceContainerHigh)
                                            .clickable { vm.playTracks(listOf(tr), 0) }
                                            .padding(14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    CoverArt(vm, tr.coverArt, tr.album, 64.dp, MuscxRadius.Art)
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            tr.title,
                                            style = MaterialTheme.typography.titleMedium,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            "Song · ${tr.artist}",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MuscxColors.Tertiary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    Icon(
                                        painter = painterResource(R.drawable.ic_play),
                                        contentDescription = "Play song",
                                        tint = MuscxColors.OnSurface,
                                        modifier = Modifier.size(24.dp),
                                    )
                                }
                            }
                            is SearchTopHit.Playlist -> {
                                val pl = topHit.playlist
                                Row(
                                    modifier =
                                        Modifier.fillMaxWidth()
                                            .clip(RoundedCornerShape(MuscxRadius.Lg))
                                            .background(MuscxColors.SurfaceContainerHigh)
                                            .clickable { vm.openPlaylist(pl) }
                                            .padding(14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    CoverArt(vm, pl.coverArt, pl.name, 64.dp, MuscxRadius.Art)
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            pl.name,
                                            style = MaterialTheme.typography.titleMedium,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            "Playlist · ${songsLabel(pl.songCount.toInt())}",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MuscxColors.Tertiary,
                                        )
                                    }
                                    Icon(
                                        painter = painterResource(R.drawable.ic_chevron_right),
                                        contentDescription = "Open playlist",
                                        tint = MuscxColors.OnSurfaceVariant,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                            }
                        }
                    }
                }
                if (showArtists && results.artists.isNotEmpty()) {
                    item {
                        val suffix = if (ui.searchHasMoreArtists) "+" else ""
                        SectionHeader(
                            "Artists (${results.artists.size}$suffix)",
                            actionLabel =
                                if (ui.searchFilter == SearchFilter.All && results.artists.size > 3)
                                    "See all"
                                else null,
                            onAction = { vm.setSearchFilter(SearchFilter.Artists) },
                        )
                    }
                    items(
                        if (ui.searchFilter == SearchFilter.All) results.artists.take(3)
                        else results.artists,
                        key = { "ar-${it.id}" },
                    ) { artist ->
                        Row(
                            modifier =
                                Modifier.fillMaxWidth()
                                    .clip(RoundedCornerShape(MuscxRadius.Md))
                                    .background(MuscxColors.SurfaceContainer)
                                    .clickable {
                                        vm.openArtist(artist.id, artist.name, artist.coverArt)
                                    }
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            CoverArt(
                                vm = vm,
                                coverId = artist.coverArt,
                                title = artist.name,
                                size = 44.dp,
                                cornerRadius = MuscxRadius.Pill,
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    artist.name,
                                    style = MaterialTheme.typography.labelLarge,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    "Artist · ${artist.albumCount} albums",
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                            Icon(
                                painter = painterResource(R.drawable.ic_chevron_right),
                                contentDescription = null,
                                tint = MuscxColors.OnSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
                if (showAlbums && results.albums.isNotEmpty()) {
                    item {
                        SpacerH(4.dp)
                        val suffix = if (ui.searchHasMoreAlbums) "+" else ""
                        SectionHeader(
                            "Albums (${results.albums.size}$suffix)",
                            actionLabel =
                                if (ui.searchFilter == SearchFilter.All && results.albums.size > 4)
                                    "See all"
                                else null,
                            onAction = { vm.setSearchFilter(SearchFilter.Albums) },
                        )
                    }
                    items(
                        if (ui.searchFilter == SearchFilter.All) results.albums.take(4)
                        else results.albums,
                        key = { "al-${it.id}" },
                    ) { album ->
                        Row(
                            modifier =
                                Modifier.fillMaxWidth()
                                    .clip(RoundedCornerShape(MuscxRadius.Md))
                                    .background(MuscxColors.SurfaceContainer)
                                    .clickable { vm.openAlbum(album) }
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            CoverArt(
                                vm = vm,
                                coverId = album.coverArt,
                                title = album.name,
                                size = 48.dp,
                                cornerRadius = MuscxRadius.Art,
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    album.name,
                                    style = MaterialTheme.typography.labelLarge,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    "${album.artist}${if (album.year > 0u) " · ${album.year}" else ""}",
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Icon(
                                painter = painterResource(R.drawable.ic_chevron_right),
                                contentDescription = null,
                                tint = MuscxColors.OnSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
                if (showSongs && results.tracks.isNotEmpty()) {
                    item {
                        SpacerH(4.dp)
                        val suffix = if (ui.searchHasMoreSongs) "+" else ""
                        SectionHeader(
                            "Songs (${results.tracks.size}$suffix)",
                            actionLabel =
                                if (ui.searchFilter == SearchFilter.All && results.tracks.size > 10)
                                    "See all"
                                else null,
                            onAction = { vm.setSearchFilter(SearchFilter.Songs) },
                        )
                    }
                    val list =
                        if (ui.searchFilter == SearchFilter.All) results.tracks.take(10)
                        else results.tracks
                    itemsIndexed(list) { idx, track ->
                        TrackRow(
                            vm = vm,
                            track = track,
                            index = idx,
                            active = ui.currentTrack?.id == track.id,
                            showCover = true,
                            onClick = { vm.playTracks(results.tracks, idx) },
                        )
                    }
                }
                if (showPlaylists && matchingPlaylists.isNotEmpty()) {
                    item {
                        SpacerH(4.dp)
                        SectionHeader("Playlists (${matchingPlaylists.size})")
                    }
                    items(matchingPlaylists, key = { "pl-${it.id}" }) { playlist ->
                        Row(
                            modifier =
                                Modifier.fillMaxWidth()
                                    .clip(RoundedCornerShape(MuscxRadius.Md))
                                    .background(MuscxColors.SurfaceContainer)
                                    .clickable { vm.openPlaylist(playlist) }
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            CoverArt(
                                vm = vm,
                                coverId = playlist.coverArt,
                                title = playlist.name,
                                size = 48.dp,
                                cornerRadius = MuscxRadius.Art,
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    playlist.name,
                                    style = MaterialTheme.typography.labelLarge,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    songsLabel(playlist.songCount.toInt()),
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                            Icon(
                                painter = painterResource(R.drawable.ic_chevron_right),
                                contentDescription = null,
                                tint = MuscxColors.OnSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
                val canLoadMore =
                    (ui.searchFilter == SearchFilter.Songs && ui.searchHasMoreSongs) ||
                        (ui.searchFilter == SearchFilter.Albums && ui.searchHasMoreAlbums) ||
                        (ui.searchFilter == SearchFilter.Artists && ui.searchHasMoreArtists)
                if (canLoadMore) {
                    item {
                        Box(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            PillButton(
                                text = if (ui.searchLoadingMore) "Loading…" else "Load more",
                                onClick = {
                                    if (!ui.searchLoadingMore) vm.loadMoreSearch(ui.searchFilter)
                                },
                            )
                        }
                    }
                }
            }
            }
        }
    }
}

@Composable
fun LibraryScreen(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    gridState: LazyGridState = rememberLazyGridState(),
) = LibraryHubScreen(vm, ui, gridState)

@Composable
fun CollectionDetailScreen(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    isPlaylist: Boolean,
) {
    val album = ui.selectedAlbum
    val playlist = ui.selectedPlaylist
    val title = if (isPlaylist) playlist?.name.orEmpty() else album?.name.orEmpty()
    val primaryLine =
        if (isPlaylist) {
            "${playlist?.owner?.ifBlank { ui.serverName ?: "Your playlist" }.orEmpty()} · Your playlist"
        } else {
            album?.artist?.ifBlank { "Unknown artist" }.orEmpty()
        }
    val coverId = if (isPlaylist) playlist?.coverArt.orEmpty() else album?.coverArt.orEmpty()
    val tracks = if (isPlaylist) playlist?.tracks.orEmpty() else album?.tracks.orEmpty()
    val badge = if (!isPlaylist) qualityBadgeText(tracks.firstOrNull()) else null
    val totalMinutes = (tracks.sumOf { it.duration.toLong() } / 60L)
    val favorite =
        if (!isPlaylist && album != null) {
            ui.favoriteOverrides[album.id] ?: album.starred.isNotBlank()
        } else {
            false
        }

    val heroBase = safeHeroColor(ui.coverColors[coverId])
    val shelfBackground =
        Color(
            red = (heroBase.red * 0.45f).coerceIn(0f, 1f),
            green = (heroBase.green * 0.45f).coerceIn(0f, 1f),
            blue = (heroBase.blue * 0.45f).coerceIn(0f, 1f),
            alpha = 1f,
        )

    val listState = rememberLazyListState()
    val screenWidthDp = LocalConfiguration.current.screenWidthDp.dp
    val heroArtHeight = screenWidthDp
    val density = LocalDensity.current
    val heroPx = with(density) { heroArtHeight.toPx() }.coerceAtLeast(1f)
    val scrollOffset =
        if (listState.firstVisibleItemIndex == 0) {
            listState.firstVisibleItemScrollOffset.toFloat()
        } else {
            heroPx
        }
    val collapse = (scrollOffset / (heroPx * 0.72f)).coerceIn(0f, 1f)
    var menuOpen by remember { mutableStateOf(false) }
    var sheetTrack by remember { mutableStateOf<Pair<Int, FfiTrack>?>(null) }
    var showRenameDialog by remember { mutableStateOf(false) }
    var renameText by remember { mutableStateOf("") }
    var showDeleteConfirm by remember { mutableStateOf(false) }

    Box(modifier = Modifier.fillMaxSize().background(shelfBackground)) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = bottomChromePadding()),
        ) {
            item {
                Box(modifier = Modifier.fillMaxWidth().background(heroBase)) {
                    // Full-width square artwork aligned from the very top edge so top details stay visible.
                    Box(
                        modifier =
                            Modifier.fillMaxWidth()
                                .height(heroArtHeight)
                                .clip(RoundedCornerShape(0.dp))
                    ) {
                        CoverArt(
                            vm = vm,
                            coverId = coverId,
                            title = title,
                            size = heroArtHeight,
                            cornerRadius = 0.dp,
                            imageAlignment = Alignment.TopCenter,
                            modifier =
                                Modifier.fillMaxSize().graphicsLayer {
                                    translationY = scrollOffset * 0.42f
                                    val s = 1f + collapse * 0.08f
                                    scaleX = s
                                    scaleY = s
                                    alpha = 1f - collapse * 0.65f
                                },
                        )
                        // Subtle top scrim for bright covers + bottom gradient starting at 50%
                        // and ramping steeper behind the title for legibility.
                        Box(
                            modifier =
                                Modifier.fillMaxSize()
                                    .background(
                                        Brush.verticalGradient(
                                            0.0f to Color.Black.copy(alpha = 0.38f),
                                            0.18f to Color.Transparent,
                                            0.50f to Color.Transparent,
                                            0.64f to heroBase.copy(alpha = 0.56f),
                                            0.80f to heroBase.copy(alpha = 0.88f),
                                            1.0f to heroBase,
                                        )
                                    )
                        )
                    }

                    // Title block begins at 61.8% (golden ratio) of the artwork height.
                    Column(
                        modifier =
                            Modifier.fillMaxWidth()
                                .padding(
                                    top = heroArtHeight * 0.618f,
                                    start = 20.dp,
                                    end = 20.dp,
                                    bottom = 16.dp,
                                ),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Text(
                                title,
                                style =
                                    MaterialTheme.typography.displaySmall.copy(
                                        fontSize = 32.sp,
                                        lineHeight = 36.sp,
                                        shadow =
                                            Shadow(
                                                color = Color.Black.copy(alpha = 0.45f),
                                                offset = Offset(0f, 2f),
                                                blurRadius = 10f,
                                            ),
                                    ),
                                textAlign = TextAlign.Center,
                            )
                            Text(
                                text = primaryLine,
                                style =
                                    MaterialTheme.typography.titleSmall.copy(
                                        fontSize = 20.sp,
                                        lineHeight = 24.sp,
                                    ),
                                color = MuscxColors.Primary,
                                textAlign = TextAlign.Center,
                                modifier =
                                    Modifier.clickable(enabled = !isPlaylist && album != null) {
                                        album?.let {
                                            vm.openArtist(it.artistId, it.artist, it.coverArt)
                                        }
                                    },
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    text =
                                        if (isPlaylist) {
                                            songsLabel(tracks.size)
                                        } else {
                                            "Album${album?.year?.takeIf { it > 0u }?.let { " · $it" }.orEmpty()}"
                                        },
                                    style =
                                        MaterialTheme.typography.labelMedium.copy(
                                            fontSize = 12.sp,
                                            lineHeight = 16.sp,
                                        ),
                                )
                                if (badge != null) {
                                    Text(
                                        text = badge,
                                        style =
                                            MaterialTheme.typography.labelSmall.copy(
                                                fontFamily = FontFamily.Monospace,
                                                fontSize = 12.sp,
                                                lineHeight = 16.sp,
                                                color = MuscxColors.OnSurface,
                                            ),
                                        modifier =
                                            Modifier.clip(RoundedCornerShape(6.dp))
                                                .background(Color(0x26FFFFFF))
                                                .padding(horizontal = 6.dp, vertical = 3.dp),
                                    )
                                }
                            }
                        }

                        SpacerH(8.dp)
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            CircleIconButton(
                                iconRes = R.drawable.ic_shuffle,
                                contentDescription = "Shuffle",
                                onClick = { if (tracks.isNotEmpty()) vm.playShuffled(tracks) },
                                outlined = true,
                                size = 48.dp,
                                iconSize = 22.dp,
                            )
                            PillButton(
                                text = if (tracks.isEmpty()) "Loading…" else "Play",
                                primary = true,
                                iconRes = if (tracks.isEmpty()) null else R.drawable.ic_play,
                                onClick = { if (tracks.isNotEmpty()) vm.playTracks(tracks, 0) },
                                modifier = Modifier.widthIn(min = 160.dp).height(48.dp),
                            )
                            CircleIconButton(
                                iconRes =
                                    when {
                                        isPlaylist -> R.drawable.ic_playlist_play
                                        favorite -> R.drawable.ic_star
                                        else -> R.drawable.ic_star_outline
                                    },
                                contentDescription =
                                    when {
                                        isPlaylist -> "Queue playlist"
                                        favorite -> "Remove album from favorites"
                                        else -> "Favorite album"
                                    },
                                onClick = {
                                    if (isPlaylist && tracks.isNotEmpty()) {
                                        vm.playNext(tracks.first())
                                        tracks.drop(1).forEach { vm.addToQueue(it) }
                                    } else if (album != null) {
                                        vm.toggleAlbumFavorite(album)
                                    }
                                },
                                outlined = true,
                                size = 48.dp,
                                iconSize = 22.dp,
                            )
                        }

                        if (isPlaylist && playlist?.comment?.isNotBlank() == true) {
                            Text(
                                playlist.comment,
                                style = MaterialTheme.typography.labelMedium,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                }
            }

            itemsIndexed(tracks) { index, track ->
                Column(
                    modifier =
                        Modifier.fillMaxWidth().background(heroBase).padding(horizontal = 16.dp)
                ) {
                    Box(
                        modifier =
                            Modifier.fillMaxWidth()
                                .height(0.5.dp)
                                .background(MuscxColors.OutlineVariant.copy(alpha = 0.4f))
                    )
                    TrackRow(
                        vm = vm,
                        track = track,
                        index = index,
                        active = ui.currentTrack?.id == track.id,
                        showCover = isPlaylist,
                        showNumber = true,
                        onClick = { vm.playTracks(tracks, index) },
                        onMore = { sheetTrack = index to track },
                    )
                }
            }

            item {
                val featuredArtists =
                    remember(tracks, ui.artists) {
                        if (!isPlaylist) {
                            emptyList()
                        } else {
                            val seen = linkedMapOf<String, Triple<String, String, String>>()
                            tracks.forEach { track ->
                                val credits =
                                    if (track.artists.any { it.name.isNotBlank() }) {
                                        track.artists.map { it.id to it.name }
                                    } else {
                                        listOf(track.artistId to track.artist)
                                    }
                                credits.forEach { (id, name) ->
                                    val cleanName = name.trim()
                                    if (cleanName.isNotEmpty()) {
                                        val known =
                                            ui.artists.firstOrNull {
                                                (id.isNotBlank() && it.id == id) ||
                                                    it.name.equals(cleanName, ignoreCase = true)
                                            }
                                        val key =
                                            (known?.id?.ifBlank { null }
                                                ?: id.ifBlank { cleanName.lowercase() })
                                        if (!seen.containsKey(key)) {
                                            seen[key] =
                                                Triple(
                                                    known?.id ?: id,
                                                    known?.name ?: cleanName,
                                                    known?.coverArt ?: track.coverArt,
                                                )
                                        }
                                    }
                                }
                            }
                            seen.values.toList()
                        }
                    }
                Column(
                    modifier =
                        Modifier.fillMaxWidth()
                            .background(shelfBackground)
                            .padding(horizontal = 20.dp, vertical = 20.dp),
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                ) {
                    Text(
                        "${songsLabel(tracks.size)} · $totalMinutes min",
                        style = MaterialTheme.typography.labelMedium,
                    )

                    if (!isPlaylist) {
                        val artistName = album?.artist?.ifBlank { "this artist" } ?: "this artist"
                        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            SectionHeader("More by $artistName")
                            if (ui.moreByArtist.isEmpty()) {
                                Text(
                                    "No other albums by $artistName are available on this server.",
                                    style = MaterialTheme.typography.labelMedium,
                                )
                            } else {
                                LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                    items(ui.moreByArtist, key = { it.id }) { other ->
                                        AlbumRailCard(
                                            vm = vm,
                                            album = other,
                                            onClick = { vm.openAlbum(other) },
                                            cardSize = 140.dp,
                                        )
                                    }
                                }
                            }
                        }
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            SectionHeader("Featured Artists")
                            if (featuredArtists.isEmpty()) {
                                Text(
                                    "Artist information will appear here when songs are added to this playlist.",
                                    style = MaterialTheme.typography.labelMedium,
                                )
                            } else {
                                LazyRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                                    items(
                                        featuredArtists,
                                        key = { it.first.ifBlank { it.second } },
                                    ) { (id, name, art) ->
                                        Column(
                                            horizontalAlignment = Alignment.CenterHorizontally,
                                            verticalArrangement = Arrangement.spacedBy(8.dp),
                                            modifier =
                                                Modifier.width(96.dp).clickable {
                                                    vm.openArtist(id, name, art)
                                                },
                                        ) {
                                            CoverArt(
                                                vm = vm,
                                                coverId = art,
                                                title = name,
                                                size = 88.dp,
                                                cornerRadius = MuscxRadius.Pill,
                                            )
                                            Text(
                                                text = name,
                                                style = MaterialTheme.typography.labelMedium,
                                                color = MuscxColors.OnSurface,
                                                textAlign = TextAlign.Center,
                                                maxLines = 2,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Box(
            modifier =
                Modifier.fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            listOf(
                                heroBase.copy(alpha = collapse * 0.96f),
                                heroBase.copy(alpha = collapse * 0.65f),
                                Color.Transparent,
                            )
                        )
                    )
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                CircleIconButton(
                    iconRes = R.drawable.ic_arrow_back,
                    contentDescription = "Back",
                    onClick = { vm.navigateBack() },
                    outlined = true,
                    size = 42.dp,
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    color = Color.White.copy(alpha = ((collapse - 0.35f) / 0.5f).coerceIn(0f, 1f)),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (collapse > 0.5f && tracks.isNotEmpty()) {
                        CircleIconButton(
                            iconRes = R.drawable.ic_play,
                            contentDescription = "Play $title",
                            onClick = { vm.playTracks(tracks, 0) },
                            outlined = false,
                            size = 42.dp,
                        )
                    }
                    CircleIconButton(
                        iconRes = R.drawable.ic_save,
                        contentDescription = "Save queue",
                        onClick = { vm.saveRemoteQueue() },
                        outlined = true,
                        size = 42.dp,
                    )
                    Box {
                        CircleIconButton(
                            iconRes = R.drawable.ic_more_vert,
                            contentDescription = "Options",
                            onClick = { menuOpen = true },
                            outlined = true,
                            size = 42.dp,
                        )
                        DropdownMenu(
                            expanded = menuOpen,
                            onDismissRequest = { menuOpen = false },
                            modifier = Modifier.background(MuscxColors.SurfaceContainerHigh),
                        ) {
                            DropdownMenuItem(
                                text = {
                                    Text("Save queue to server", color = MuscxColors.OnSurface)
                                },
                                onClick = {
                                    menuOpen = false
                                    vm.saveRemoteQueue()
                                },
                            )
                            DropdownMenuItem(
                                text = {
                                    Text("Resume saved queue", color = MuscxColors.OnSurface)
                                },
                                onClick = {
                                    menuOpen = false
                                    vm.loadRemoteQueue()
                                },
                            )
                            if (tracks.isNotEmpty()) {
                                DropdownMenuItem(
                                    text = {
                                        Text(
                                            if (isPlaylist) "Download playlist" else "Download album",
                                            color = MuscxColors.OnSurface,
                                        )
                                    },
                                    onClick = {
                                        menuOpen = false
                                        vm.downloadTracks(tracks, title.ifBlank { "collection" })
                                    },
                                )
                            }
                            if (isPlaylist && playlist != null) {
                                DropdownMenuItem(
                                    text = {
                                        Text("Rename playlist", color = MuscxColors.OnSurface)
                                    },
                                    onClick = {
                                        menuOpen = false
                                        renameText = playlist.name
                                        showRenameDialog = true
                                    },
                                )
                                DropdownMenuItem(
                                    text = {
                                        Text("Delete playlist", color = MuscxColors.Error)
                                    },
                                    onClick = {
                                        menuOpen = false
                                        showDeleteConfirm = true
                                    },
                                )
                            }
                            if (!isPlaylist && album != null) {
                                DropdownMenuItem(
                                    text = {
                                        Text(
                                            if (favorite) "Remove from favorites"
                                            else "Favorite album",
                                            color = MuscxColors.OnSurface,
                                        )
                                    },
                                    onClick = {
                                        menuOpen = false
                                        vm.toggleAlbumFavorite(album)
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }

        sheetTrack?.let { (rowIndex, track) ->
            TrackOptionsSheet(
                vm = vm,
                ui = ui,
                track = track,
                playlistId = if (isPlaylist) playlist?.id else null,
                playlistIndex = if (isPlaylist) rowIndex else null,
                onDismiss = { sheetTrack = null },
            )
        }

        if (showRenameDialog && isPlaylist && playlist != null) {
            AlertDialog(
                onDismissRequest = { showRenameDialog = false },
                containerColor = MuscxColors.SurfaceContainerHigh,
                title = { Text("Rename playlist") },
                text = {
                    OutlinedTextField(
                        value = renameText,
                        onValueChange = { renameText = it },
                        label = { Text("Playlist name") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                },
                confirmButton = {
                    TextButton(
                        onClick = {
                            vm.renamePlaylist(playlist.id, renameText)
                            showRenameDialog = false
                        }
                    ) {
                        Text("Save", color = MuscxColors.Tertiary)
                    }
                },
                dismissButton = {
                    TextButton(onClick = { showRenameDialog = false }) {
                        Text("Cancel")
                    }
                },
            )
        }

        if (showDeleteConfirm && isPlaylist && playlist != null) {
            AlertDialog(
                onDismissRequest = { showDeleteConfirm = false },
                containerColor = MuscxColors.SurfaceContainerHigh,
                title = { Text("Delete playlist?") },
                text = {
                    Text("Remove \"${playlist.name}\" permanently from your server?")
                },
                confirmButton = {
                    TextButton(
                        onClick = {
                            showDeleteConfirm = false
                            vm.deletePlaylist(playlist.id, playlist.name)
                        }
                    ) {
                        Text("Delete", color = MuscxColors.Error)
                    }
                },
                dismissButton = {
                    TextButton(onClick = { showDeleteConfirm = false }) {
                        Text("Cancel")
                    }
                },
            )
        }
    }
}

/** Apple Music-style song options bottom sheet modeled after the uploaded screen recording. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrackOptionsSheet(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    track: FfiTrack,
    playlistId: String? = null,
    playlistIndex: Int? = null,
    showSleepTimer: Boolean = false,
    onOpenSleepTimer: (() -> Unit)? = null,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val starred = ui.trackFavoriteOverrides[track.id] ?: track.starred.isNotBlank()
    var pickingPlaylist by remember { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Color(0xFF141414),
        contentColor = MuscxColors.OnSurface,
        dragHandle = { BottomSheetDefaults.DragHandle(color = Color.White.copy(alpha = 0.28f)) },
    ) {
        Column(
            modifier =
                Modifier.fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 24.dp)
        ) {
            // Compact legible track header
            Row(
                modifier =
                    Modifier.fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 8.dp)
                        .semantics(mergeDescendants = true) {},
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CoverArt(
                    vm = vm,
                    coverId = track.coverArt,
                    title = track.album,
                    size = 48.dp,
                    cornerRadius = MuscxRadius.Art,
                )
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        track.title,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        buildString {
                            append(track.artist)
                            if (track.album.isNotBlank()) append(" · ${track.album}")
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = MuscxColors.OnSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            SpacerH(6.dp)
            Box(
                modifier =
                    Modifier.fillMaxWidth()
                        .height(0.5.dp)
                        .background(MuscxColors.OutlineVariant.copy(alpha = 0.35f))
            )
            SpacerH(4.dp)

            if (pickingPlaylist) {
                SheetActionRow(R.drawable.ic_arrow_back, "Back to options") {
                    pickingPlaylist = false
                }
                ui.playlists.forEach { playlist ->
                    SheetActionRow(R.drawable.ic_queue_music, playlist.name) {
                        vm.addTrackToPlaylist(playlist.id, playlist.name, track)
                        onDismiss()
                    }
                }
                if (ui.playlists.isEmpty()) {
                    Text(
                        "No playlists available.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MuscxColors.OnSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 24.dp, vertical = 14.dp),
                    )
                }
            } else {
                // Group 1: Everyday playback actions
                SheetActionRow(R.drawable.ic_playlist_play, "Play next") {
                    vm.playNext(track)
                    onDismiss()
                }
                SheetActionRow(R.drawable.ic_queue_music, "Add to end of queue") {
                    vm.addToQueue(track)
                    onDismiss()
                }

                // Group 2: Collection actions
                SheetDivider()
                SheetActionRow(R.drawable.ic_playlist_add, "Add to a playlist…") {
                    pickingPlaylist = true
                }
                SheetActionRow(
                    if (starred) R.drawable.ic_star else R.drawable.ic_star_outline,
                    if (starred) "Remove from favorites" else "Add to favorites",
                ) {
                    vm.toggleTrackFavorite(track)
                    onDismiss()
                }
                val isDownloaded = track.id in ui.downloadedIds
                val isDownloading = track.id in ui.downloadingIds
                SheetActionRow(
                    if (isDownloaded) R.drawable.ic_download_done else R.drawable.ic_download,
                    when {
                        isDownloaded -> "Remove download"
                        isDownloading -> "Downloading…"
                        else -> "Download for offline"
                    },
                ) {
                    if (isDownloaded) vm.removeDownload(track.id)
                    else if (!isDownloading) vm.downloadTrack(track)
                    onDismiss()
                }

                // Group 3: Navigation & details
                SheetDivider()
                SheetActionRow(R.drawable.ic_album, "Go to album") {
                    onDismiss()
                    vm.openTrackAlbum(track)
                }
                SheetActionRow(R.drawable.ic_mic, "Go to artist") {
                    val primaryCredit = track.artists.firstOrNull { it.name.isNotBlank() }
                    val targetId = primaryCredit?.id?.ifBlank { track.artistId } ?: track.artistId
                    val targetName = primaryCredit?.name ?: track.artist
                    onDismiss()
                    vm.openArtist(targetId, targetName, track.coverArt)
                }
                SheetActionRow(R.drawable.ic_lyrics, "View lyrics") {
                    onDismiss()
                    if (ui.currentTrack?.id != track.id) {
                        vm.playTracks(listOf(track), 0, 0L, autoplay = true)
                    }
                    vm.loadLyricsForCurrent()
                    vm.openOverlay(AppTab.Lyrics)
                }
                if (showSleepTimer && onOpenSleepTimer != null) {
                    SheetActionRow(
                        R.drawable.ic_timer,
                        ui.sleepTimerLabel?.let { "Sleep timer ($it)" } ?: "Sleep timer",
                    ) {
                        onDismiss()
                        onOpenSleepTimer()
                    }
                }
                SheetActionRow(R.drawable.ic_share, "Share song") {
                    vm.shareTrack(context, track)
                    onDismiss()
                }

                // Group 4: Destructive removal separated at the bottom
                if (playlistId != null && playlistIndex != null) {
                    SheetDivider()
                    SheetActionRow(
                        R.drawable.ic_remove_circle,
                        "Remove from playlist",
                        tint = MuscxColors.Error,
                    ) {
                        vm.removeTrackFromPlaylist(playlistId, playlistIndex, track.title)
                        onDismiss()
                    }
                }
            }
        }
    }
}

@Composable
private fun SheetDivider() {
    Box(
        modifier =
            Modifier.fillMaxWidth()
                .padding(vertical = 4.dp)
                .height(0.5.dp)
                .background(MuscxColors.OutlineVariant.copy(alpha = 0.25f))
    )
}

@Composable
private fun SheetActionRow(
    @DrawableRes iconRes: Int,
    label: String,
    tint: Color = MuscxColors.OnSurface,
    onClick: () -> Unit,
) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .minimumInteractiveComponentSize()
                .clickable(onClick = onClick)
                .padding(horizontal = 24.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        Icon(
            painter = painterResource(iconRes),
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(22.dp),
        )
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            fontSize = 15.sp,
            color = tint,
        )
    }
}

/** Apple Music–style Artist page with progressive hero blur, action trio, latest release card,
 *  top songs, horizontal release carousels, and similar artists. */
@Composable
fun ArtistDetailScreen(vm: MuscxViewModel, ui: PlayerUiState) {
    val artist = ui.selectedArtist ?: return
    val allAlbums = ui.artistAlbums
    val topTracks = ui.artistTopTracks
    val appearsOn = ui.artistAppearsOn
    val similar = ui.relatedArtists
    val context = LocalContext.current

    val fullAlbums =
        remember(allAlbums) {
            val lps = allAlbums.filter { it.songCount > 3u }
            if (lps.isNotEmpty()) lps else allAlbums
        }
    val singlesAndEps =
        remember(allAlbums, fullAlbums) {
            if (fullAlbums.size == allAlbums.size) emptyList()
            else allAlbums.filter { it.songCount <= 3u }
        }
    val latestRelease = allAlbums.firstOrNull() ?: appearsOn.firstOrNull()
    val albumYears =
        remember(ui.albums, allAlbums, appearsOn) {
            (ui.albums + appearsOn + allAlbums)
                .filter { it.year > 0u }
                .associate { it.id to it.year }
        }
    val primaryGenre =
        remember(allAlbums) {
            allAlbums.firstNotNullOfOrNull { it.genre.trim().takeIf { g -> g.isNotEmpty() } }
        }

    val coverId = artist.coverArt.ifBlank { latestRelease?.coverArt.orEmpty() }
    val heroBase =
        remember(ui.coverColors[coverId]) {
            val raw = Color((0xFF000000L or (ui.coverColors[coverId] ?: 0x1E2220L)).toInt())
            val lum = 0.2126f * raw.red + 0.7152f * raw.green + 0.0722f * raw.blue
            val scale = if (lum > 0.14f) (0.14f / lum) else 0.92f
            Color(
                red = (raw.red * scale).coerceIn(0.05f, 1f),
                green = (raw.green * scale).coerceIn(0.05f, 1f),
                blue = (raw.blue * scale).coerceIn(0.05f, 1f),
                alpha = 1f,
            )
        }
    val deepTint =
        Color(
            red = (heroBase.red * 0.78f).coerceIn(0f, 1f),
            green = (heroBase.green * 0.78f).coerceIn(0f, 1f),
            blue = (heroBase.blue * 0.78f).coerceIn(0f, 1f),
            alpha = 1f,
        )

    val starred =
        ui.artistFavoriteOverrides[artist.id] ?: artist.starred.isNotBlank()
    var showAllTopSongs by remember(artist.id) { mutableStateOf(false) }
    var expandAlbums by remember(artist.id) { mutableStateOf(false) }
    var showInfoSheet by remember { mutableStateOf(false) }
    var showOptionsSheet by remember { mutableStateOf(false) }
    var menuTrack by remember { mutableStateOf<FfiTrack?>(null) }

    val listState = rememberLazyListState()
    val screenWidthDp = LocalConfiguration.current.screenWidthDp.dp
    val density = LocalDensity.current
    val heroHeightDp = (screenWidthDp * 0.84f).coerceAtMost(350.dp)
    val heroPx = with(density) { heroHeightDp.toPx() }.coerceAtLeast(1f)
    val scrollOffset =
        if (listState.firstVisibleItemIndex == 0) {
            listState.firstVisibleItemScrollOffset.toFloat()
        } else {
            heroPx
        }
    val collapse = (scrollOffset / (heroPx * 0.65f)).coerceIn(0f, 1f)
    val carouselCardWidth = (screenWidthDp - 56.dp) / 2.15f
    val visibleTopTracks = if (showAllTopSongs) topTracks else topTracks.take(5)

    val playArtistAction: () -> Unit = {
        when {
            topTracks.isNotEmpty() -> vm.playTracks(topTracks, 0, 0L, autoplay = true)
            latestRelease != null -> vm.playAlbumNow(latestRelease, shuffle = false)
        }
    }

    val badgeLabel =
        when {
            primaryGenre != null && allAlbums.isNotEmpty() ->
                "$primaryGenre · ${if (allAlbums.size == 1) "1 album" else "${allAlbums.size} albums"}"
            allAlbums.isNotEmpty() ->
                if (allAlbums.size == 1) "1 album" else "${allAlbums.size} albums"
            topTracks.isNotEmpty() -> songsLabel(topTracks.size)
            else -> "Artist"
        }

    Box(
        modifier =
            Modifier.fillMaxSize()
                .background(Brush.verticalGradient(listOf(heroBase, deepTint)))
    ) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = bottomChromePadding(28.dp)),
        ) {
            // Full-bleed hero portrait + progressive blur + centered title + circular action trio
            item {
                Box(
                    modifier =
                        Modifier.fillMaxWidth().height(heroHeightDp + 34.dp).clipToBounds()
                ) {
                    Box(modifier = Modifier.fillMaxWidth().height(heroHeightDp).clipToBounds()) {
                        CoverArt(
                            vm = vm,
                            coverId = coverId,
                            title = artist.name,
                            size = screenWidthDp,
                            cornerRadius = 0.dp,
                            modifier =
                                Modifier.fillMaxSize().graphicsLayer {
                                    translationY = scrollOffset * 0.36f
                                    val s = 1f + collapse * 0.06f
                                    scaleX = s
                                    scaleY = s
                                },
                        )
                        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S) {
                            CoverArt(
                                vm = vm,
                                coverId = coverId,
                                title = "",
                                size = screenWidthDp,
                                cornerRadius = 0.dp,
                                modifier =
                                    Modifier.fillMaxSize()
                                        .graphicsLayer {
                                            translationY = scrollOffset * 0.36f
                                            val s = 1f + collapse * 0.06f
                                            scaleX = s
                                            scaleY = s
                                            compositingStrategy = CompositingStrategy.Offscreen
                                        }
                                        .blur(26.dp)
                                        .drawWithContent {
                                            drawContent()
                                            drawRect(
                                                brush =
                                                    Brush.verticalGradient(
                                                        0.0f to Color.Transparent,
                                                        0.44f to Color.Transparent,
                                                        0.70f to Color.White.copy(alpha = 0.88f),
                                                        1.0f to Color.White,
                                                    ),
                                                blendMode = BlendMode.DstIn,
                                            )
                                        },
                            )
                        }
                        // Continuous vertical blend into page tint
                        Box(
                            modifier =
                                Modifier.fillMaxSize()
                                    .background(
                                        Brush.verticalGradient(
                                            0.0f to Color(0x52000000),
                                            0.18f to Color.Transparent,
                                            0.46f to Color.Transparent,
                                            0.66f to heroBase.copy(alpha = 0.45f),
                                            0.84f to heroBase.copy(alpha = 0.86f),
                                            1.0f to heroBase,
                                        )
                                    )
                        )
                    }

                    // Bottom hero metadata + action trio pinned cleanly over the blurred base
                    Column(
                        modifier =
                            Modifier.align(Alignment.BottomCenter)
                                .fillMaxWidth()
                                .padding(horizontal = 24.dp, vertical = 14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            modifier =
                                Modifier.clip(RoundedCornerShape(MuscxRadius.Pill))
                                    .background(Color(0x38FFFFFF))
                                    .padding(horizontal = 12.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_music_note),
                                contentDescription = null,
                                tint = Color.White,
                                modifier = Modifier.size(13.dp),
                            )
                            Text(
                                text = badgeLabel,
                                style = MaterialTheme.typography.labelMedium,
                                color = Color.White,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }

                        Text(
                            text = artist.name,
                            style =
                                MaterialTheme.typography.displaySmall.copy(
                                    fontSize = 34.sp,
                                    lineHeight = 38.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                ),
                            color = Color.White,
                            textAlign = TextAlign.Center,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )

                        SpacerH(2.dp)

                        // Apple Music trio: (i) frosted | (▶) solid white | (★) frosted
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(18.dp),
                        ) {
                            Box(
                                modifier =
                                    Modifier.size(46.dp)
                                        .clip(CircleShape)
                                        .background(Color(0x28FFFFFF))
                                        .clickable { showInfoSheet = true },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_info),
                                    contentDescription = "Artist info",
                                    tint = Color.White,
                                    modifier = Modifier.size(22.dp),
                                )
                            }

                            Box(
                                modifier =
                                    Modifier.size(64.dp)
                                        .clip(CircleShape)
                                        .background(Color.White)
                                        .clickable(onClick = playArtistAction),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_play),
                                    contentDescription = "Play",
                                    tint = Color(0xFF0A0A0A),
                                    modifier = Modifier.size(30.dp),
                                )
                            }

                            Box(
                                modifier =
                                    Modifier.size(46.dp)
                                        .clip(CircleShape)
                                        .background(Color(0x28FFFFFF))
                                        .clickable { vm.toggleArtistFavorite(artist) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    painter =
                                        painterResource(
                                            if (starred) R.drawable.ic_star
                                            else R.drawable.ic_star_outline
                                        ),
                                    contentDescription =
                                        if (starred) "Unfavorite artist" else "Favorite artist",
                                    tint = if (starred) Color.White else Color.White.copy(alpha = 0.92f),
                                    modifier = Modifier.size(22.dp),
                                )
                            }
                        }
                    }
                }
            }

            // Latest Release frosted glass card
            if (latestRelease != null) {
                item {
                    SpacerH(6.dp)
                    Row(
                        modifier =
                            Modifier.fillMaxWidth()
                                .padding(horizontal = 20.dp)
                                .clip(RoundedCornerShape(16.dp))
                                .background(Color(0x1CFFFFFF))
                                .border(
                                    0.5.dp,
                                    Color(0x1EFFFFFF),
                                    RoundedCornerShape(16.dp),
                                )
                                .clickable { vm.openAlbum(latestRelease) }
                                .padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        CoverArt(
                            vm = vm,
                            coverId = latestRelease.coverArt,
                            title = latestRelease.name,
                            size = 74.dp,
                            cornerRadius = 10.dp,
                        )
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Text(
                                text =
                                    if (latestRelease.year > 0u) "${latestRelease.year}"
                                    else "Latest Release",
                                style = MaterialTheme.typography.labelSmall,
                                color = Color.White.copy(alpha = 0.68f),
                            )
                            Text(
                                text = latestRelease.name,
                                style =
                                    MaterialTheme.typography.titleSmall.copy(
                                        fontSize = 15.sp,
                                        lineHeight = 19.sp,
                                        fontWeight = FontWeight.Bold,
                                    ),
                                color = Color.White,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text =
                                    if (latestRelease.songCount > 0u)
                                        songsLabel(latestRelease.songCount.toInt())
                                    else latestRelease.genre.ifBlank { "Album" },
                                style = MaterialTheme.typography.labelSmall,
                                color = Color.White.copy(alpha = 0.68f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Box(
                            modifier =
                                Modifier.size(48.dp)
                                    .clip(CircleShape)
                                    .background(Color(0x22FFFFFF))
                                    .clickable { vm.addAlbumToQueue(latestRelease) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_playlist_play),
                                contentDescription = "Queue ${latestRelease.name}",
                                tint = Color.White,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                    }
                    SpacerH(24.dp)
                }
            }

            // Top Songs list (5 songs with hairline dividers + subtle starred gutter icon)
            if (visibleTopTracks.isNotEmpty()) {
                item {
                    ArtistSectionTitle(
                        title = "Top Songs",
                        onClick =
                            if (topTracks.size > 5) ({ showAllTopSongs = !showAllTopSongs })
                            else playArtistAction,
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    SpacerH(8.dp)
                }
                itemsIndexed(visibleTopTracks, key = { _, tr -> "top-${tr.id}" }) { idx, track ->
                    val isPlaying = ui.currentTrack?.id == track.id
                    val trackStarred =
                        ui.trackFavoriteOverrides[track.id] ?: track.starred.isNotBlank()
                    val year = albumYears[track.albumId] ?: 0u
                    val subtitle =
                        buildString {
                            append(track.album.ifBlank { track.artist })
                            if (year > 0u) append(" · $year")
                        }
                    ArtistTopSongRow(
                        vm = vm,
                        track = track,
                        subtitle = subtitle,
                        active = isPlaying,
                        starred = trackStarred,
                        showDivider = idx < visibleTopTracks.lastIndex,
                        onClick = { vm.playTracks(topTracks, idx, 0L, autoplay = true) },
                        onMore = { menuTrack = track },
                    )
                }
                item { SpacerH(24.dp) }
            }

            // Albums horizontal carousel (only hide if empty when other sections have content)
            if (fullAlbums.isNotEmpty() || (topTracks.isEmpty() && appearsOn.isEmpty())) {
                item {
                    ArtistSectionTitle(
                        title = "Albums",
                        onClick =
                            if (fullAlbums.size > 2) ({ expandAlbums = !expandAlbums }) else null,
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    SpacerH(12.dp)
                    if (fullAlbums.isEmpty()) {
                        Text(
                            "No albums found for ${artist.name}.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = Color.White.copy(alpha = 0.7f),
                            modifier = Modifier.padding(horizontal = 20.dp),
                        )
                    } else if (expandAlbums) {
                        val gridCardWidth = (screenWidthDp - 52.dp) / 2
                        Column(
                            modifier = Modifier.padding(horizontal = 20.dp),
                            verticalArrangement = Arrangement.spacedBy(16.dp),
                        ) {
                            fullAlbums.chunked(2).forEach { pair ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    pair.forEach { album ->
                                        ArtistReleaseCard(
                                            vm = vm,
                                            album = album,
                                            subtitle =
                                                if (album.year > 0u) "${album.year}"
                                                else songsLabel(album.songCount.toInt()),
                                            cardSize = gridCardWidth,
                                            onClick = { vm.openAlbum(album) },
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                                }
                            }
                        }
                    } else {
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 20.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            items(fullAlbums, key = { "alb-${it.id}" }) { album ->
                                ArtistReleaseCard(
                                    vm = vm,
                                    album = album,
                                    subtitle =
                                        if (album.year > 0u) "${album.year}"
                                        else songsLabel(album.songCount.toInt()),
                                    cardSize = carouselCardWidth,
                                    onClick = { vm.openAlbum(album) },
                                )
                            }
                        }
                    }
                    SpacerH(26.dp)
                }
            }

            // Singles & EPs horizontal carousel
            if (singlesAndEps.isNotEmpty()) {
                item {
                    ArtistSectionTitle(
                        title = "Singles & EPs",
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    SpacerH(12.dp)
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(singlesAndEps, key = { "sg-${it.id}" }) { single ->
                            ArtistReleaseCard(
                                vm = vm,
                                album = single,
                                subtitle =
                                    if (single.year > 0u) "${single.year}"
                                    else songsLabel(single.songCount.toInt()),
                                cardSize = carouselCardWidth,
                                onClick = { vm.openAlbum(single) },
                            )
                        }
                    }
                    SpacerH(26.dp)
                }
            }

            // Appears On horizontal carousel
            if (appearsOn.isNotEmpty()) {
                item {
                    ArtistSectionTitle(
                        title = "Appears On",
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    SpacerH(12.dp)
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(appearsOn, key = { "app-${it.id}" }) { album ->
                            ArtistReleaseCard(
                                vm = vm,
                                album = album,
                                subtitle = album.artist.ifBlank { "${album.year}" },
                                cardSize = carouselCardWidth,
                                onClick = { vm.openAlbum(album) },
                            )
                        }
                    }
                    SpacerH(26.dp)
                }
            }

            // Similar Artists circular portrait carousel
            item {
                ArtistSectionTitle(
                    title = "Similar Artists",
                    modifier = Modifier.padding(horizontal = 20.dp),
                )
                SpacerH(14.dp)
                if (similar.isEmpty()) {
                    Text(
                        "No similar artists available yet.",
                        style = MaterialTheme.typography.labelMedium,
                        color = Color.White.copy(alpha = 0.65f),
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                } else {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        items(similar, key = { "sim-${it.id.ifBlank { it.name }}" }) { other ->
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                                modifier =
                                    Modifier.width(104.dp).clickable {
                                        vm.openArtist(other.id, other.name, other.coverArt)
                                    },
                            ) {
                                CoverArt(
                                    vm = vm,
                                    coverId = other.coverArt,
                                    title = other.name,
                                    size = 104.dp,
                                    cornerRadius = MuscxRadius.Pill,
                                )
                                Text(
                                    text = other.name,
                                    style =
                                        MaterialTheme.typography.labelMedium.copy(
                                            fontSize = 13.sp,
                                            fontWeight = FontWeight.Medium,
                                        ),
                                    color = Color.White,
                                    textAlign = TextAlign.Center,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
        }

        // Pinned translucent top bar: Back (left) + Share & More (right)
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            listOf(
                                heroBase.copy(alpha = (0.35f + collapse * 0.61f).coerceIn(0f, 0.96f)),
                                heroBase.copy(alpha = collapse * 0.68f),
                                Color.Transparent,
                            )
                        )
                    )
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
                Box(
                    modifier =
                        Modifier.size(40.dp)
                            .clip(CircleShape)
                            .background(Color(0x55000000))
                            .border(0.5.dp, Color(0x28FFFFFF), CircleShape)
                            .clickable { vm.navigateBack() },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_arrow_back),
                        contentDescription = "Back",
                        tint = Color.White,
                        modifier = Modifier.size(22.dp),
                    )
                }
                Text(
                    text = artist.name,
                    style = MaterialTheme.typography.titleSmall,
                    color = Color.White.copy(alpha = ((collapse - 0.35f) / 0.5f).coerceIn(0f, 1f)),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f).padding(horizontal = 12.dp),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (collapse > 0.55f) {
                        Box(
                            modifier =
                                Modifier.size(40.dp)
                                    .clip(CircleShape)
                                    .background(Color.White)
                                    .clickable(onClick = playArtistAction),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_play),
                                contentDescription = "Play ${artist.name}",
                                tint = Color(0xFF0A0A0A),
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                Box(
                    modifier =
                        Modifier.size(40.dp)
                            .clip(CircleShape)
                            .background(Color(0x55000000))
                            .border(0.5.dp, Color(0x28FFFFFF), CircleShape)
                            .clickable { vm.shareArtist(context, artist) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_share),
                        contentDescription = "Share artist",
                        tint = Color.White,
                        modifier = Modifier.size(19.dp),
                    )
                }
                Box(
                    modifier =
                        Modifier.size(40.dp)
                            .clip(CircleShape)
                            .background(Color(0x55000000))
                            .border(0.5.dp, Color(0x28FFFFFF), CircleShape)
                            .clickable { showOptionsSheet = true },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_more_vert),
                        contentDescription = "Artist options",
                        tint = Color.White,
                        modifier = Modifier.size(21.dp),
                    )
                }
            }
        }
    }

    menuTrack?.let { tr ->
        TrackOptionsSheet(
            vm = vm,
            ui = ui,
            track = tr,
            playlistId = null,
            playlistIndex = null,
            onDismiss = { menuTrack = null },
        )
    }

    if (showOptionsSheet) {
        ArtistOptionsSheet(
            artist = artist,
            coverArt = coverId,
            starred = starred,
            albumCount = allAlbums.size,
            vm = vm,
            onPlay = playArtistAction,
            onShuffle = {
                if (topTracks.isNotEmpty()) vm.playShuffled(topTracks)
                else if (latestRelease != null) vm.playAlbumNow(latestRelease, shuffle = true)
            },
            onToggleFavorite = { vm.toggleArtistFavorite(artist) },
            onShare = { vm.shareArtist(context, artist) },
            onInfo = { showInfoSheet = true },
            onDismiss = { showOptionsSheet = false },
        )
    }

    if (showInfoSheet) {
        ArtistInfoSheet(
            artist = artist,
            coverArt = coverId,
            genre = primaryGenre,
            biography = ui.artistBio,
            albumCount = allAlbums.size,
            trackCount = allAlbums.sumOf { it.songCount.toInt() }.coerceAtLeast(topTracks.size),
            vm = vm,
            onShare = { vm.shareArtist(context, artist) },
            onDismiss = { showInfoSheet = false },
        )
    }
}

@Composable
private fun ArtistSectionTitle(
    title: String,
    onClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier.then(
                if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            text = title,
            style =
                MaterialTheme.typography.headlineSmall.copy(
                    fontSize = 20.sp,
                    lineHeight = 26.sp,
                    fontWeight = FontWeight.Bold,
                ),
            color = Color.White,
        )
        Icon(
            painter = painterResource(R.drawable.ic_chevron_right),
            contentDescription = null,
            tint = Color.White.copy(alpha = 0.72f),
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun ArtistTopSongRow(
    vm: MuscxViewModel,
    track: FfiTrack,
    subtitle: String,
    active: Boolean,
    starred: Boolean,
    showDivider: Boolean,
    onClick: () -> Unit,
    onMore: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .clickable(onClick = onClick)
                    .padding(start = 6.dp, end = 6.dp, top = 7.dp, bottom = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Subtle slim left gutter star indicator for favorited songs
            Box(modifier = Modifier.width(14.dp), contentAlignment = Alignment.Center) {
                if (starred) {
                    Icon(
                        painter = painterResource(R.drawable.ic_star),
                        contentDescription = "Favorited",
                        tint = Color.White.copy(alpha = 0.85f),
                        modifier = Modifier.size(8.dp),
                    )
                }
            }
            CoverArt(
                vm = vm,
                coverId = track.coverArt,
                title = track.album,
                size = 48.dp,
                cornerRadius = 6.dp,
            )
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = track.title,
                    style =
                        MaterialTheme.typography.bodyLarge.copy(
                            fontSize = 15.sp,
                            lineHeight = 19.sp,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                        ),
                    color = if (active) MuscxColors.Tertiary else Color.White,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.labelMedium.copy(fontSize = 12.sp),
                    color = Color.White.copy(alpha = 0.65f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Box(
                modifier = Modifier.size(38.dp).clip(CircleShape).clickable(onClick = onMore),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_more_vert),
                    contentDescription = "Track options",
                    tint = Color.White.copy(alpha = 0.82f),
                    modifier = Modifier.size(19.dp),
                )
            }
        }
        if (showDivider) {
            Box(
                modifier =
                    Modifier.fillMaxWidth()
                        .padding(start = 80.dp, end = 20.dp)
                        .height(0.5.dp)
                        .background(Color(0x1EFFFFFF))
            )
        }
    }
}

@Composable
private fun ArtistReleaseCard(
    vm: MuscxViewModel,
    album: uniffi.muscx_ffi.FfiAlbum,
    subtitle: String,
    cardSize: androidx.compose.ui.unit.Dp,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.width(cardSize).clickable(onClick = onClick),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        CoverArt(
            vm = vm,
            coverId = album.coverArt,
            title = album.name,
            size = cardSize,
            cornerRadius = 10.dp,
            modifier = Modifier.fillMaxWidth(),
        )
        Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
            Text(
                text = album.name,
                style =
                    MaterialTheme.typography.labelLarge.copy(
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                    ),
                color = Color.White,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.labelMedium.copy(fontSize = 13.sp),
                color = Color.White.copy(alpha = 0.65f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ArtistOptionsSheet(
    artist: uniffi.muscx_ffi.FfiArtist,
    coverArt: String,
    starred: Boolean,
    albumCount: Int,
    vm: MuscxViewModel,
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    onToggleFavorite: () -> Unit,
    onShare: () -> Unit,
    onInfo: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Color(0xFF141414),
        contentColor = MuscxColors.OnSurface,
        dragHandle = null,
    ) {
        Column(modifier = Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 28.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                CoverArt(
                    vm = vm,
                    coverId = coverArt,
                    title = artist.name,
                    size = 56.dp,
                    cornerRadius = MuscxRadius.Pill,
                )
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        artist.name,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        if (albumCount == 1) "1 album" else "$albumCount albums",
                        style = MaterialTheme.typography.labelMedium,
                        color = MuscxColors.OnSurfaceVariant,
                    )
                }
            }
            SpacerH(10.dp)
            Box(
                modifier =
                    Modifier.fillMaxWidth()
                        .height(0.5.dp)
                        .background(MuscxColors.OutlineVariant.copy(alpha = 0.35f))
            )
            SpacerH(6.dp)
            SheetActionRow(R.drawable.ic_play, "Play") {
                onDismiss()
                onPlay()
            }
            SheetActionRow(R.drawable.ic_shuffle, "Shuffle") {
                onDismiss()
                onShuffle()
            }
            SheetActionRow(
                if (starred) R.drawable.ic_star else R.drawable.ic_star_outline,
                if (starred) "Remove favorite" else "Favorite",
            ) {
                onDismiss()
                onToggleFavorite()
            }
            SheetActionRow(R.drawable.ic_info, "About Artist") {
                onDismiss()
                onInfo()
            }
            SheetActionRow(R.drawable.ic_share, "Share Artist") {
                onDismiss()
                onShare()
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ArtistInfoSheet(
    artist: uniffi.muscx_ffi.FfiArtist,
    coverArt: String,
    genre: String?,
    biography: String,
    albumCount: Int,
    trackCount: Int,
    vm: MuscxViewModel,
    onShare: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Color(0xFF141414),
        contentColor = MuscxColors.OnSurface,
        dragHandle = null,
    ) {
        Column(
            modifier =
                Modifier.fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp, vertical = 24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                CoverArt(
                    vm = vm,
                    coverId = coverArt,
                    title = artist.name,
                    size = 64.dp,
                    cornerRadius = MuscxRadius.Pill,
                )
                Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Text(artist.name, style = MaterialTheme.typography.headlineSmall)
                    if (genre != null) {
                        Text(
                            genre,
                            style = MaterialTheme.typography.labelMedium,
                            color = MuscxColors.Tertiary,
                        )
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    if (albumCount == 1) "1 album" else "$albumCount albums",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
                Text("·", color = MuscxColors.OnSurfaceVariant)
                Text(
                    songsLabel(trackCount),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
            }
            if (biography.isNotBlank()) {
                Text(
                    text = biography,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MuscxColors.OnSurface.copy(alpha = 0.88f),
                    lineHeight = 22.sp,
                )
            }
            PillButton(
                text = "Copy Last.fm link",
                iconRes = R.drawable.ic_share,
                onClick = {
                    onDismiss()
                    onShare()
                },
                modifier = Modifier.fillMaxWidth(),
            )
            SpacerH(4.dp)
        }
    }
}

/** Full-screen Now Playing modeled after Stitch `now-playing.html`. */
@Composable
fun NowPlayingScreen(vm: MuscxViewModel, ui: PlayerUiState, connect: ConnectUiState) {
    val current = ui.currentTrack
    val ambient = safeHeroColor(current?.coverArt?.let { ui.coverColors[it] })
    val starred =
        current?.let { ui.trackFavoriteOverrides[it.id] ?: it.starred.isNotBlank() } ?: false
    val maxSeconds = (current?.duration?.toFloat() ?: 1f).coerceAtLeast(1f)
    val posSeconds = (ui.positionMs / 1000f).coerceIn(0f, maxSeconds)
    val remaining = (maxSeconds - posSeconds).toLong().coerceAtLeast(0L)
    val badge = qualityBadgeText(current)
    var showTrackMenu by remember { mutableStateOf(false) }
    var showSleepTimer by remember { mutableStateOf(false) }
    var showQualityInfo by remember { mutableStateOf(false) }
    val artworkMax = (LocalConfiguration.current.screenWidthDp - 56).coerceAtMost(360).dp

    Column(
        modifier =
            Modifier.fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        listOf(ambient, MuscxColors.SurfaceLow, MuscxColors.Background)
                    )
                )
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp),
    ) {
        if (current != null) {
            val artScale by
                animateFloatAsState(
                    targetValue = if (ui.playing) 1f else 0.82f,
                    animationSpec = spring(dampingRatio = 0.72f, stiffness = 320f),
                    label = "artworkScale",
                )
            val artElevation by
                animateDpAsState(
                    targetValue = if (ui.playing) 28.dp else 8.dp,
                    animationSpec = spring(dampingRatio = 0.78f, stiffness = 320f),
                    label = "artworkElevation",
                )
            // Top 61.8% zone: subtle grabber + artwork centered above the golden-ratio line
            Column(modifier = Modifier.weight(0.618f).fillMaxWidth()) {
                Box(
                    modifier =
                        Modifier.fillMaxWidth()
                            .clickable(onClick = { vm.navigateBack() })
                            .padding(top = 12.dp, bottom = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        modifier =
                            Modifier.width(38.dp)
                                .height(4.dp)
                                .clip(RoundedCornerShape(MuscxRadius.Pill))
                                .background(Color.White.copy(alpha = 0.28f))
                    )
                }
                Box(
                    modifier = Modifier.weight(1f).fillMaxWidth().padding(bottom = 12.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CoverArt(
                        vm = vm,
                        coverId = current.coverArt,
                        title = current.album,
                        size = artworkMax,
                        cornerRadius = MuscxRadius.Lg,
                        modifier =
                            Modifier.graphicsLayer {
                                    scaleX = artScale
                                    scaleY = artScale
                                }
                                .shadow(
                                    elevation = artElevation,
                                    shape = RoundedCornerShape(MuscxRadius.Lg),
                                    ambientColor = Color.Black.copy(alpha = 0.55f),
                                    spotColor = Color.Black.copy(alpha = 0.65f),
                                ),
                    )
                }
            }

            // Bottom 38.2% zone: starts strictly at 61.8% of the screen height
            Column(
                modifier = Modifier.weight(0.382f).fillMaxWidth().padding(bottom = 12.dp),
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Text(
                            current.title,
                            style =
                                MaterialTheme.typography.headlineSmall.copy(
                                    fontSize = 22.sp,
                                    lineHeight = 28.sp,
                                ),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.basicMarquee(iterations = Int.MAX_VALUE),
                        )
                        Text(
                            current.artist,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MuscxColors.OnSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier =
                                Modifier.clickable {
                                    val primary = current.artists.firstOrNull { it.name.isNotBlank() }
                                    vm.openArtist(
                                        primary?.id?.ifBlank { current.artistId }
                                            ?: current.artistId,
                                        primary?.name ?: current.artist,
                                        current.coverArt,
                                    )
                                },
                        )
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier =
                                Modifier.size(34.dp)
                                    .clip(CircleShape)
                                    .background(Color.White.copy(alpha = 0.14f))
                                    .clickable { vm.toggleTrackFavorite(current) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter =
                                    painterResource(
                                        if (starred) R.drawable.ic_star else R.drawable.ic_star_outline
                                    ),
                                contentDescription =
                                    if (starred) "Remove from favorites" else "Add to favorites",
                                tint = Color.White,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        Box(
                            modifier =
                                Modifier.size(34.dp)
                                    .clip(CircleShape)
                                    .background(Color.White.copy(alpha = 0.14f))
                                    .clickable { showTrackMenu = true },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_more_vert),
                                contentDescription = "Track options",
                                tint = Color.White,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }

                // Timeline with thick Material 3 Slider and Apple Music-style Lossless pill
                Column {
                    Slider(
                        value = posSeconds,
                        onValueChange = { vm.seekTo((it * 1000f).toLong()) },
                        valueRange = 0f..maxSeconds,
                        modifier =
                            Modifier.semantics {
                                stateDescription =
                                    "${formatDuration(posSeconds.toLong())} of ${formatDuration(maxSeconds.toLong())}"
                            },
                        colors =
                            SliderDefaults.colors(
                                thumbColor = MuscxColors.PrimaryContainer,
                                activeTrackColor = MuscxColors.PrimaryContainer,
                                inactiveTrackColor = Color(0x33FFFFFF),
                            ),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            formatDuration(posSeconds.toLong()),
                            style =
                                MaterialTheme.typography.labelMedium.copy(
                                    fontFamily = FontFamily.Monospace
                                ),
                        )
                        if (badge != null) {
                            val isLossless =
                                current.suffix.lowercase() in
                                    listOf("flac", "alac", "wav", "aiff")
                            Row(
                                modifier =
                                    Modifier.clip(RoundedCornerShape(6.dp))
                                        .background(Color.White.copy(alpha = 0.12f))
                                        .clickable { showQualityInfo = true }
                                        .padding(horizontal = 8.dp, vertical = 3.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                            ) {
                                if (isLossless) {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_lossless),
                                        contentDescription = null,
                                        tint = Color.White.copy(alpha = 0.9f),
                                        modifier = Modifier.size(13.dp),
                                    )
                                }
                                Text(
                                    text = if (isLossless) "Lossless" else badge,
                                    style =
                                        MaterialTheme.typography.labelSmall.copy(
                                            fontSize = 11.sp,
                                            lineHeight = 14.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            color = Color.White.copy(alpha = 0.9f),
                                        ),
                                )
                            }
                        }
                        Text(
                            "-${formatDuration(remaining)}",
                            style =
                                MaterialTheme.typography.labelMedium.copy(
                                    fontFamily = FontFamily.Monospace
                                ),
                        )
                    }
                }

                // Transport row: Shuffle / Prev / Big Play-Pause / Next / Repeat with 48dp hit targets
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier =
                            Modifier.size(48.dp)
                                .clip(CircleShape)
                                .semantics {
                                    stateDescription = if (ui.shuffle) "Shuffle on" else "Shuffle off"
                                }
                                .clickable { vm.toggleShuffle() },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_shuffle),
                            contentDescription = "Shuffle",
                            tint =
                                if (ui.shuffle) MuscxColors.Primary else MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                    CircleIconButton(
                        iconRes = R.drawable.ic_skip_previous,
                        contentDescription = "Previous track",
                        onClick = { vm.previousTrack() },
                        outlined = false,
                        size = 52.dp,
                        iconSize = 28.dp,
                    )
                    Box(
                        modifier =
                            Modifier.size(68.dp)
                                .clip(CircleShape)
                                .background(MuscxColors.PrimaryContainer)
                                .clickable { vm.togglePlay() },
                        contentAlignment = Alignment.Center,
                    ) {
                        AnimatedContent(
                            targetState = ui.playing,
                            transitionSpec = {
                                (fadeIn(tween(150)) + scaleIn(initialScale = 0.72f, animationSpec = spring(dampingRatio = 0.75f, stiffness = Spring.StiffnessMediumLow)))
                                    .togetherWith(fadeOut(tween(120)) + scaleOut(targetScale = 0.72f))
                            },
                            label = "playPauseIcon",
                        ) { isPlaying ->
                            Icon(
                                painter =
                                    painterResource(
                                        if (isPlaying) R.drawable.ic_pause else R.drawable.ic_play
                                    ),
                                contentDescription = if (isPlaying) "Pause" else "Play",
                                tint = MuscxColors.OnPrimaryContainer,
                                modifier = Modifier.size(32.dp),
                            )
                        }
                    }
                    CircleIconButton(
                        iconRes = R.drawable.ic_skip_next,
                        contentDescription = "Next track",
                        onClick = { vm.nextTrack() },
                        outlined = false,
                        size = 52.dp,
                        iconSize = 28.dp,
                    )
                    Box(
                        modifier =
                            Modifier.size(48.dp)
                                .clip(CircleShape)
                                .semantics {
                                    stateDescription = "Repeat ${ui.repeat}"
                                }
                                .clickable { vm.cycleRepeat() },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_repeat),
                            contentDescription = "Repeat mode",
                            tint =
                                if (ui.repeat != "off") MuscxColors.Primary
                                else MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                }

                // Bottom action strip: Lyrics / Devices / Timer / Queue with >= 48dp touch targets
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 6.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier =
                            Modifier.minimumInteractiveComponentSize()
                                .clickable {
                                    vm.loadLyricsForCurrent()
                                    vm.openOverlay(AppTab.Lyrics)
                                }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_lyrics),
                            contentDescription = "Lyrics",
                            tint = MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(22.dp),
                        )
                        Text("Lyrics", style = MaterialTheme.typography.labelSmall)
                    }
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier =
                            Modifier.minimumInteractiveComponentSize()
                                .clickable { vm.openDevicesSheet() }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_cast),
                            contentDescription = "Devices",
                            tint =
                                if (connect.connected && connect.devices.isNotEmpty())
                                    MuscxColors.Tertiary
                                else MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(22.dp),
                        )
                        Text("Devices", style = MaterialTheme.typography.labelSmall)
                    }
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier =
                            Modifier.minimumInteractiveComponentSize()
                                .clickable { showSleepTimer = true }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_timer),
                            contentDescription =
                                ui.sleepTimerLabel?.let { "Sleep timer: $it" } ?: "Sleep timer",
                            tint =
                                if (ui.sleepTimerLabel != null) MuscxColors.Tertiary
                                else MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(22.dp),
                        )
                        Text(
                            ui.sleepTimerLabel ?: "Timer",
                            style = MaterialTheme.typography.labelSmall,
                            color =
                                if (ui.sleepTimerLabel != null) MuscxColors.Tertiary
                                else MuscxColors.OnSurfaceVariant,
                        )
                    }
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier =
                            Modifier.minimumInteractiveComponentSize()
                                .clickable { vm.openOverlay(AppTab.Queue) }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_queue_music),
                            contentDescription = "Queue",
                            tint = MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(22.dp),
                        )
                        Text("Queue", style = MaterialTheme.typography.labelSmall)
                    }
                }
            }
        } else {
            Box(
                modifier =
                    Modifier.fillMaxWidth()
                        .clickable(onClick = { vm.navigateBack() })
                        .padding(top = 12.dp, bottom = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier =
                        Modifier.width(38.dp)
                            .height(4.dp)
                            .clip(RoundedCornerShape(MuscxRadius.Pill))
                            .background(Color.White.copy(alpha = 0.28f))
                )
            }
            Box(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                Text("Nothing playing yet", color = MuscxColors.OnSurfaceVariant)
            }
        }
    }

    if (showTrackMenu && current != null) {
        TrackOptionsSheet(
            vm = vm,
            ui = ui,
            track = current,
            playlistId = null,
            playlistIndex = null,
            showSleepTimer = true,
            onOpenSleepTimer = { showSleepTimer = true },
            onDismiss = { showTrackMenu = false },
        )
    }

    if (showSleepTimer) {
        SleepTimerSheet(
            activeLabel = ui.sleepTimerLabel,
            onSelectMinutes = {
                vm.setSleepTimerMinutes(it)
                showSleepTimer = false
            },
            onEndOfTrack = {
                vm.setSleepTimerEndOfTrack()
                showSleepTimer = false
            },
            onCancel = {
                vm.cancelSleepTimer()
                showSleepTimer = false
            },
            onDismiss = { showSleepTimer = false },
        )
    }

    if (showQualityInfo && current != null) {
        AlertDialog(
            onDismissRequest = { showQualityInfo = false },
            containerColor = MuscxColors.SurfaceContainerHigh,
            title = { Text("Audio quality") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val sr =
                        if (current.samplingRate > 0u) "${current.samplingRate / 1000u} kHz"
                        else ""
                    val bd = if (current.bitDepth > 0u) "${current.bitDepth}-bit" else ""
                    val br = if (current.bitRate > 0u) "${current.bitRate} kbps" else ""
                    val source =
                        listOf(current.suffix.uppercase(), bd, sr, br)
                            .filter { it.isNotBlank() }
                            .joinToString(" · ")
                    Text("Source file: ${source.ifBlank { "Unknown" }}")
                    Text("Wi-Fi setting: ${ui.wifiQuality.label}")
                    Text("Mobile data setting: ${ui.cellularQuality.label}")
                    Text(
                        if (current.id in ui.downloadedIds) "Playing from your offline download."
                        else "Delivered quality follows your streaming settings.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MuscxColors.OnSurfaceVariant,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { showQualityInfo = false }) {
                    Text("Done", color = MuscxColors.Tertiary)
                }
            },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SleepTimerSheet(
    activeLabel: String?,
    onSelectMinutes: (Int) -> Unit,
    onEndOfTrack: () -> Unit,
    onCancel: () -> Unit,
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
            modifier = Modifier.fillMaxWidth().padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                "Sleep timer",
                style = MaterialTheme.typography.headlineSmall,
                modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
            )
            listOf(15, 30, 45, 60).forEach { mins ->
                SheetActionRow(R.drawable.ic_timer, "$mins minutes") { onSelectMinutes(mins) }
            }
            SheetActionRow(R.drawable.ic_music_note, "End of current track") { onEndOfTrack() }
            if (activeLabel != null) {
                SheetDivider()
                SheetActionRow(R.drawable.ic_close, "Turn off timer ($activeLabel)", tint = MuscxColors.Error) {
                    onCancel()
                }
            }
        }
    }
}

@Composable
fun LyricsScreen(vm: MuscxViewModel, ui: PlayerUiState) {
    val current = ui.currentTrack
    val ambient = safeHeroColor(current?.coverArt?.let { ui.coverColors[it] })
    LaunchedEffect(current?.id) {
        vm.loadLyricsForCurrent()
    }
    val sheet = ui.currentLyrics.firstOrNull()
    val lines = sheet?.line.orEmpty()
    val activeIdx =
        remember(ui.positionMs, lines, sheet?.synced) {
            if (sheet?.synced != true) {
                -1
            } else {
                lines.indexOfLast { (it.start ?: ULong.MAX_VALUE) <= ui.positionMs.toULong() }
            }
        }

    Column(
        modifier =
            Modifier.fillMaxSize()
                .background(Brush.verticalGradient(listOf(ambient, MuscxColors.Background)))
                .statusBarsPadding()
                .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            CircleIconButton(
                iconRes = R.drawable.ic_expand_more,
                contentDescription = "Back",
                onClick = { vm.openOverlay(AppTab.NowPlaying) },
                outlined = false,
            )
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.weight(1f),
            ) {
                Text(
                    current?.title ?: "Lyrics",
                    style = MaterialTheme.typography.labelLarge,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    current?.artist.orEmpty(),
                    style = MaterialTheme.typography.labelSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (sheet?.synced == true) {
                Text(
                    "Synced",
                    style = MaterialTheme.typography.labelSmall,
                    color = MuscxColors.Tertiary,
                    modifier =
                        Modifier.clip(RoundedCornerShape(MuscxRadius.Pill))
                            .background(Color(0x2655DCBC))
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                )
            } else {
                Spacer(Modifier.width(40.dp))
            }
        }

        if (ui.lyricsBusy) {
            Box(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                Text("Loading lyrics…", color = MuscxColors.OnSurfaceVariant)
            }
        } else if (lines.isEmpty()) {
            Box(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                Text("No lyrics available for this track.", color = MuscxColors.OnSurfaceVariant)
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(18.dp),
                contentPadding = PaddingValues(vertical = 12.dp),
            ) {
                itemsIndexed(lines) { index, line ->
                    val isActive = index == activeIdx || sheet?.synced != true
                    Text(
                        text = line.value.ifBlank { "♪" },
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight =
                            if (index == activeIdx) FontWeight.ExtraBold else FontWeight.Bold,
                        color =
                            if (isActive) MuscxColors.OnSurface
                            else MuscxColors.OnSurfaceVariant.copy(alpha = 0.42f),
                        modifier =
                            Modifier.fillMaxWidth().clickable(enabled = line.start != null) {
                                line.start?.let { vm.seekTo(it.toLong()) }
                            },
                    )
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CircleIconButton(
                iconRes = R.drawable.ic_skip_previous,
                contentDescription = "Previous",
                onClick = { vm.previousTrack() },
                outlined = false,
                size = 48.dp,
            )
            Box(
                modifier =
                    Modifier.size(58.dp)
                        .clip(CircleShape)
                        .background(MuscxColors.PrimaryContainer)
                        .clickable { vm.togglePlay() },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter =
                        painterResource(
                            if (ui.playing) R.drawable.ic_pause else R.drawable.ic_play
                        ),
                    contentDescription = null,
                    tint = MuscxColors.OnPrimaryContainer,
                    modifier = Modifier.size(28.dp),
                )
            }
            CircleIconButton(
                iconRes = R.drawable.ic_skip_next,
                contentDescription = "Next",
                onClick = { vm.nextTrack() },
                outlined = false,
                size = 48.dp,
            )
        }
    }
}

/** Dedicated Queue view showing Now Playing separately from upcoming tracks. */
@Composable
fun QueueScreen(vm: MuscxViewModel, ui: PlayerUiState, connect: ConnectUiState) {
    val current = ui.currentTrack
    val currentIdx = ui.currentIndex ?: -1
    val upcoming =
        remember(ui.queue, currentIdx) {
            if (currentIdx in ui.queue.indices) {
                ui.queue.mapIndexed { idx, track -> idx to track }.drop(currentIdx + 1)
            } else {
                ui.queue.mapIndexed { idx, track -> idx to track }
            }
        }
    val upcomingSecs = upcoming.sumOf { it.second.duration.toLong() }
    var confirmClear by remember { mutableStateOf(false) }
    var menuOpen by remember { mutableStateOf(false) }

    Column(
        modifier =
            Modifier.fillMaxSize()
                .background(MuscxColors.Background)
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            CircleIconButton(
                iconRes = R.drawable.ic_expand_more,
                contentDescription = "Close queue",
                onClick = { vm.navigateBack() },
                outlined = false,
            )
            Text("Queue", style = MaterialTheme.typography.titleMedium)
            Box {
                CircleIconButton(
                    iconRes = R.drawable.ic_more_vert,
                    contentDescription = "Queue options",
                    onClick = { menuOpen = true },
                    outlined = false,
                    size = 48.dp,
                )
                DropdownMenu(
                    expanded = menuOpen,
                    onDismissRequest = { menuOpen = false },
                    modifier = Modifier.background(MuscxColors.SurfaceContainerHigh),
                ) {
                    DropdownMenuItem(
                        text = { Text("Save queue to server", color = MuscxColors.OnSurface) },
                        onClick = {
                            menuOpen = false
                            vm.saveRemoteQueue()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Restore server queue", color = MuscxColors.OnSurface) },
                        onClick = {
                            menuOpen = false
                            vm.loadRemoteQueue()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Devices", color = MuscxColors.OnSurface) },
                        onClick = {
                            menuOpen = false
                            vm.openDevicesSheet()
                        },
                    )
                    if (ui.queue.isNotEmpty()) {
                        DropdownMenuItem(
                            text = { Text("Clear queue", color = MuscxColors.Error) },
                            onClick = {
                                menuOpen = false
                                confirmClear = true
                            },
                        )
                    }
                }
            }
        }

        if (current != null) {
            Text(
                "Now playing",
                style = MaterialTheme.typography.labelLarge,
                color = MuscxColors.OnSurfaceVariant,
            )
            Row(
                modifier =
                    Modifier.fillMaxWidth()
                        .clip(RoundedCornerShape(MuscxRadius.Md))
                        .background(MuscxColors.SurfaceContainerHigh)
                        .clickable { vm.openOverlay(AppTab.NowPlaying) }
                        .padding(start = 12.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CoverArt(
                    vm = vm,
                    coverId = current.coverArt,
                    title = current.album,
                    size = 48.dp,
                    cornerRadius = MuscxRadius.Art,
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        current.title,
                        style = MaterialTheme.typography.labelLarge,
                        color = MuscxColors.Tertiary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        "${current.artist} · ${current.album}",
                        style = MaterialTheme.typography.labelSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                CircleIconButton(
                    iconRes = if (ui.playing) R.drawable.ic_pause else R.drawable.ic_play,
                    contentDescription = if (ui.playing) "Pause ${current.title}" else "Play ${current.title}",
                    onClick = { vm.togglePlay() },
                    outlined = false,
                    size = 48.dp,
                    iconSize = 24.dp,
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "Up next · ${songsLabel(upcoming.size)}",
                style = MaterialTheme.typography.labelLarge,
            )
            Text(
                formatDuration(upcomingSecs),
                style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
            )
        }

        if (upcoming.isEmpty()) {
            Column(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    if (current == null) "Your queue is empty." else "No more tracks queued.",
                    color = MuscxColors.OnSurface,
                )
                SpacerH(6.dp)
                Text(
                    "Use Play next to insert right after this song, or Add to end of queue.",
                    style = MaterialTheme.typography.labelSmall,
                    color = MuscxColors.OnSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                contentPadding = PaddingValues(bottom = 24.dp),
            ) {
                itemsIndexed(upcoming, key = { _, (idx, tr) -> "up-$idx-${tr.id}" }) { upPos, (index, track) ->
                    Row(
                        modifier =
                            Modifier.fillMaxWidth()
                                .clip(RoundedCornerShape(MuscxRadius.Md))
                                .clickable { vm.playTracks(ui.queue, index, 0L, autoplay = true) }
                                .padding(start = 10.dp, end = 2.dp, top = 6.dp, bottom = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        CoverArt(
                            vm = vm,
                            coverId = track.coverArt,
                            title = track.album,
                            size = 44.dp,
                            cornerRadius = 6.dp,
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                track.title,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                track.artist,
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        if (upPos > 0) {
                            Box(
                                modifier =
                                    Modifier.size(40.dp)
                                        .clip(CircleShape)
                                        .clickable { vm.moveQueueItem(index, index - 1) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_arrow_up),
                                    contentDescription = "Move ${track.title} up",
                                    tint = MuscxColors.OnSurfaceVariant,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                        if (upPos < upcoming.lastIndex) {
                            Box(
                                modifier =
                                    Modifier.size(40.dp)
                                        .clip(CircleShape)
                                        .clickable { vm.moveQueueItem(index, index + 1) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_arrow_down),
                                    contentDescription = "Move ${track.title} down",
                                    tint = MuscxColors.OnSurfaceVariant,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                        Box(
                            modifier =
                                Modifier.size(44.dp)
                                    .clip(CircleShape)
                                    .clickable { vm.removeFromQueue(index) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_close),
                                contentDescription = "Remove ${track.title} from queue",
                                tint = MuscxColors.OnSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
            }
        }
    }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            containerColor = MuscxColors.SurfaceContainerHigh,
            title = { Text("Clear queue?") },
            text = { Text("Remove all ${songsLabel(ui.queue.size)} from your current queue? You can undo right after.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmClear = false
                        vm.clearQueue()
                    }
                ) {
                    Text("Clear", color = MuscxColors.Error)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
fun ConnectScreen(vm: MuscxViewModel, ui: PlayerUiState, connect: ConnectUiState) {
    var name by remember { mutableStateOf("My music") }
    var address by remember { mutableStateOf("") }
    var username by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    var apiKey by remember { mutableStateOf(false) }

    Column(
        modifier =
            Modifier.fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            CircleIconButton(
                iconRes = R.drawable.ic_arrow_back,
                contentDescription = "Back",
                onClick = { vm.navigateBack() },
            )
            Text("Connect a server", style = MaterialTheme.typography.headlineMedium)
        }

        Text(
            "Server & account",
            style = MaterialTheme.typography.labelLarge,
            color = MuscxColors.OnSurfaceVariant,
        )
        Column(
            modifier =
                Modifier.fillMaxWidth()
                    .clip(RoundedCornerShape(MuscxRadius.Lg))
                    .background(MuscxColors.SurfaceContainer)
                    .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (ui.serverName != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            ui.serverUsername ?: ui.serverName,
                            style = MaterialTheme.typography.titleMedium,
                        )
                        Text(
                            ui.serverAddress.orEmpty(),
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                    Text(
                        "Connected",
                        style = MaterialTheme.typography.labelSmall,
                        color = MuscxColors.Tertiary,
                        modifier =
                            Modifier.clip(RoundedCornerShape(MuscxRadius.Pill))
                                .background(Color(0x2655DCBC))
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                    )
                }
                Text(
                    "Credentials encrypted with Android Keystore",
                    style = MaterialTheme.typography.labelSmall,
                )
                OutlinedButton(onClick = { vm.signOut() }) { Text("Sign out") }
            } else {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text("Name") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = address,
                    onValueChange = { address = it },
                    label = { Text("Server URL") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        "Use API key",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MuscxColors.OnSurfaceVariant,
                    )
                    Switch(checked = apiKey, onCheckedChange = { apiKey = it })
                }
                if (!apiKey) {
                    OutlinedTextField(
                        value = username,
                        onValueChange = { username = it },
                        label = { Text("Username") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                OutlinedTextField(
                    value = secret,
                    onValueChange = { secret = it },
                    label = { Text(if (apiKey) "API key" else "Password") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        enabled = !ui.busy,
                        onClick = {
                            vm.connectServer(
                                name,
                                address,
                                username,
                                secret,
                                apiKey,
                                testOnly = true,
                            )
                        },
                    ) {
                        Text("Test")
                    }
                    Button(
                        enabled = !ui.busy,
                        colors =
                            ButtonDefaults.buttonColors(
                                containerColor = MuscxColors.PrimaryContainer,
                                contentColor = MuscxColors.OnPrimaryContainer,
                            ),
                        onClick = {
                            vm.connectServer(
                                name,
                                address,
                                username,
                                secret,
                                apiKey,
                                testOnly = false,
                            )
                        },
                    ) {
                        Text("Connect")
                    }
                }
            }
        }

        Text(
            "Playback devices",
            style = MaterialTheme.typography.labelLarge,
            color = MuscxColors.OnSurfaceVariant,
        )
        Column(
            modifier =
                Modifier.fillMaxWidth()
                    .clip(RoundedCornerShape(MuscxRadius.Lg))
                    .background(MuscxColors.SurfaceContainer)
                    .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                if (connect.connected) "Connected · ${connect.devices.size} other device(s)"
                else "Not connected to handoff",
                style = MaterialTheme.typography.labelMedium,
                color =
                    if (connect.connected) MuscxColors.Tertiary else MuscxColors.OnSurfaceVariant,
            )
            PillButton(
                text = "Open Devices picker",
                iconRes = R.drawable.ic_cast,
                onClick = { vm.openDevicesSheet() },
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                "Configure the relay server under Settings → Advanced.",
                style = MaterialTheme.typography.labelSmall,
                color = MuscxColors.OnSurfaceVariant,
            )
        }

        Text(
            "About",
            style = MaterialTheme.typography.labelLarge,
            color = MuscxColors.OnSurfaceVariant,
        )
        Column(
            modifier =
                Modifier.fillMaxWidth()
                    .clip(RoundedCornerShape(MuscxRadius.Lg))
                    .background(MuscxColors.SurfaceContainer)
                    .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text("Muscx", style = MaterialTheme.typography.titleMedium)
            Text("Your music, in its original form.", style = MaterialTheme.typography.labelMedium)
        }
        SpacerH(12.dp)
    }
}

/** Dedicated Spotify Connect–style playback device picker sheet. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DevicesSheet(
    vm: MuscxViewModel,
    ui: PlayerUiState,
    connect: ConnectUiState,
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
            modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text("Devices", style = MaterialTheme.typography.headlineSmall)
                Text(
                    if (connect.connected) "Connected" else "Other devices unavailable",
                    style = MaterialTheme.typography.labelSmall,
                    color = if (connect.connected) MuscxColors.Tertiary else MuscxColors.OnSurfaceVariant,
                )
            }

            Row(
                modifier =
                    Modifier.fillMaxWidth()
                        .clip(RoundedCornerShape(MuscxRadius.Md))
                        .background(MuscxColors.SurfaceContainerHigh)
                        .padding(14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_cast),
                    contentDescription = null,
                    tint = MuscxColors.Tertiary,
                    modifier = Modifier.size(22.dp),
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text("This phone", style = MaterialTheme.typography.labelLarge)
                    Text(
                        if (ui.playing) "Playing on this phone" else "Ready on this phone",
                        style = MaterialTheme.typography.labelSmall,
                        color = MuscxColors.Tertiary,
                    )
                }
            }

            if (connect.connected && connect.devices.isNotEmpty()) {
                Text(
                    "Switch playback to",
                    style = MaterialTheme.typography.labelMedium,
                    color = MuscxColors.OnSurfaceVariant,
                )
                connect.devices.forEach { device ->
                    Row(
                        modifier =
                            Modifier.fillMaxWidth()
                                .clip(RoundedCornerShape(MuscxRadius.Md))
                                .background(MuscxColors.SurfaceContainer)
                                .clickable {
                                    onDismiss()
                                    vm.handoffTo(device.deviceId, device.name)
                                }
                                .padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_swap_horiz),
                            contentDescription = null,
                            tint = MuscxColors.OnSurface,
                            modifier = Modifier.size(20.dp),
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(device.name, style = MaterialTheme.typography.labelLarge)
                            Text(
                                device.platform.name.lowercase().replaceFirstChar { it.uppercase() },
                                style = MaterialTheme.typography.labelSmall,
                            )
                        }
                        Icon(
                            painter = painterResource(R.drawable.ic_chevron_right),
                            contentDescription = null,
                            tint = MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            } else {
                Column(
                    modifier =
                        Modifier.fillMaxWidth()
                            .clip(RoundedCornerShape(MuscxRadius.Md))
                            .background(MuscxColors.SurfaceContainer)
                            .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        if (connect.connected) "No other devices found"
                        else "Other devices unavailable",
                        style = MaterialTheme.typography.labelLarge,
                    )
                    Text(
                        if (connect.connected)
                            "Open muscx on another device signed into the same room to move playback seamlessly."
                        else
                            "Your phone can still play music offline or from your server. Set up cross-device handoff in Settings to transfer playback.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MuscxColors.OnSurfaceVariant,
                    )
                    if (!connect.connected) {
                        SpacerH(4.dp)
                        PillButton(
                            text = "Retry connection",
                            primary = true,
                            onClick = { vm.connectBridge.connect(ui.relayUrl) },
                        )
                    }
                }
            }

            TextButton(
                onClick = {
                    onDismiss()
                    vm.openOverlay(AppTab.Settings)
                },
                modifier = Modifier.align(Alignment.End),
            ) {
                Text("Handoff settings", color = MuscxColors.OnSurfaceVariant)
            }
        }
    }
}

@Composable
private fun AlbumShelf(
    title: String,
    albums: List<uniffi.muscx_ffi.FfiAlbum>,
    vm: MuscxViewModel,
    width: androidx.compose.ui.unit.Dp,
) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        SectionHeader(title)
        LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(albums, key = { it.id }) { album ->
                AlbumRailCard(vm, album, { vm.openAlbum(album) }, width)
            }
        }
    }
}

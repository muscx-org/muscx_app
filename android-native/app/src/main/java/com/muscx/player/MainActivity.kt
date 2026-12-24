package com.muscx.player

import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import com.muscx.player.ui.ArtistDetailScreen
import com.muscx.player.ui.CollectionDetailScreen
import com.muscx.player.ui.ConnectScreen
import com.muscx.player.ui.DevicesSheet
import com.muscx.player.ui.FloatingPillNav
import com.muscx.player.ui.HomeScreen
import com.muscx.player.ui.LibraryCollectionScreen
import com.muscx.player.ui.LibraryScreen
import com.muscx.player.ui.LyricsScreen
import com.muscx.player.ui.MiniPlayerBar
import com.muscx.player.ui.MuscxColorScheme
import com.muscx.player.ui.MuscxColors
import com.muscx.player.ui.MuscxRadius
import com.muscx.player.ui.MuscxTypography
import com.muscx.player.ui.NowPlayingScreen
import com.muscx.player.ui.QueueScreen
import com.muscx.player.ui.SearchScreen
import com.muscx.player.ui.SettingsScreen
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    private lateinit var viewModel: MuscxViewModel

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
        )
        viewModel =
            ViewModelProvider(
                this,
                object : ViewModelProvider.Factory {
                    @Suppress("UNCHECKED_CAST")
                    override fun <T : ViewModel> create(modelClass: Class<T>): T =
                        MuscxViewModel(applicationContext) as T
                },
            )[MuscxViewModel::class.java]
        setContent {
            MaterialTheme(
                colorScheme = MuscxColorScheme,
                typography = MuscxTypography,
            ) {
                MuscxApp(viewModel)
            }
        }
    }

    override fun onStart() {
        super.onStart()
        viewModel.setVisible(true)
    }

    override fun onStop() {
        if (!isChangingConfigurations) {
            viewModel.saveLocalQueue()
            viewModel.setVisible(false)
        }
        super.onStop()
    }
}

@Composable
private fun MuscxApp(vm: MuscxViewModel) {
    val ui by vm.ui.collectAsState()
    val connect by vm.connectBridge.state.collectAsState()
    val snackbarHostState = remember { SnackbarHostState() }
    BackHandler(enabled = ui.tab != AppTab.Home) { vm.navigateBack() }
    // Shared SnackbarHost across every screen — errors stay visible with Dismiss/Retry actions.
    LaunchedEffect(ui.status, ui.error, ui.statusActionLabel, ui.statusActionId) {
        val message = ui.status
        if (message.isBlank()) return@LaunchedEffect
        val actionLabel = ui.statusActionLabel ?: if (ui.error) "Dismiss" else null
        val actionId = ui.statusActionId
        val result =
            snackbarHostState.showSnackbar(
                message = message,
                actionLabel = actionLabel,
                duration =
                    if (ui.error) SnackbarDuration.Indefinite
                    else if (actionId != null) SnackbarDuration.Long
                    else SnackbarDuration.Short,
            )
        if (result == SnackbarResult.ActionPerformed && actionId != null) {
            vm.runStatusAction(actionId)
        } else if (vm.ui.value.status == message) {
            vm.clearStatus()
        }
    }
    val showChrome =
        ui.tab !in
            listOf(AppTab.Queue, AppTab.Connect, AppTab.Settings, AppTab.NowPlaying, AppTab.Lyrics)
    val fullBleedTop =
        ui.tab in
            listOf(
                AppTab.AlbumDetail,
                AppTab.PlaylistDetail,
                AppTab.ArtistDetail,
                AppTab.NowPlaying,
                AppTab.Lyrics,
            )

    val homeScrollState = rememberScrollState()
    val searchListState = rememberLazyListState()
    val libraryGridState = rememberLazyGridState()

    // Hide the floating navigation pill only while scrolling down long content, and always
    // bring it back when changing tabs, clearing search/filters, or reaching empty screens.
    var navVisible by remember { mutableStateOf(true) }
    val searchEmpty = ui.tab == AppTab.Search && ui.searchQuery.isBlank()
    LaunchedEffect(ui.tab, ui.searchQuery, ui.searchFilter, ui.collectionQuery, ui.collectionKind) {
        navVisible = true
    }
    val scrollObserver = remember(searchEmpty) {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (!searchEmpty && available.y < -12f) {
                    navVisible = false
                } else if (available.y > 8f) {
                    navVisible = true
                }
                return Offset.Zero
            }
        }
    }
    val originTab =
        if (ui.tab in listOf(AppTab.Home, AppTab.Search, AppTab.Library)) ui.tab
        else ui.previousTab

    Surface(
        modifier = Modifier.fillMaxSize().background(MuscxColors.Background),
        color = MuscxColors.Background,
    ) {
        Box(modifier = Modifier.fillMaxSize().nestedScroll(scrollObserver)) {
            // Full-screen content flows underneath the floating mini-player and pill nav
            Column(
                modifier =
                    Modifier.fillMaxSize()
                        .then(if (fullBleedTop) Modifier else Modifier.statusBarsPadding())
            ) {
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    when (ui.tab) {
                        AppTab.Home -> HomeScreen(vm, ui, homeScrollState)
                        AppTab.Search -> SearchScreen(vm, ui, searchListState)
                        AppTab.Library -> LibraryScreen(vm, ui, libraryGridState)
                        AppTab.AlbumDetail -> CollectionDetailScreen(vm, ui, isPlaylist = false)
                        AppTab.PlaylistDetail -> CollectionDetailScreen(vm, ui, isPlaylist = true)
                        AppTab.ArtistDetail -> ArtistDetailScreen(vm, ui)
                        AppTab.NowPlaying -> NowPlayingScreen(vm, ui, connect)
                        AppTab.Lyrics -> LyricsScreen(vm, ui)
                        AppTab.Queue -> QueueScreen(vm, ui, connect)
                        AppTab.Connect -> ConnectScreen(vm, ui, connect)
                        AppTab.Settings -> SettingsScreen(vm, ui, connect)
                        AppTab.Collection -> LibraryCollectionScreen(vm, ui)
                    }
                }
            }

            // Floating mini-player and navigation pill sit directly over the continuous page
            // background (no solid black strip behind them).
            if (showChrome) {
                Column(
                    modifier =
                        Modifier.align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .navigationBarsPadding()
                            .padding(bottom = 4.dp)
                ) {
                    ui.currentTrack?.let { track ->
                        MiniPlayerBar(
                            vm = vm,
                            track = track,
                            playing = ui.playing,
                            positionMs = ui.positionMs,
                            onOpenQueue = { vm.openOverlay(AppTab.NowPlaying) },
                            onTogglePlay = { vm.togglePlay() },
                        )
                    }
                    AnimatedVisibility(
                        visible = navVisible || searchEmpty,
                        enter = fadeIn(tween(180)) + slideInVertically(tween(200)) { it },
                        exit = fadeOut(tween(150)) + slideOutVertically(tween(180)) { it },
                    ) {
                        FloatingPillNav(
                            activeTab = ui.tab,
                            originTab = originTab,
                            onSelect = { vm.setTab(it) },
                        )
                    }
                }
            }

            // Shared snackbar rendered on top of EVERY screen, including Now Playing & Details.
            SnackbarHost(
                hostState = snackbarHostState,
                modifier =
                    Modifier.align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(
                            start = 16.dp,
                            end = 16.dp,
                            bottom =
                                if (!showChrome) 24.dp
                                else if (ui.currentTrack != null && (navVisible || searchEmpty)) 164.dp
                                else if (ui.currentTrack != null) 88.dp
                                else 92.dp,
                        ),
            ) { data ->
                Snackbar(
                    snackbarData = data,
                    containerColor =
                        if (ui.error) androidx.compose.ui.graphics.Color(0xFF471B16)
                        else MuscxColors.SurfaceContainerHighest,
                    contentColor = MuscxColors.OnSurface,
                    actionColor =
                        if (ui.error) MuscxColors.Error else MuscxColors.Tertiary,
                )
            }

            if (ui.showDevicesSheet) {
                DevicesSheet(
                    vm = vm,
                    ui = ui,
                    connect = connect,
                    onDismiss = { vm.dismissDevicesSheet() },
                )
            }
        }
    }
}

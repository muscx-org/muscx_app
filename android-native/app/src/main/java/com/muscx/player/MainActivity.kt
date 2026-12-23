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
import androidx.compose.ui.draw.clip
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
    BackHandler(enabled = ui.tab != AppTab.Home) { vm.navigateBack() }
    LaunchedEffect(ui.status) {
        if (ui.status.isNotBlank()) {
            delay(if (ui.error) 7000 else 4000)
            if (vm.ui.value.status == ui.status) vm.clearStatus()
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

    // Hide the floating navigation pill when scrolling down; show again when scrolling up
    // or switching tabs. The floating mini-player remains visible at all times.
    var navVisible by remember { mutableStateOf(true) }
    LaunchedEffect(ui.tab) {
        navVisible = true
    }
    val scrollObserver = remember {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (available.y < -10f) {
                    navVisible = false
                } else if (available.y > 10f) {
                    navVisible = true
                }
                return Offset.Zero
            }
        }
    }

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
                if (ui.status.isNotBlank() && !fullBleedTop) {
                    Text(
                        text = ui.status,
                        style = MaterialTheme.typography.labelMedium,
                        color = if (ui.error) MuscxColors.Error else MuscxColors.OnSurfaceVariant,
                        modifier =
                            Modifier.fillMaxWidth()
                                .padding(horizontal = 20.dp, vertical = 6.dp)
                                .clip(RoundedCornerShape(MuscxRadius.Md))
                                .background(MuscxColors.SurfaceContainerHigh)
                                .clickable { vm.clearStatus() }
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }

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
                        visible = navVisible,
                        enter = fadeIn(tween(180)) + slideInVertically(tween(200)) { it },
                        exit = fadeOut(tween(150)) + slideOutVertically(tween(180)) { it },
                    ) {
                        FloatingPillNav(
                            activeTab = ui.tab,
                            onSelect = { vm.setTab(it) },
                        )
                    }
                }
            }
        }
    }
}

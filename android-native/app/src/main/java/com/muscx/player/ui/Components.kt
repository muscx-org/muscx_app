package com.muscx.player.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.muscx.player.AppTab
import com.muscx.player.MuscxViewModel
import com.muscx.player.R
import java.util.Calendar
import uniffi.muscx_ffi.FfiAlbum
import uniffi.muscx_ffi.FfiTrack

fun formatDuration(seconds: Long): String {
    val safe = seconds.coerceAtLeast(0L)
    return "%d:%02d".format(safe / 60, safe % 60)
}

fun greetingForNow(username: String?): String {
    val hour = Calendar.getInstance().get(Calendar.HOUR_OF_DAY)
    val base =
        when {
            hour < 12 -> "Good morning"
            hour < 18 -> "Good afternoon"
            else -> "Good evening"
        }
    return if (username.isNullOrBlank()) base else "$base, $username"
}

@Composable
fun CoverArt(
    vm: MuscxViewModel,
    coverId: String,
    title: String,
    size: Dp,
    cornerRadius: Dp = MuscxRadius.Art,
    modifier: Modifier = Modifier,
    imageAlignment: Alignment = Alignment.Center,
) {
    var bitmap by remember(coverId) { mutableStateOf<ImageBitmap?>(vm.cachedCover(coverId)) }
    LaunchedEffect(coverId) {
        if (coverId.isNotBlank() && bitmap == null) {
            bitmap = vm.loadCover(coverId)
        }
    }
    val tint =
        remember(coverId) {
            val hash = coverId.hashCode()
            val r = 0x26 + ((hash ushr 16) and 0x2F)
            val g = 0x22 + ((hash ushr 8) and 0x2A)
            val b = 0x28 + (hash and 0x35)
            Color(r, g, b)
        }
    Box(
        modifier =
            modifier
                .size(size)
                .clip(RoundedCornerShape(cornerRadius))
                .background(
                    Brush.linearGradient(listOf(tint, MuscxColors.SurfaceContainerHighest))
                ),
        contentAlignment = Alignment.Center,
    ) {
        val img = bitmap
        if (img != null) {
            Image(
                bitmap = img,
                contentDescription = title,
                contentScale = ContentScale.Crop,
                alignment = imageAlignment,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Icon(
                painter = painterResource(R.drawable.ic_music_note),
                contentDescription = title,
                tint = MuscxColors.OnSurfaceVariant,
                modifier = Modifier.size(size * 0.42f),
            )
        }
    }
}

@Composable
fun CircleIconButton(
    @DrawableRes iconRes: Int,
    contentDescription: String,
    onClick: () -> Unit,
    outlined: Boolean = true,
    size: Dp = 48.dp,
    iconSize: Dp = 24.dp,
) {
    Box(
        modifier =
            Modifier.minimumInteractiveComponentSize()
                .size(size)
                .clip(CircleShape)
                .background(Color.Transparent)
                .then(
                    if (outlined) {
                        Modifier.border(
                            1.dp,
                            MuscxColors.OnSurfaceVariant.copy(alpha = 0.45f),
                            CircleShape,
                        )
                    } else {
                        Modifier
                    }
                )
                .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(iconRes),
            contentDescription = contentDescription,
            tint = MuscxColors.OnSurface,
            modifier = Modifier.size(iconSize),
        )
    }
}

@Composable
fun QuickAlbumBanner(
    vm: MuscxViewModel,
    album: FfiAlbum,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .height(64.dp)
                .clip(RoundedCornerShape(MuscxRadius.Art))
                .background(MuscxColors.SurfaceContainer)
                .clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CoverArt(
            vm = vm,
            coverId = album.coverArt,
            title = album.name,
            size = 64.dp,
            cornerRadius = 0.dp,
        )
        Column(
            modifier = Modifier.weight(1f).padding(horizontal = 10.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                text = album.name,
                style = MaterialTheme.typography.labelLarge.copy(lineHeight = 16.sp),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = album.artist,
                style = MaterialTheme.typography.labelSmall,
                color = MuscxColors.OnSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
fun AlbumRailCard(
    vm: MuscxViewModel,
    album: FfiAlbum,
    onClick: () -> Unit,
    cardSize: Dp = 148.dp,
) {
    Column(
        modifier = Modifier.width(cardSize).clickable(onClick = onClick),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        CoverArt(
            vm = vm,
            coverId = album.coverArt,
            title = album.name,
            size = cardSize,
            cornerRadius = MuscxRadius.Art,
        )
        Text(
            text = album.name,
            style = MaterialTheme.typography.titleSmall.copy(lineHeight = 18.sp),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = album.artist,
            style = MaterialTheme.typography.labelMedium,
            color = MuscxColors.OnSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun TrackRow(
    vm: MuscxViewModel,
    track: FfiTrack,
    index: Int?,
    active: Boolean,
    showCover: Boolean,
    showNumber: Boolean = !showCover,
    onClick: () -> Unit,
    onMore: (() -> Unit)? = null,
) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .clickable(onClick = onClick)
                .padding(
                    start = 12.dp,
                    end = if (onMore != null) 4.dp else 12.dp,
                    top = 10.dp,
                    bottom = 10.dp,
                ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (showNumber && index != null) {
            Text(
                text = (index + 1).toString(),
                style = MaterialTheme.typography.labelMedium,
                color = if (active) MuscxColors.Tertiary else MuscxColors.OnSurfaceVariant,
                modifier = Modifier.width(22.dp),
            )
        }
        if (showCover) {
            CoverArt(
                vm = vm,
                coverId = track.coverArt,
                title = track.album,
                size = 44.dp,
                cornerRadius = 6.dp,
            )
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = track.title,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                color = if (active) MuscxColors.Tertiary else MuscxColors.OnSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = track.artist,
                style = MaterialTheme.typography.labelMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Text(
            text = formatDuration(track.duration.toLong()),
            style = MaterialTheme.typography.labelSmall,
        )
        if (onMore != null) {
            Box(
                modifier =
                    Modifier.size(48.dp)
                        .clip(CircleShape)
                        .clickable(role = Role.Button, onClick = onMore),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_more_vert),
                    contentDescription = "Options for ${track.title}",
                    tint = MuscxColors.OnSurfaceVariant,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

@Composable
fun MiniPlayerBar(
    vm: MuscxViewModel,
    track: FfiTrack,
    playing: Boolean,
    positionMs: Long,
    onOpenQueue: () -> Unit,
    onTogglePlay: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val progress =
        if (track.duration > 0u) (positionMs / (track.duration.toFloat() * 1000f)).coerceIn(0f, 1f)
        else 0f
    Column(
        modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp)
            .padding(bottom = 8.dp)
            .clip(RoundedCornerShape(22.dp))
            .background(MuscxColors.Background)
            .border(
                0.75.dp,
                Color.White.copy(alpha = 0.16f),
                RoundedCornerShape(22.dp),
            )
    ) {
        Row(
            Modifier.fillMaxWidth().padding(8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                Modifier.weight(1f).clickable(onClick = onOpenQueue),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CoverArt(vm, track.coverArt, track.album, 44.dp)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Text(
                        track.title,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        track.artist,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MuscxColors.OnSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            CircleIconButton(
                if (playing) R.drawable.ic_pause else R.drawable.ic_play,
                if (playing) "Pause" else "Play",
                onTogglePlay,
                outlined = false,
                size = 48.dp,
                iconSize = 28.dp,
            )
            CircleIconButton(
                R.drawable.ic_skip_next,
                "Next track",
                { vm.nextTrack() },
                outlined = false,
                size = 48.dp,
                iconSize = 24.dp,
            )
        }
        Box(
            Modifier.fillMaxWidth()
                .padding(horizontal = 8.dp)
                .padding(bottom = 4.dp)
                .height(2.dp)
                .background(MuscxColors.OnSurface.copy(alpha = 0.12f))
        ) {
            Box(Modifier.fillMaxWidth(progress).height(2.dp).background(MuscxColors.OnSurface))
        }
    }
}

/** Floating pill navigation bar with accurate origin tab highlighting and tab semantics. */
@Composable
fun FloatingPillNav(
    activeTab: AppTab,
    originTab: AppTab = activeTab,
    onSelect: (AppTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val selectedRoot =
        when (activeTab) {
            AppTab.Home,
            AppTab.Search,
            AppTab.Library -> activeTab
            else ->
                if (originTab in listOf(AppTab.Home, AppTab.Search, AppTab.Library)) originTab
                else AppTab.Library
        }
    Box(
        modifier = modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .widthIn(max = 420.dp)
                    .clip(RoundedCornerShape(MuscxRadius.Pill))
                    .background(MuscxColors.SurfaceContainerHigh)
                    .border(
                        0.5.dp,
                        MuscxColors.OutlineVariant.copy(alpha = 0.5f),
                        RoundedCornerShape(MuscxRadius.Pill),
                    )
                    .padding(6.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            listOf(
                    Triple(AppTab.Home, "Home", R.drawable.ic_home),
                    Triple(AppTab.Search, "Search", R.drawable.ic_search),
                    Triple(AppTab.Library, "Library", R.drawable.ic_library_music),
                )
                .forEach { (tab, label, iconRes) ->
                    val isSelected = selectedRoot == tab
                    Column(
                        modifier =
                            Modifier.weight(1f)
                                .height(56.dp)
                                .clip(RoundedCornerShape(MuscxRadius.Pill))
                                .background(
                                    if (isSelected) MuscxColors.PrimaryContainer
                                    else Color.Transparent
                                )
                                .semantics {
                                    selected = isSelected
                                    role = Role.Tab
                                }
                                .clickable { onSelect(tab) },
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Icon(
                            painter = painterResource(iconRes),
                            contentDescription = null,
                            tint =
                                if (isSelected) MuscxColors.OnPrimaryContainer
                                else MuscxColors.OnSurfaceVariant,
                            modifier = Modifier.size(24.dp),
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = label,
                            fontFamily = LatoFamily,
                            fontSize = 12.sp,
                            lineHeight = 20.sp,
                            fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                            color =
                                if (isSelected) MuscxColors.OnPrimaryContainer
                                else MuscxColors.OnSurfaceVariant,
                        )
                    }
                }
        }
    }
}

@Composable
fun SectionHeader(title: String, actionLabel: String? = null, onAction: (() -> Unit)? = null) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            title,
            style =
                MaterialTheme.typography.headlineSmall.copy(fontSize = 18.sp, lineHeight = 24.sp),
        )
        if (actionLabel != null && onAction != null) {
            Text(
                text = actionLabel,
                style = MaterialTheme.typography.labelMedium,
                color = MuscxColors.Primary,
                modifier =
                    Modifier.clip(RoundedCornerShape(MuscxRadius.Pill))
                        .clickable(onClick = onAction)
                        .padding(horizontal = 8.dp, vertical = 4.dp),
            )
        }
    }
}

@Composable
fun PillButton(
    text: String,
    primary: Boolean = false,
    @DrawableRes iconRes: Int? = null,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .height(40.dp)
                .clip(RoundedCornerShape(MuscxRadius.Pill))
                .background(if (primary) MuscxColors.PrimaryContainer else Color.Transparent)
                .then(
                    if (!primary) {
                        Modifier.border(
                            1.dp,
                            MuscxColors.OnSurfaceVariant.copy(alpha = 0.45f),
                            RoundedCornerShape(MuscxRadius.Pill),
                        )
                    } else {
                        Modifier
                    }
                )
                .clickable(onClick = onClick)
                .padding(horizontal = 18.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (iconRes != null) {
            Icon(
                painter = painterResource(iconRes),
                contentDescription = null,
                tint = if (primary) MuscxColors.OnPrimaryContainer else MuscxColors.OnSurface,
                modifier = Modifier.size(18.dp),
            )
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            color = if (primary) MuscxColors.OnPrimaryContainer else MuscxColors.OnSurface,
            maxLines = 1,
        )
    }
}

@Composable fun SpacerH(dp: Dp) = Spacer(Modifier.height(dp))

/**
 * Total bottom clearance so the final item of any scrollable list or carousel comfortably clears
 * the floating `MiniPlayerBar`, `FloatingPillNav`, and the system navigation/gesture bar.
 */
@Composable
fun bottomChromePadding(extra: Dp = 20.dp): Dp =
    176.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + extra

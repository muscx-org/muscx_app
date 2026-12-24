package com.muscx.player

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes as AndroidAudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlin.math.roundToLong

/**
 * Media3 [SimpleBasePlayer] backed by LGPL audio-only `libmpv` ([NativeMpv]).
 *
 * Implements the standard `Player` contract used by [MuscxPlaybackService], [MediaController],
 * lock-screen/Bluetooth controls, and Muscx Connect handoff.
 */
@UnstableApi
class MpvPlayer(private val context: Context) : SimpleBasePlayer(Looper.getMainLooper()) {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val audioManager = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager

    private val playlist = mutableListOf<MediaItem>()
    private val itemUids = mutableListOf<String>()
    private var nextUid: Long = 0L
    private var currentIndex: Int = 0
    private var playWhenReadyState: Boolean = false
    private var playbackState: Int = STATE_IDLE
    private var repeatModeState: Int = REPEAT_MODE_OFF
    private var shuffleEnabledState: Boolean = false
    private var volumeState: Float = 1.0f
    private var positionMs: Long = 0L
    private var durationMs: Long = C.TIME_UNSET
    private var isLoadingState: Boolean = false
    private var lastError: PlaybackException? = null
    private var suppressNextEndFile: Boolean = false
    private var released: Boolean = false
    private var audioFocusGranted: Boolean = false
    private var noisyReceiverRegistered: Boolean = false
    private var loadGeneration: Long = 0L
    private var mpvPlaylistPos: Long = -1L
    private var prefetchedNextIndex: Int? = null
    private var prefetchedNextUrl: String? = null
    private var bufferingState: Boolean = false
    private var loadedUrl: String? = null

    private val focusRequest: AudioFocusRequest =
        AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                AndroidAudioAttributes.Builder()
                    .setUsage(AndroidAudioAttributes.USAGE_MEDIA)
                    .setContentType(AndroidAudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
            )
            .setOnAudioFocusChangeListener { change ->
                mainHandler.post {
                    when (change) {
                        AudioManager.AUDIOFOCUS_LOSS,
                        AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                            audioFocusGranted = false
                            if (playWhenReadyState) {
                                playWhenReadyState = false
                                mpv.setPaused(true)
                                invalidateState()
                            }
                        }
                        AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                            mpv.setVolume((volumeState * 30.0).coerceIn(0.0, 100.0))
                        }
                        AudioManager.AUDIOFOCUS_GAIN -> {
                            audioFocusGranted = true
                            mpv.setVolume((volumeState * 100.0).coerceIn(0.0, 100.0))
                        }
                    }
                }
            }
            .build()

    private val noisyReceiver =
        object : BroadcastReceiver() {
            override fun onReceive(ctx: Context?, intent: Intent?) {
                if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                    if (playWhenReadyState) {
                        playWhenReadyState = false
                        mpv.setPaused(true)
                        invalidateState()
                    }
                }
            }
        }

    private val mpvListener =
        object : NativeMpv.Listener {
            override fun onStartFile() {
                mainHandler.post {
                    if (released) return@post
                    isLoadingState = true
                    playbackState = STATE_BUFFERING
                    lastError = null
                    invalidateState()
                }
            }

            override fun onFileLoaded() {
                mainHandler.post {
                    if (released) return@post
                    isLoadingState = false
                    bufferingState = false
                    playbackState = STATE_READY
                    val dur = mpv.getDurationSeconds()
                    if (dur.isFinite() && dur > 0.0) {
                        durationMs = (dur * 1000.0).roundToLong()
                    }
                    Log.i(TAG, "libmpv loaded track index=$currentIndex durationMs=$durationMs")
                    syncGaplessPrefetch()
                    invalidateState()
                }
            }

            override fun onEndFile(reason: Int, error: Int) {
                mainHandler.post {
                    if (released) return@post
                    if (suppressNextEndFile) {
                        suppressNextEndFile = false
                        return@post
                    }
                    when (reason) {
                        NativeMpv.END_REASON_EOF -> {
                            // If a gapless next track was appended into mpv, playlist-pos advances
                            // automatically; only manually advance when no next entry was queued.
                            if (prefetchedNextIndex == null) {
                                handleTrackCompleted()
                            }
                        }
                        NativeMpv.END_REASON_ERROR -> {
                            val msg = "libmpv error ($error): ${mpv.errorString(error)}"
                            Log.e(TAG, msg)
                            isLoadingState = false
                            bufferingState = false
                            playWhenReadyState = false
                            playbackState = STATE_IDLE
                            prefetchedNextIndex = null
                            prefetchedNextUrl = null
                            lastError =
                                PlaybackException(
                                    msg,
                                    null,
                                    PlaybackException.ERROR_CODE_IO_UNSPECIFIED,
                                )
                            invalidateState()
                        }
                        NativeMpv.END_REASON_STOP -> {
                            isLoadingState = false
                            bufferingState = false
                            invalidateState()
                        }
                    }
                }
            }

            override fun onSeek() {
                mainHandler.post {
                    if (released) return@post
                    val pos = mpv.getPositionSeconds()
                    if (pos.isFinite() && pos >= 0.0) {
                        positionMs = (pos * 1000.0).roundToLong()
                    }
                    invalidateState()
                }
            }

            override fun onPlaybackRestart() {
                mainHandler.post {
                    if (released) return@post
                    isLoadingState = false
                    bufferingState = false
                    if (playlist.isNotEmpty()) {
                        playbackState = STATE_READY
                    }
                    invalidateState()
                }
            }

            override fun onPositionChanged(seconds: Double) {
                if (!seconds.isFinite() || seconds < 0.0) return
                val ms = (seconds * 1000.0).roundToLong()
                mainHandler.post {
                    if (released) return@post
                    val drift = kotlin.math.abs(ms - positionMs)
                    positionMs = ms
                    // Extrapolating PositionSupplier handles smooth frame-by-frame motion; only
                    // re-anchor state if drift exceeds 1.5s.
                    if (drift > 1500L && playbackState == STATE_READY) {
                        invalidateState()
                    }
                }
            }

            override fun onDurationChanged(seconds: Double) {
                if (!seconds.isFinite() || seconds <= 0.0) return
                val ms = (seconds * 1000.0).roundToLong()
                mainHandler.post {
                    if (released) return@post
                    if (durationMs != ms) {
                        durationMs = ms
                        invalidateState()
                    }
                }
            }

            override fun onPauseChanged(paused: Boolean) {
                mainHandler.post {
                    if (released) return@post
                    // Keep Media3 playWhenReady aligned with libmpv when not buffering/replacing
                    if (playbackState == STATE_READY && !paused && !playWhenReadyState) {
                        if (audioFocusGranted) {
                            playWhenReadyState = true
                            invalidateState()
                        } else {
                            mpv.setPaused(true)
                        }
                    }
                }
            }

            override fun onBufferingChanged(buffering: Boolean) {
                mainHandler.post {
                    if (released) return@post
                    if (playlist.isEmpty()) return@post
                    bufferingState = buffering
                    val nextState = if (buffering) STATE_BUFFERING else STATE_READY
                    if (playbackState != nextState && playbackState != STATE_IDLE) {
                        playbackState = nextState
                        isLoadingState = buffering
                        invalidateState()
                    }
                }
            }

            override fun onIdleChanged(idle: Boolean) {
                // Handled explicitly via onFileLoaded / onEndFile / handleStop
            }

            override fun onPlaylistPosChanged(pos: Long) {
                mainHandler.post {
                    if (released) return@post
                    val prev = mpvPlaylistPos
                    mpvPlaylistPos = pos
                    val nextIdx = prefetchedNextIndex
                    if (prev >= 0 && pos == prev + 1 && nextIdx != null && nextIdx in playlist.indices) {
                        currentIndex = nextIdx
                        positionMs = 0L
                        durationMs = C.TIME_UNSET
                        prefetchedNextIndex = null
                        prefetchedNextUrl = null
                        Log.i(TAG, "libmpv gapless advance to index=$currentIndex")
                        invalidateState()
                    }
                }
            }
        }

    private val mpv: NativeMpv = NativeMpv(context.applicationContext, mpvListener)

    val isEngineReady: Boolean
        get() = mpv.isReady

    init {
        runCatching {
            ContextCompat.registerReceiver(
                context,
                noisyReceiver,
                IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                ContextCompat.RECEIVER_NOT_EXPORTED,
            )
            noisyReceiverRegistered = true
        }
    }

    override fun getState(): State {
        val commands =
            Player.Commands.Builder()
                .addAll(
                    COMMAND_PLAY_PAUSE,
                    COMMAND_PREPARE,
                    COMMAND_STOP,
                    COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM,
                    COMMAND_SEEK_TO_NEXT,
                    COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                    COMMAND_SEEK_TO_PREVIOUS,
                    COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                    COMMAND_SEEK_TO_MEDIA_ITEM,
                    COMMAND_SET_MEDIA_ITEM,
                    COMMAND_CHANGE_MEDIA_ITEMS,
                    COMMAND_SET_REPEAT_MODE,
                    COMMAND_SET_SHUFFLE_MODE,
                    COMMAND_SET_VOLUME,
                    COMMAND_GET_CURRENT_MEDIA_ITEM,
                    COMMAND_GET_TIMELINE,
                    COMMAND_GET_METADATA,
                    COMMAND_GET_VOLUME,
                    COMMAND_RELEASE,
                )
                .build()

        val items =
            playlist.mapIndexed { idx, item ->
                val durUs =
                    if (idx == currentIndex && durationMs != C.TIME_UNSET && durationMs > 0L)
                        durationMs * 1000L
                    else C.TIME_UNSET
                MediaItemData.Builder(itemUids.getOrNull(idx) ?: "q-fallback-$idx")
                    .setMediaItem(item)
                    .setDurationUs(durUs)
                    .setIsSeekable(true)
                    .build()
            }

        val currentIdx = if (playlist.isEmpty()) C.INDEX_UNSET else currentIndex.coerceIn(0, playlist.lastIndex)
        val builder =
            State.Builder()
                .setAvailableCommands(commands)
                .setPlayWhenReady(playWhenReadyState, PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
                .setPlaybackState(playbackState)
                .setIsLoading(isLoadingState)
                .setRepeatMode(repeatModeState)
                .setShuffleModeEnabled(shuffleEnabledState)
                .setVolume(volumeState)
                .setPlaylist(items)
                .setPlayerError(lastError)

        if (currentIdx != C.INDEX_UNSET) {
            val supplier =
                if (playbackState == STATE_READY && playWhenReadyState && !bufferingState) {
                    PositionSupplier.getExtrapolating(positionMs.coerceAtLeast(0L), 1f)
                } else {
                    PositionSupplier.getConstant(positionMs.coerceAtLeast(0L))
                }
            builder
                .setCurrentMediaItemIndex(currentIdx)
                .setContentPositionMs(supplier)
        }
        return builder.build()
    }

    private fun allocateUid(): String = "q-${++nextUid}"

    override fun handleSetMediaItems(
        mediaItems: MutableList<MediaItem>,
        startIndex: Int,
        startPositionMs: Long,
    ): ListenableFuture<*> {
        playlist.clear()
        itemUids.clear()
        playlist.addAll(mediaItems)
        repeat(mediaItems.size) { itemUids.add(allocateUid()) }
        currentIndex =
            if (mediaItems.isEmpty()) 0
            else if (startIndex == C.INDEX_UNSET) 0
            else startIndex.coerceIn(0, mediaItems.lastIndex)
        positionMs = startPositionMs.coerceAtLeast(0L)
        durationMs = C.TIME_UNSET
        lastError = null
        if (mediaItems.isEmpty()) {
            suppressNextEndFile = true
            clearPrefetch()
            mpv.stop()
            loadedUrl = null
            playbackState = STATE_IDLE
            isLoadingState = false
            bufferingState = false
        } else {
            clearPrefetch()
            loadedUrl = null
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleReplaceMediaItems(
        fromIndex: Int,
        toIndex: Int,
        mediaItems: MutableList<MediaItem>,
    ): ListenableFuture<*> {
        val from = fromIndex.coerceIn(0, playlist.size)
        val to = toIndex.coerceIn(from, playlist.size)
        val sameSingleUri =
            (to - from) == 1 &&
                mediaItems.size == 1 &&
                playlist.getOrNull(from)?.localConfiguration?.uri ==
                    mediaItems[0].localConfiguration?.uri
        playlist.subList(from, to).clear()
        playlist.addAll(from, mediaItems)
        if (!sameSingleUri) {
            itemUids.subList(from, to).clear()
            itemUids.addAll(from, List(mediaItems.size) { allocateUid() })
            clearPrefetch()
            if (currentIndex in from until to) {
                loadCurrent(startPosMs = 0L, autoplay = playWhenReadyState)
            } else {
                syncGaplessPrefetch()
            }
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleAddMediaItems(
        index: Int,
        mediaItems: MutableList<MediaItem>,
    ): ListenableFuture<*> {
        val safeIdx = index.coerceIn(0, playlist.size)
        val wasEmpty = playlist.isEmpty()
        playlist.addAll(safeIdx, mediaItems)
        itemUids.addAll(safeIdx, List(mediaItems.size) { allocateUid() })
        if (!wasEmpty && safeIdx <= currentIndex) {
            currentIndex += mediaItems.size
        }
        if (playbackState == STATE_READY && safeIdx == currentIndex + 1) {
            syncGaplessPrefetch()
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleRemoveMediaItems(fromIndex: Int, toIndex: Int): ListenableFuture<*> {
        val from = fromIndex.coerceIn(0, playlist.size)
        val to = toIndex.coerceIn(from, playlist.size)
        if (from >= to) return Futures.immediateVoidFuture()
        val removedCurrent = currentIndex in from until to
        val removedPrefetched = prefetchedNextIndex != null && prefetchedNextIndex!! in from until to
        playlist.subList(from, to).clear()
        itemUids.subList(from, to).clear()
        when {
            playlist.isEmpty() -> {
                currentIndex = 0
                positionMs = 0L
                durationMs = C.TIME_UNSET
                suppressNextEndFile = true
                clearPrefetch()
                mpv.stop()
                playbackState = STATE_IDLE
                playWhenReadyState = false
                bufferingState = false
            }
            removedCurrent -> {
                currentIndex = from.coerceAtMost(playlist.lastIndex)
                positionMs = 0L
                durationMs = C.TIME_UNSET
                loadCurrent(startPosMs = 0L, autoplay = playWhenReadyState)
            }
            from < currentIndex -> {
                currentIndex -= (to - from)
                if (removedPrefetched) syncGaplessPrefetch()
                else if (prefetchedNextIndex != null) prefetchedNextIndex = prefetchedNextIndex!! - (to - from)
            }
            removedPrefetched -> {
                syncGaplessPrefetch()
            }
        }
        return Futures.immediateVoidFuture()
    }

    override fun handlePrepare(): ListenableFuture<*> {
        if (playlist.isEmpty()) {
            playbackState = STATE_IDLE
            return Futures.immediateVoidFuture()
        }
        val targetUrl = playlist.getOrNull(currentIndex)?.localConfiguration?.uri?.toString()
        if (playbackState == STATE_BUFFERING && loadedUrl == targetUrl && targetUrl != null) {
            return Futures.immediateVoidFuture()
        }
        loadCurrent(startPosMs = positionMs, autoplay = playWhenReadyState)
        return Futures.immediateVoidFuture()
    }

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        if (playWhenReady) {
            if (!requestAudioFocus()) {
                playWhenReadyState = false
                mpv.setPaused(true)
                invalidateState()
                return Futures.immediateVoidFuture()
            }
            playWhenReadyState = true
            if (playbackState == STATE_IDLE && playlist.isNotEmpty()) {
                loadCurrent(startPosMs = positionMs, autoplay = true)
            } else if (playbackState == STATE_ENDED && playlist.isNotEmpty()) {
                positionMs = 0L
                loadCurrent(startPosMs = 0L, autoplay = true)
            } else {
                mpv.setPaused(false)
            }
        } else {
            playWhenReadyState = false
            mpv.setPaused(true)
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleSeek(
        mediaItemIndex: Int,
        positionMs: Long,
        seekCommand: Int,
    ): ListenableFuture<*> {
        if (playlist.isEmpty()) return Futures.immediateVoidFuture()
        val targetIdx =
            if (mediaItemIndex == C.INDEX_UNSET) currentIndex
            else mediaItemIndex.coerceIn(0, playlist.lastIndex)
        val targetPos = positionMs.coerceAtLeast(0L)
        if (targetIdx != currentIndex || playbackState == STATE_IDLE || playbackState == STATE_ENDED) {
            currentIndex = targetIdx
            this.positionMs = targetPos
            durationMs = C.TIME_UNSET
            loadCurrent(startPosMs = targetPos, autoplay = playWhenReadyState)
        } else {
            this.positionMs = targetPos
            mpv.seekTo(targetPos / 1000.0)
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleSetRepeatMode(repeatMode: Int): ListenableFuture<*> {
        repeatModeState = repeatMode
        syncGaplessPrefetch()
        return Futures.immediateVoidFuture()
    }

    override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean): ListenableFuture<*> {
        shuffleEnabledState = shuffleModeEnabled
        syncGaplessPrefetch()
        return Futures.immediateVoidFuture()
    }

    fun setReplayGainMode(mode: String) {
        mpv.setReplayGain(mode)
    }

    override fun handleSetVolume(volume: Float): ListenableFuture<*> {
        volumeState = volume.coerceIn(0f, 1f)
        mpv.setVolume((volumeState * 100.0).coerceIn(0.0, 100.0))
        return Futures.immediateVoidFuture()
    }

    override fun handleStop(): ListenableFuture<*> {
        playWhenReadyState = false
        playbackState = STATE_IDLE
        isLoadingState = false
        bufferingState = false
        suppressNextEndFile = true
        clearPrefetch()
        mpv.stop()
        loadedUrl = null
        abandonAudioFocus()
        return Futures.immediateVoidFuture()
    }

    override fun handleRelease(): ListenableFuture<*> {
        if (!released) {
            released = true
            abandonAudioFocus()
            if (noisyReceiverRegistered) {
                runCatching { context.unregisterReceiver(noisyReceiver) }
                noisyReceiverRegistered = false
            }
            mpv.destroy()
            Log.i(TAG, "MpvPlayer released")
        }
        return Futures.immediateVoidFuture()
    }

    private fun loadCurrent(startPosMs: Long, autoplay: Boolean) {
        val item = playlist.getOrNull(currentIndex) ?: return
        val url = item.localConfiguration?.uri?.toString().orEmpty()
        if (url.isBlank()) {
            Log.w(TAG, "Track index=$currentIndex has no stream URI")
            return
        }
        val effectiveAutoplay =
            if (autoplay) {
                val granted = requestAudioFocus()
                if (!granted) {
                    playWhenReadyState = false
                }
                granted
            } else {
                false
            }
        loadGeneration++
        isLoadingState = true
        bufferingState = true
        playbackState = STATE_BUFFERING
        durationMs = C.TIME_UNSET
        positionMs = startPosMs.coerceAtLeast(0L)
        mpvPlaylistPos = -1L
        prefetchedNextIndex = null
        prefetchedNextUrl = null
        loadedUrl = url
        lastError = null
        mpv.setVolume((volumeState * 100.0).coerceIn(0.0, 100.0))
        val rc = mpv.loadFile(url, startSecs = positionMs / 1000.0, paused = !effectiveAutoplay)
        if (rc < 0) {
            Log.e(TAG, "mpv loadfile failed ($rc): ${mpv.errorString(rc)}")
            isLoadingState = false
            bufferingState = false
            playbackState = STATE_IDLE
            lastError =
                PlaybackException(
                    "libmpv loadfile failed: ${mpv.errorString(rc)}",
                    null,
                    PlaybackException.ERROR_CODE_IO_UNSPECIFIED,
                )
        } else {
            Log.i(TAG, "libmpv loadfile queued index=$currentIndex startMs=$positionMs autoplay=$autoplay")
        }
    }

    private fun clearPrefetch() {
        prefetchedNextIndex = null
        prefetchedNextUrl = null
        mpv.clearPrefetched()
    }

    private fun syncGaplessPrefetch() {
        val desiredIdx: Int? =
            when {
                playbackState == STATE_IDLE || playlist.isEmpty() -> null
                shuffleEnabledState || repeatModeState == REPEAT_MODE_ONE -> null
                currentIndex < playlist.lastIndex -> currentIndex + 1
                repeatModeState == REPEAT_MODE_ALL && playlist.size > 1 -> 0
                else -> null
            }
        val desiredUrl = desiredIdx?.let { playlist.getOrNull(it)?.localConfiguration?.uri?.toString() }
        if (desiredIdx == prefetchedNextIndex && desiredUrl == prefetchedNextUrl) return
        mpv.clearPrefetched()
        if (desiredIdx != null && !desiredUrl.isNullOrBlank()) {
            val rc = mpv.appendFile(desiredUrl)
            if (rc >= 0) {
                prefetchedNextIndex = desiredIdx
                prefetchedNextUrl = desiredUrl
                Log.i(TAG, "libmpv gapless prefetch queued index=$desiredIdx")
            } else {
                prefetchedNextIndex = null
                prefetchedNextUrl = null
            }
        } else {
            prefetchedNextIndex = null
            prefetchedNextUrl = null
        }
    }

    private fun handleTrackCompleted() {
        if (playlist.isEmpty()) {
            playbackState = STATE_IDLE
            playWhenReadyState = false
            invalidateState()
            return
        }
        when {
            repeatModeState == REPEAT_MODE_ONE -> {
                loadCurrent(startPosMs = 0L, autoplay = true)
            }
            shuffleEnabledState && playlist.size > 1 -> {
                val choices = playlist.indices.filter { it != currentIndex }
                currentIndex = choices.random()
                loadCurrent(startPosMs = 0L, autoplay = true)
            }
            currentIndex < playlist.lastIndex -> {
                currentIndex++
                loadCurrent(startPosMs = 0L, autoplay = true)
            }
            repeatModeState == REPEAT_MODE_ALL -> {
                currentIndex = 0
                loadCurrent(startPosMs = 0L, autoplay = true)
            }
            else -> {
                playbackState = STATE_ENDED
                playWhenReadyState = false
                isLoadingState = false
                abandonAudioFocus()
            }
        }
        invalidateState()
    }

    private fun requestAudioFocus(): Boolean {
        if (audioFocusGranted) return true
        val res = audioManager.requestAudioFocus(focusRequest)
        audioFocusGranted = (res == AudioManager.AUDIOFOCUS_REQUEST_GRANTED)
        if (!audioFocusGranted) {
            Log.w(TAG, "Audio focus denied (result=$res); keeping playback paused")
        }
        return audioFocusGranted
    }

    private fun abandonAudioFocus() {
        if (audioFocusGranted) {
            audioManager.abandonAudioFocusRequest(focusRequest)
            audioFocusGranted = false
        }
    }

    companion object {
        private const val TAG = "MuscxMpv"
    }
}

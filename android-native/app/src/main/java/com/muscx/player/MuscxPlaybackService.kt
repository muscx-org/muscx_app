package com.muscx.player

import android.util.Log
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService

/**
 * Foreground MediaSessionService for background playback and OS media controls.
 *
 * Uses LGPL audio-only `libmpv` ([MpvPlayer]) as the primary engine so lossless FLAC/ALAC/WAV,
 * Opus, AAC, and HLS streams use the exact same decoder family as desktop `muscx_app`. Falls back
 * to ExoPlayer only if `libmpv` cannot initialize on the current ABI/device.
 */
class MuscxPlaybackService : MediaSessionService() {
    private var mediaSession: MediaSession? = null

    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
    override fun onCreate() {
        super.onCreate()
        val player: Player = createPlayer()
        mediaSession = MediaSession.Builder(this, player).build()
    }

    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
    private fun createPlayer(): Player {
        if (NativeMpv.available) {
            val mpvPlayer = MpvPlayer(this)
            if (mpvPlayer.isEngineReady) {
                Log.i(TAG, "Audio engine: libmpv")
                return mpvPlayer
            }
            mpvPlayer.release()
            Log.w(TAG, "libmpv failed to initialize; falling back to ExoPlayer")
        }
        Log.i(TAG, "Audio engine: ExoPlayer fallback")
        return ExoPlayer.Builder(this)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(C.USAGE_MEDIA)
                    .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
                    .build(),
                true,
            )
            .setHandleAudioBecomingNoisy(true)
            .build()
    }

    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? {
        return if (controllerInfo.packageName == packageName || controllerInfo.isTrusted)
            mediaSession
        else null
    }

    override fun onDestroy() {
        mediaSession?.player?.release()
        mediaSession?.release()
        mediaSession = null
        super.onDestroy()
    }

    companion object {
        private const val TAG = "MuscxPlayback"
    }
}

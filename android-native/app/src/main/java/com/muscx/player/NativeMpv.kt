package com.muscx.player

import android.content.Context
import android.util.Base64
import android.util.Log
import java.io.File
import java.security.KeyStore

/**
 * Thin JNI wrapper around LGPL audio-only `libmpv` (`libmuscx_mpv.so` + `libmpv.so`).
 *
 * Also exports the Android system CA store into `filesDir/cacert.pem` so mbedTLS inside
 * `libmpv` verifies HTTPS OpenSubsonic stream URLs with `tls-verify=yes`.
 */
class NativeMpv(context: Context, private val listener: Listener) {
    interface Listener {
        fun onStartFile()
        fun onFileLoaded()
        fun onEndFile(reason: Int, error: Int)
        fun onSeek()
        fun onPlaybackRestart()
        fun onPositionChanged(seconds: Double)
        fun onDurationChanged(seconds: Double)
        fun onPauseChanged(paused: Boolean)
        fun onBufferingChanged(buffering: Boolean)
        fun onIdleChanged(idle: Boolean)
        fun onPlaylistPosChanged(pos: Long)
    }

    private var handle: Long = 0L
    private var eventThread: Thread? = null

    val isReady: Boolean
        get() = handle != 0L

    init {
        val caFile = ensureSystemCaBundle(context.applicationContext)
        handle = nativeCreate(caFile.orEmpty())
        if (handle != 0L) {
            eventThread =
                Thread(
                        {
                            nativeEventLoop(handle, listener)
                        },
                        "muscx-mpv-events",
                    )
                    .apply {
                        isDaemon = true
                        start()
                    }
        }
    }

    fun loadFile(url: String, startSecs: Double = 0.0, paused: Boolean = false): Int {
        if (handle == 0L) return -1
        val opts =
            if (startSecs > 0.1) "start=$startSecs,pause=${if (paused) "yes" else "no"}"
            else "pause=${if (paused) "yes" else "no"}"
        return nativeCommand(handle, arrayOf("loadfile", url, "replace", "-1", opts))
    }

    fun appendFile(url: String): Int {
        if (handle == 0L) return -1
        return nativeCommand(handle, arrayOf("loadfile", url, "append"))
    }

    fun clearPrefetched(): Int {
        if (handle == 0L) return -1
        return nativeCommand(handle, arrayOf("playlist-clear"))
    }

    fun setReplayGain(mode: String): Int {
        if (handle == 0L) return -1
        val safe =
            when (mode) {
                "track" -> "track"
                "album" -> "album"
                else -> "no"
            }
        return nativeSetPropertyString(handle, "replaygain", safe)
    }

    fun stop(): Int {
        if (handle == 0L) return -1
        return nativeCommand(handle, arrayOf("stop"))
    }

    fun seekTo(seconds: Double): Int {
        if (handle == 0L) return -1
        return nativeCommand(
            handle,
            arrayOf("seek", seconds.coerceAtLeast(0.0).toString(), "absolute", "exact"),
        )
    }

    fun setPaused(paused: Boolean): Int {
        if (handle == 0L) return -1
        return nativeSetPropertyFlag(handle, "pause", paused)
    }

    fun setVolume(volumePercent: Double): Int {
        if (handle == 0L) return -1
        return nativeSetPropertyDouble(handle, "volume", volumePercent.coerceIn(0.0, 100.0))
    }

    fun getPositionSeconds(): Double {
        if (handle == 0L) return Double.NaN
        return nativeGetPropertyDouble(handle, "time-pos")
    }

    fun getDurationSeconds(): Double {
        if (handle == 0L) return Double.NaN
        return nativeGetPropertyDouble(handle, "duration")
    }

    fun errorString(code: Int): String = nativeErrorString(code)

    fun destroy() {
        val h = handle
        if (h == 0L) return
        handle = 0L
        nativeCommand(h, arrayOf("quit"))
        nativeWakeup(h)
        runCatching { eventThread?.join(1500) }
        eventThread = null
        nativeDestroy(h)
    }

    companion object {
        private const val TAG = "MuscxMpv"
        const val END_REASON_EOF = 0
        const val END_REASON_STOP = 2
        const val END_REASON_QUIT = 3
        const val END_REASON_ERROR = 4
        const val END_REASON_REDIRECT = 5

        val available: Boolean =
            try {
                System.loadLibrary("mpv")
                System.loadLibrary("muscx_mpv")
                true
            } catch (t: Throwable) {
                Log.w(TAG, "libmpv unavailable, falling back: ${t.message}")
                false
            }

        private fun ensureSystemCaBundle(context: Context): String? {
            return runCatching {
                val out = File(context.filesDir, "cacert.pem")
                // Refresh weekly or when missing/empty
                val stale =
                    !out.exists() ||
                        out.length() < 1024 ||
                        System.currentTimeMillis() - out.lastModified() > 7L * 24 * 3600 * 1000
                if (!stale) return@runCatching out.absolutePath

                val ks = KeyStore.getInstance("AndroidCAStore")
                ks.load(null)
                val sb = StringBuilder(256 * 1024)
                val aliases = ks.aliases()
                var count = 0
                while (aliases.hasMoreElements()) {
                    val alias = aliases.nextElement()
                    val cert = ks.getCertificate(alias) ?: continue
                    val encoded = Base64.encodeToString(cert.encoded, Base64.DEFAULT)
                    sb.append("-----BEGIN CERTIFICATE-----\n")
                    sb.append(encoded)
                    if (!encoded.endsWith("\n")) sb.append('\n')
                    sb.append("-----END CERTIFICATE-----\n")
                    count++
                }
                if (count == 0) return@runCatching null
                val tmp = File(context.filesDir, "cacert.pem.tmp")
                tmp.writeText(sb.toString())
                if (!tmp.renameTo(out)) {
                    out.writeText(sb.toString())
                    tmp.delete()
                }
                Log.i(TAG, "Exported $count system CA certs for libmpv TLS")
                out.absolutePath
            }
                .onFailure { Log.w(TAG, "Could not export system CA store: ${it.message}") }
                .getOrNull()
        }

        @JvmStatic private external fun nativeCreate(caFilePath: String): Long

        @JvmStatic private external fun nativeDestroy(handle: Long)

        @JvmStatic private external fun nativeWakeup(handle: Long)

        @JvmStatic private external fun nativeCommand(handle: Long, args: Array<String>): Int

        @JvmStatic
        private external fun nativeSetPropertyString(
            handle: Long,
            name: String,
            value: String,
        ): Int

        @JvmStatic
        private external fun nativeSetPropertyDouble(
            handle: Long,
            name: String,
            value: Double,
        ): Int

        @JvmStatic
        private external fun nativeSetPropertyFlag(
            handle: Long,
            name: String,
            value: Boolean,
        ): Int

        @JvmStatic
        private external fun nativeGetPropertyDouble(handle: Long, name: String): Double

        @JvmStatic
        private external fun nativeGetPropertyString(handle: Long, name: String): String?

        @JvmStatic private external fun nativeErrorString(code: Int): String

        @JvmStatic private external fun nativeEventLoop(handle: Long, listener: Listener)
    }
}

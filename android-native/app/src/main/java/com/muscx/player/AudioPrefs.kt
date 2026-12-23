package com.muscx.player

import android.content.Context

enum class StreamQuality(
    val key: String,
    val label: String,
    val format: String,
    val maxBitRate: UInt,
) {
    RAW("raw", "Original (Lossless)", "raw", 0u),
    OPUS_192("opus-192", "Opus 192 kbps", "opus", 192u),
    OPUS_128("opus-128", "Opus 128 kbps", "opus", 128u),
    MP3_320("mp3-320", "MP3 320 kbps", "mp3", 320u);

    companion object {
        fun fromKey(key: String?): StreamQuality =
            entries.firstOrNull { it.key == key } ?: RAW
    }
}

/** Non-sensitive playback preferences (ReplayGain mode + Wi-Fi/cellular stream quality). */
class AudioPrefs(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    var replayGainMode: String
        get() = prefs.getString(KEY_REPLAYGAIN, "album") ?: "album"
        set(value) {
            prefs.edit().putString(KEY_REPLAYGAIN, value).apply()
        }

    var wifiQuality: StreamQuality
        get() = StreamQuality.fromKey(prefs.getString(KEY_WIFI_QUALITY, StreamQuality.RAW.key))
        set(value) {
            prefs.edit().putString(KEY_WIFI_QUALITY, value.key).apply()
        }

    var cellularQuality: StreamQuality
        get() =
            StreamQuality.fromKey(
                prefs.getString(KEY_CELLULAR_QUALITY, StreamQuality.OPUS_192.key)
            )
        set(value) {
            prefs.edit().putString(KEY_CELLULAR_QUALITY, value.key).apply()
        }

    companion object {
        private const val PREFS_NAME = "muscx_audio_prefs"
        private const val KEY_REPLAYGAIN = "replaygain_mode"
        private const val KEY_WIFI_QUALITY = "wifi_quality"
        private const val KEY_CELLULAR_QUALITY = "cellular_quality"
    }
}

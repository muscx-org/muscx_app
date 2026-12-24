package com.muscx.player

import android.content.ComponentName
import android.net.Uri
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.muscx_ffi.*

@RunWith(AndroidJUnit4::class)
class NativePlaybackTest {
    private fun silentWavBytes(seconds: Int = 4): ByteArray {
        val sampleRate = 44100
        return ByteBuffer.allocate(44 + sampleRate * 2 * seconds)
            .order(ByteOrder.LITTLE_ENDIAN)
            .apply {
                put("RIFF".toByteArray())
                putInt(capacity() - 8)
                put("WAVEfmt ".toByteArray())
                putInt(16)
                putShort(1)
                putShort(1)
                putInt(sampleRate)
                putInt(sampleRate * 2)
                putShort(2)
                putShort(16)
                put("data".toByteArray())
                putInt(capacity() - 44)
            }
            .array()
    }

    @Test
    fun generatedBindingsLoadAndReturnTypedEvents() {
        val core = MuscxConnect("phone", "Phone", FfiPlatform.ANDROID)
        core.connected()
        val event =
            core.applyIncoming(
                """{"type":"state","state":{"revision":1,"active_device_id":"pc","playing":false,"position_ms":0,"sent_at_ms":0}}""",
                0u,
            )
        assertTrue(event is FfiConnectEvent.RemoteStateUpdated)
        assertFalse(core.isLocalActive())
        assertFalse(core.canPersistQueue())
        val client =
            MuscxClient("https://example.test/music", "listener", "synthetic", false, "Music")
        assertTrue(client.streamUrl("song", "raw", 0u).contains("/music/rest/stream.view?"))
        assertFalse(client.savedSessionJson().contains("synthetic"))
    }

    @Test
    fun serviceLoadsPausedSeeksAndPlaysRealAudio() {
        assertTrue("Expected libmpv native engine to be available", NativeMpv.available)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        val wavFile = File(context.cacheDir, "native_playback_test_${System.nanoTime()}.wav")
        wavFile.writeBytes(silentWavBytes(seconds = 4))
        lateinit var future: com.google.common.util.concurrent.ListenableFuture<MediaController>
        instrumentation.runOnMainSync {
            future =
                MediaController.Builder(
                        context,
                        SessionToken(
                            context,
                            ComponentName(context, MuscxPlaybackService::class.java),
                        ),
                    )
                    .buildAsync()
        }
        val controller = future.get(10, TimeUnit.SECONDS)
        val ready = CountDownLatch(1)
        try {
            instrumentation.runOnMainSync {
                controller.addListener(
                    object : Player.Listener {
                        override fun onPlaybackStateChanged(state: Int) {
                            if (state == Player.STATE_READY) ready.countDown()
                        }
                    }
                )
                controller.volume = 0f
                controller.setMediaItem(
                    MediaItem.Builder()
                        .setMediaId("test-wave")
                        .setUri(Uri.fromFile(wavFile))
                        .build(),
                    1000,
                )
                controller.playWhenReady = false
                controller.prepare()
            }
            assertTrue("Decoder did not prepare the WAV file", ready.await(15, TimeUnit.SECONDS))
            instrumentation.runOnMainSync {
                assertEquals(Player.STATE_READY, controller.playbackState)
                assertFalse(controller.isPlaying)
                assertTrue(
                    "Expected position near 1000ms, got ${controller.currentPosition}",
                    controller.currentPosition in 700..1500,
                )
                controller.play()
            }
            Thread.sleep(700)
            instrumentation.runOnMainSync {
                assertNull(controller.playerError)
                assertTrue(controller.isPlaying)
                assertTrue(
                    "Expected position to advance past 1300ms, got ${controller.currentPosition}",
                    controller.currentPosition > 1300,
                )
                controller.pause()
            }
        } finally {
            instrumentation.runOnMainSync {
                controller.stop()
                controller.clearMediaItems()
                MediaController.releaseFuture(future)
            }
            wavFile.delete()
        }
    }

    @Test
    fun serviceAllowsDuplicateTrackIdsInPlaylist() {
        assertTrue("Expected libmpv native engine to be available", NativeMpv.available)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        val wavFile = File(context.cacheDir, "native_playback_dup_${System.nanoTime()}.wav")
        wavFile.writeBytes(silentWavBytes(seconds = 2))
        lateinit var future: com.google.common.util.concurrent.ListenableFuture<MediaController>
        instrumentation.runOnMainSync {
            future =
                MediaController.Builder(
                        context,
                        SessionToken(
                            context,
                            ComponentName(context, MuscxPlaybackService::class.java),
                        ),
                    )
                    .buildAsync()
        }
        val controller = future.get(10, TimeUnit.SECONDS)
        val ready = CountDownLatch(1)
        try {
            instrumentation.runOnMainSync {
                controller.addListener(
                    object : Player.Listener {
                        override fun onPlaybackStateChanged(state: Int) {
                            if (state == Player.STATE_READY) ready.countDown()
                        }
                    }
                )
                val item =
                    MediaItem.Builder()
                        .setMediaId("dup-track")
                        .setUri(Uri.fromFile(wavFile))
                        .build()
                controller.volume = 0f
                controller.setMediaItems(listOf(item, item), 0, 0L)
                controller.playWhenReady = false
                controller.prepare()
            }
            assertTrue("Duplicate playlist should prepare cleanly", ready.await(15, TimeUnit.SECONDS))
            instrumentation.runOnMainSync {
                assertNull(controller.playerError)
                assertEquals(2, controller.mediaItemCount)
                assertEquals("dup-track", controller.getMediaItemAt(0).mediaId)
                assertEquals("dup-track", controller.getMediaItemAt(1).mediaId)
            }
        } finally {
            instrumentation.runOnMainSync {
                controller.stop()
                controller.clearMediaItems()
                MediaController.releaseFuture(future)
            }
            wavFile.delete()
        }
    }

    @Test
    fun invalidAudioDoesNotBecomeReady() {
        assertTrue("Expected libmpv native engine to be available", NativeMpv.available)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        val invalidFile = File(context.cacheDir, "native_playback_bad_${System.nanoTime()}.wav")
        invalidFile.writeBytes("not-valid-wav-audio".toByteArray(Charsets.UTF_8))
        lateinit var future: com.google.common.util.concurrent.ListenableFuture<MediaController>
        instrumentation.runOnMainSync {
            future =
                MediaController.Builder(
                        context,
                        SessionToken(
                            context,
                            ComponentName(context, MuscxPlaybackService::class.java),
                        ),
                    )
                    .buildAsync()
        }
        val controller = future.get(10, TimeUnit.SECONDS)
        val failed = CountDownLatch(1)
        var becameReady = false
        try {
            instrumentation.runOnMainSync {
                controller.addListener(
                    object : Player.Listener {
                        override fun onPlaybackStateChanged(state: Int) {
                            if (state == Player.STATE_READY) becameReady = true
                        }

                        override fun onPlayerError(
                            error: androidx.media3.common.PlaybackException
                        ) {
                            failed.countDown()
                        }
                    }
                )
                controller.setMediaItem(MediaItem.fromUri(Uri.fromFile(invalidFile)))
                controller.playWhenReady = false
                controller.prepare()
            }
            assertTrue("Invalid audio should fail preparation", failed.await(10, TimeUnit.SECONDS))
            instrumentation.runOnMainSync {
                assertFalse(becameReady)
                assertFalse(controller.isPlaying)
                assertNotNull(controller.playerError)
            }
        } finally {
            instrumentation.runOnMainSync {
                controller.stop()
                controller.clearMediaItems()
                MediaController.releaseFuture(future)
            }
            invalidFile.delete()
        }
    }
}

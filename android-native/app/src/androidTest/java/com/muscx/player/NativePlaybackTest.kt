package com.muscx.player

import android.content.ComponentName
import android.util.Base64
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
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
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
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
        val bytes =
            ByteBuffer.allocate(44 + 44100 * 2 * 4)
                .order(ByteOrder.LITTLE_ENDIAN)
                .apply {
                    put("RIFF".toByteArray())
                    putInt(capacity() - 8)
                    put("WAVEfmt ".toByteArray())
                    putInt(16)
                    putShort(1)
                    putShort(1)
                    putInt(44100)
                    putInt(88200)
                    putShort(2)
                    putShort(16)
                    put("data".toByteArray())
                    putInt(capacity() - 44)
                }
                .array()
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
                        .setUri(
                            "data:audio/wav;base64," + Base64.encodeToString(bytes, Base64.NO_WRAP)
                        )
                        .build(),
                    1000,
                )
                controller.playWhenReady = false
                controller.prepare()
            }
            assertTrue("Decoder did not prepare the WAV", ready.await(15, TimeUnit.SECONDS))
            instrumentation.runOnMainSync {
                assertEquals(Player.STATE_READY, controller.playbackState)
                assertFalse(controller.isPlaying)
                assertTrue(controller.currentPosition in 800..1300)
                controller.play()
            }
            Thread.sleep(600)
            instrumentation.runOnMainSync {
                assertNull(controller.playerError)
                assertTrue(controller.isPlaying)
                assertTrue(controller.currentPosition > 1300)
                controller.pause()
            }
        } finally {
            instrumentation.runOnMainSync {
                controller.stop()
                controller.clearMediaItems()
                MediaController.releaseFuture(future)
            }
        }
    }

    @Test
    fun invalidAudioDoesNotBecomeReady() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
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
                controller.setMediaItem(MediaItem.fromUri("data:audio/wav;base64,bm90LWF1ZGlv"))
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
        }
    }
}

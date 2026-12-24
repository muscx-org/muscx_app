package com.muscx.player

import android.content.Context
import android.content.ContextWrapper
import androidx.media3.common.MediaItem
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.muscx_ffi.FfiTrack
import uniffi.muscx_ffi.MuscxClient

@RunWith(AndroidJUnit4::class)
class BugHuntRegressionTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    private val context: Context by lazy {
        object : ContextWrapper(instrumentation.targetContext) {
            override fun getApplicationContext(): Context = this

            override fun getFilesDir(): File =
                File(super.getFilesDir(), "bughunt-fixtures").apply { mkdirs() }

            override fun getCacheDir(): File =
                File(super.getCacheDir(), "bughunt-fixtures").apply { mkdirs() }

            override fun getSharedPreferences(name: String, mode: Int) =
                super.getSharedPreferences("bughunt_$name", mode)
        }
    }

    private fun track(id: String): FfiTrack =
        FfiTrack(
            id,
            "Test track",
            "Test artist",
            "",
            emptyList(),
            "Test album",
            "",
            10u,
            1u,
            1u,
            "",
            "wav",
            "audio/wav",
            0u,
            16u,
            44100u,
            0u,
            "",
            0u,
        )

    @Test
    fun mpvPlayerHandlesDuplicateTracksAndUpdates() {
        instrumentation.runOnMainSync {
            val player = MpvPlayer(context)
            try {
                assertTrue("Test must use the mpv adapter", player.isEngineReady)
                val songA =
                    MediaItem.Builder()
                        .setMediaId("duplicate")
                        .setUri("file:///nonexistent/a.wav")
                        .build()
                val songB =
                    MediaItem.Builder()
                        .setMediaId("other")
                        .setUri("file:///nonexistent/b.wav")
                        .build()
                player.setMediaItems(listOf(songA, songA, songB))
                assertEquals(3, player.mediaItemCount)
                player.addMediaItem(1, songA)
                assertEquals(4, player.mediaItemCount)
                // Same-URI artwork replacement should keep existing item valid and not crash.
                player.replaceMediaItem(0, songA)
                assertEquals(4, player.mediaItemCount)
                player.removeMediaItem(1)
                assertEquals(3, player.mediaItemCount)
            } finally {
                player.release()
            }
        }
    }

    @Test
    fun accountResetPreventsBlockingDownloadFromRecreatingFiles(): Unit = runBlocking {
        val store = DownloadStore(context)
        store.clear()
        val parent = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val requests = AccountRequests(parent)
        val accepted = CountDownLatch(1)
        val release = CountDownLatch(1)
        val completed = CountDownLatch(1)
        val outcome = AtomicReference<Result<Unit>>()
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        val responder =
            Thread {
                server.accept().use { socket ->
                    val reader = socket.getInputStream().bufferedReader()
                    while (!reader.readLine().isNullOrEmpty()) {}
                    accepted.countDown()
                    release.await(10, TimeUnit.SECONDS)
                    socket.getOutputStream().apply {
                        write(
                            "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nWAVE"
                                .toByteArray()
                        )
                        flush()
                    }
                }
            }
                .apply {
                    isDaemon = true
                    start()
                }
        try {
            val expectedGen = store.currentGeneration()
            val worker =
                requests.scope.launch {
                    requests.io {
                        outcome.set(
                            store.download(
                                track("old-account-song"),
                                "http://127.0.0.1:${server.localPort}/audio",
                                expectedGeneration = expectedGen,
                            )
                        )
                        completed.countDown()
                    }
                }
            assertTrue(accepted.await(5, TimeUnit.SECONDS))
            requests.reset()
            store.clear()
            release.countDown()
            assertTrue(completed.await(5, TimeUnit.SECONDS))
            worker.join()
            assertTrue("Stale download must fail", outcome.get().isFailure)
            assertFalse(store.isDownloaded("old-account-song"))
            assertTrue(store.listTracks().isEmpty())
            assertEquals(0L, store.tempBytes())
        } finally {
            release.countDown()
            server.close()
            responder.join(1000)
            parent.cancel()
            store.clear()
        }
    }

    @Test
    fun interruptedDownloadDeletesTempFileAndInitSweepsOrphans() {
        val store = DownloadStore(context)
        store.clear()
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        val responder =
            Thread {
                server.accept().use { socket ->
                    val reader = socket.getInputStream().bufferedReader()
                    while (!reader.readLine().isNullOrEmpty()) {}
                    socket.getOutputStream().apply {
                        write(
                            "HTTP/1.1 200 OK\r\nContent-Length: 100000\r\nConnection: close\r\n\r\n"
                                .toByteArray()
                        )
                        write(ByteArray(4096) { 1 })
                        flush()
                    }
                }
            }
                .apply {
                    isDaemon = true
                    start()
                }
        try {
            val result =
                store.download(track("interrupted"), "http://127.0.0.1:${server.localPort}/audio")
            assertTrue(result.isFailure)
            val tmpFiles =
                File(context.filesDir, "downloads")
                    .walkTopDown()
                    .filter { it.isFile && it.name.endsWith(".tmp") }
                    .toList()
            assertTrue("Expected no lingering .tmp files, found $tmpFiles", tmpFiles.isEmpty())
            assertEquals(0L, store.tempBytes())
            assertEquals(0L, store.totalBytes())
            assertTrue(store.listTracks().isEmpty())

            // Simulate a crash leaving an orphan .tmp file behind.
            val orphanDir = File(context.filesDir, "downloads/acct_orphan").apply { mkdirs() }
            val orphan = File(orphanDir, "dead.audio.tmp").apply { writeBytes(ByteArray(128)) }
            assertTrue(orphan.exists())
            val reloaded = DownloadStore(context)
            assertFalse("Orphan .tmp should be removed on init", orphan.exists())
            assertEquals(0L, reloaded.tempBytes())
        } finally {
            server.close()
            responder.join(1000)
            store.clear()
        }
    }

    @Test
    fun clearAllDownloadsStopsQueuedBatch() {
        val store = DownloadStore(context)
        store.clear()
        val firstAccepted = CountDownLatch(1)
        val secondAccepted = CountDownLatch(1)
        val server = ServerSocket(0, 2, InetAddress.getByName("127.0.0.1"))
        val responder =
            Thread {
                runCatching {
                    server.accept().use { socket ->
                        val reader = socket.getInputStream().bufferedReader()
                        while (!reader.readLine().isNullOrEmpty()) {}
                        firstAccepted.countDown()
                        socket.getInputStream().read()
                    }
                    server.accept().use { socket ->
                        val reader = socket.getInputStream().bufferedReader()
                        while (!reader.readLine().isNullOrEmpty()) {}
                        secondAccepted.countDown()
                    }
                }
            }
                .apply {
                    isDaemon = true
                    start()
                }
        lateinit var vm: MuscxViewModel
        try {
            instrumentation.runOnMainSync {
                vm = MuscxViewModel(context)
                val field =
                    MuscxViewModel::class.java.getDeclaredField("client").apply {
                        isAccessible = true
                    }
                field.set(
                    vm,
                    MuscxClient(
                        "http://127.0.0.1:${server.localPort}",
                        "audit",
                        "synthetic",
                        false,
                        "Audit",
                    ),
                )
                vm.downloadTracks(listOf(track("clear-first"), track("clear-second")), "Batch")
            }
            assertTrue(firstAccepted.await(5, TimeUnit.SECONDS))
            instrumentation.runOnMainSync { vm.clearAllDownloads() }
            assertFalse(
                "Queued second track must NOT start after Clear all",
                secondAccepted.await(1500, TimeUnit.MILLISECONDS),
            )
            val acctKey = "http://127.0.0.1:${server.localPort}/\u0000audit"
            assertFalse(store.isDownloaded("clear-second", acctKey))
        } finally {
            runCatching { instrumentation.runOnMainSync { vm.dispose() } }
            server.close()
            responder.join(1000)
            store.clear()
        }
    }

    @Test
    fun signOutAndAccountNamespacesIsolateDownloads() {
        val store = DownloadStore(context)
        store.clear()
        val accepted = CountDownLatch(1)
        val release = CountDownLatch(1)
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        val responder =
            Thread {
                runCatching {
                    server.accept().use { socket ->
                        val reader = socket.getInputStream().bufferedReader()
                        while (!reader.readLine().isNullOrEmpty()) {}
                        accepted.countDown()
                        release.await(5, TimeUnit.SECONDS)
                        socket.getOutputStream().apply {
                            write(
                                "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nWAVE"
                                    .toByteArray()
                            )
                            flush()
                        }
                    }
                }
            }
                .apply {
                    isDaemon = true
                    start()
                }
        lateinit var vm: MuscxViewModel
        try {
            val oldClient =
                MuscxClient(
                    "http://127.0.0.1:${server.localPort}",
                    "old",
                    "synthetic",
                    false,
                    "Old account",
                )
            val oldKey = "${oldClient.address()}\u0000${oldClient.username()}"
            instrumentation.runOnMainSync {
                vm = MuscxViewModel(context)
                val field =
                    MuscxViewModel::class.java.getDeclaredField("client").apply {
                        isAccessible = true
                    }
                field.set(vm, oldClient)
                vm.downloadTrack(track("shared-server-id"))
            }
            assertTrue(accepted.await(5, TimeUnit.SECONDS))
            instrumentation.runOnMainSync { vm.signOut() }
            release.countDown()
            Thread.sleep(500)
            assertFalse(
                "Old account download must not reappear after signOut",
                store.isDownloaded("shared-server-id", oldKey),
            )
            assertTrue(store.listTracks(oldKey).isEmpty())

            // Also verify direct account namespace isolation if a file exists for account A.
            val server2 = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
            val r2 =
                Thread {
                    runCatching {
                        server2.accept().use { socket ->
                            val reader = socket.getInputStream().bufferedReader()
                            while (!reader.readLine().isNullOrEmpty()) {}
                            socket.getOutputStream().apply {
                                write(
                                    "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nWAVE"
                                        .toByteArray()
                                )
                                flush()
                            }
                        }
                    }
                }
                    .apply {
                        isDaemon = true
                        start()
                    }
            try {
                assertTrue(
                    store
                        .download(
                            track("shared-server-id"),
                            "http://127.0.0.1:${server2.localPort}/audio",
                            accountKey = oldKey,
                        )
                        .isSuccess
                )
                assertTrue(store.isDownloaded("shared-server-id", oldKey))
                instrumentation.runOnMainSync {
                    val c =
                        MuscxViewModel::class.java.getDeclaredField("client").apply {
                            isAccessible = true
                        }
                    c.set(
                        vm,
                        MuscxClient(
                            "https://other-account.invalid",
                            "new",
                            "synthetic",
                            false,
                            "New account",
                        ),
                    )
                    val mediaItem =
                        MuscxViewModel::class.java.getDeclaredMethod(
                                "mediaItem",
                                FfiTrack::class.java,
                                ByteArray::class.java,
                            )
                            .apply { isAccessible = true }
                    val selected =
                        mediaItem.invoke(
                            vm,
                            track("shared-server-id").copy(title = "New account song"),
                            null,
                        ) as MediaItem
                    assertEquals("https", selected.localConfiguration!!.uri.scheme)
                }
            } finally {
                server2.close()
                r2.join(1000)
            }
        } finally {
            release.countDown()
            runCatching { instrumentation.runOnMainSync { vm.dispose() } }
            server.close()
            responder.join(1000)
            store.clear()
        }
    }
}

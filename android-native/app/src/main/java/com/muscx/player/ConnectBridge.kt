package com.muscx.player

import android.os.Build
import android.os.Handler
import android.os.Looper
import java.util.UUID
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import okhttp3.*
import org.json.JSONArray
import org.json.JSONObject
import uniffi.muscx_ffi.*

// JSON is confined to the network transport; incoming events are typed UniFFI values.
data class ConnectUiState(
    val connected: Boolean = false,
    val status: String = "Disconnected",
    val devices: List<FfiDeviceInfo> = emptyList(),
)

class ConnectBridge(private val onEvent: (FfiConnectEvent) -> Unit) {
    val deviceId = "android-${UUID.randomUUID()}"
    private val name = Build.MODEL?.ifBlank { "Android" } ?: "Android"
    private var core = MuscxConnect(deviceId, name, FfiPlatform.ANDROID)
    private val main = Handler(Looper.getMainLooper())
    private val http = OkHttpClient.Builder().pingInterval(15, TimeUnit.SECONDS).build()
    private var socket: WebSocket? = null
    private var connection = 0L
    private var targetUrl: String? = null
    private var wantsConnected = false
    private var reconnectDelayMs = INITIAL_RECONNECT_MS
    private var reconnectRunnable: Runnable? = null
    private val queued = AtomicInteger()
    private val _state = MutableStateFlow(ConnectUiState())
    val state: StateFlow<ConnectUiState> = _state.asStateFlow()

    fun isLocalActive() = core.isLocalActive()

    fun canPersistQueue() = core.canPersistQueue()

    fun incomingIsCurrent(id: String) = core.incomingIsCurrent(id)

    fun connect(url: String) {
        val trimmed = url.trim()
        disconnect(notify = false)
        val request = runCatching {
            Request.Builder().url(trimmed).build()
        }
            .getOrElse {
                _state.value = ConnectUiState(status = "Enter a valid relay WebSocket URL")
                return
            }
        targetUrl = trimmed
        wantsConnected = true
        reconnectDelayMs = INITIAL_RECONNECT_MS
        openSocket(request)
    }

    private fun openSocket(request: Request) {
        val id = ++connection
        _state.value = ConnectUiState(status = "Connecting…")
        socket =
            http.newWebSocket(
                request,
                object : WebSocketListener() {
                    override fun onOpen(webSocket: WebSocket, response: Response) {
                        main.post {
                            if (id != connection) {
                                webSocket.cancel()
                                return@post
                            }
                            val registered = runCatching {
                                core.connected()
                                webSocket.send(core.registerJson())
                            }
                                .getOrDefault(false)
                            if (!registered) {
                                webSocket.cancel()
                                closed(id)
                                return@post
                            }
                            reconnectDelayMs = INITIAL_RECONNECT_MS
                            _state.value = ConnectUiState(true, "Connected to relay")
                        }
                    }

                    override fun onMessage(webSocket: WebSocket, text: String) {
                        if (text.length > 1_048_576) {
                            webSocket.cancel()
                            return
                        }
                        if (queued.incrementAndGet() > 64) {
                            queued.decrementAndGet()
                            webSocket.cancel()
                            return
                        }
                        main.post {
                            queued.decrementAndGet()
                            if (id != connection) return@post
                            val event = runCatching {
                                core.applyIncoming(text, System.currentTimeMillis().toULong())
                            }
                                .getOrElse {
                                    onEvent(FfiConnectEvent.Error("Invalid relay message"))
                                    return@post
                                }
                            if (event is FfiConnectEvent.DevicesUpdated) {
                                _state.value = _state.value.copy(devices = core.otherDevices())
                            }
                            onEvent(event)
                        }
                    }

                    override fun onFailure(
                        webSocket: WebSocket,
                        t: Throwable,
                        response: Response?,
                    ) {
                        main.post { closed(id) }
                    }

                    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                        main.post { closed(id) }
                    }
                },
            )
    }

    private fun closed(id: Long) {
        if (id != connection) return
        val wasConnected = _state.value.connected
        socket = null
        runCatching { core.disconnected() }
        if (wantsConnected && !targetUrl.isNullOrBlank()) {
            val delayMs = reconnectDelayMs
            reconnectDelayMs = (reconnectDelayMs * 2L).coerceAtMost(MAX_RECONNECT_MS)
            _state.value = ConnectUiState(status = "Disconnected · retrying in ${delayMs / 1000}s")
            val retryUrl = targetUrl!!
            reconnectRunnable?.let { main.removeCallbacks(it) }
            reconnectRunnable =
                Runnable {
                    if (!wantsConnected || id != connection) return@Runnable
                    val req = runCatching { Request.Builder().url(retryUrl).build() }.getOrNull()
                    if (req != null) openSocket(req)
                }
            main.postDelayed(reconnectRunnable!!, delayMs)
        } else {
            _state.value = ConnectUiState(status = "Relay disconnected")
        }
        if (wasConnected) {
            onEvent(FfiConnectEvent.Error("Relay disconnected. Pending handoffs remain paused."))
        }
    }

    fun disconnect(notify: Boolean = true) {
        wantsConnected = false
        reconnectRunnable?.let { main.removeCallbacks(it) }
        reconnectRunnable = null
        reconnectDelayMs = INITIAL_RECONNECT_MS
        connection++
        val old = socket
        socket = null
        old?.close(1000, "client disconnect")
        if (old != null) main.postDelayed({ old.cancel() }, 1000)
        runCatching { core.disconnected() }
        _state.value = ConnectUiState()
        if (notify)
            onEvent(FfiConnectEvent.Error("Relay disconnected. Pending handoffs remain paused."))
    }

    fun resetAccount() {
        disconnect(notify = false)
        core = MuscxConnect(deviceId, name, FfiPlatform.ANDROID)
    }

    fun cancelIncoming() {
        core.cancelIncomingJson()?.let { socket?.send(it) }
    }

    fun sendTransferAck(id: String): Boolean =
        core.transferReadyJson(id)?.let { socket?.send(it) } ?: false

    fun sendTransferFailed(id: String, reason: String) {
        socket?.send(
            JSONObject()
                .put("type", "transfer_failed")
                .put("transfer_id", id)
                .put("device_id", deviceId)
                .put("reason", reason.take(400))
                .toString()
        )
    }

    fun sendState(state: PlayerUiState, claim: Boolean = false): Boolean {
        val webSocket = socket ?: return false
        if (!claim && !core.isLocalActive()) return false
        return runCatching {
                val json = stateJson(state)
                webSocket.send(
                    if (claim) core.claimLocalStateJson(json, System.currentTimeMillis().toULong())
                    else core.publishLocalStateJson(json, System.currentTimeMillis().toULong())
                )
            }
            .getOrDefault(false)
    }

    fun sendTransfer(target: String, state: PlayerUiState): String? {
        if (!_state.value.connected || !core.isLocalActive())
            return "Start playback here before handing off"
        val webSocket = socket ?: return "Relay disconnected"
        return runCatching {
            val json =
                core.prepareTransferJson(
                    target,
                    stateJson(state),
                    state.playing,
                    System.currentTimeMillis().toULong(),
                )
            if (webSocket.send(json)) null else "Relay could not send handoff"
        }
            .getOrElse { "Could not prepare handoff" }
    }

    private fun stateJson(s: PlayerUiState) =
        JSONObject()
            .apply {
                put("revision", 0)
                put("active_device_id", deviceId)
                put("playing", s.playing)
                put("position_ms", s.positionMs.coerceAtLeast(0))
                put("sent_at_ms", System.currentTimeMillis())
                if (s.currentIndex != null) put("current_index", s.currentIndex)
                put("track_ids", JSONArray(s.queue.map { it.id }))
                put("shuffle", s.shuffle)
                put("repeat", s.repeat)
                put("volume", s.volume.coerceIn(0, 100))
            }
            .toString()

    fun dispose() {
        disconnect(notify = false)
        http.connectionPool.evictAll()
        http.dispatcher.executorService.shutdown()
    }

    companion object {
        private const val INITIAL_RECONNECT_MS = 2_000L
        private const val MAX_RECONNECT_MS = 30_000L
    }
}

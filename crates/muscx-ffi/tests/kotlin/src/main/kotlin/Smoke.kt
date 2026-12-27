import uniffi.muscx_ffi.*

fun main() {
    // Load the actual library, cross the ABI, propagate errors and release objects.
    repeat(20) {
        MuscxConnect("phone", "Phone", FfiPlatform.ANDROID).use { session ->
            session.connected()
            check(!session.canPersistQueue())
            val state = """{"revision":2,"active_device_id":"phone","playing":false,"position_ms":12000,"sent_at_ms":0,"current_index":1,"track_ids":["a","a"],"volume":70}"""
            val event = session.applyIncoming("""{"type":"transfer","transfer_id":"tx","from_device_id":"pc","autoplay":true,"state":$state}""", 900u)
            check(event is FfiConnectEvent.TransferReceived)
            check(event.state.trackIds == listOf("a", "a") && event.state.currentIndex == 1u)
            check(session.transferReadyJson("tx") != null)
            check(!session.canPersistQueue())
            val committed = state.replace("\"revision\":2", "\"revision\":3")
            session.applyIncoming("""{"type":"state","state":$committed}""", 1000u)
            check(session.canPersistQueue())
            for (json in listOf("invalid", " ".repeat(1_048_577))) {
                try { session.applyIncoming(json, 0u); error("Accepted invalid input") }
                catch (_: MuscxCoreException) { }
                try { session.applyIncomingJson(json, 0u); error("Accepted invalid input") }
                catch (_: MuscxCoreException) { }
            }
            session.disconnected()
            check(!session.canPersistQueue())
            session.connected()
            check(!session.canPersistQueue())
        }
    }
    println("Kotlin native ABI smoke passed")
}

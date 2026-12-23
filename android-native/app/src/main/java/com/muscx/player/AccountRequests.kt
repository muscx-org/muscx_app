package com.muscx.player

import kotlinx.coroutines.*

/** Cancels account work and also rejects native I/O that returns after a reset. */
class AccountRequests(private val parent: CoroutineScope) {
    var epoch: Long = 0L
        private set

    private var job = SupervisorJob(parent.coroutineContext[Job])
    var scope = CoroutineScope(parent.coroutineContext + job)
        private set

    fun reset() {
        epoch++
        job.cancel()
        job = SupervisorJob(parent.coroutineContext[Job])
        scope = CoroutineScope(parent.coroutineContext + job)
    }

    suspend fun <T> io(block: () -> T): T {
        val started = epoch
        val result = withContext(Dispatchers.IO) { block() }
        if (started != epoch) throw CancellationException("Account changed")
        return result
    }

    fun cancel() {
        epoch++
        job.cancel()
    }
}

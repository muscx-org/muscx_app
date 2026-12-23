package com.muscx.player

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.*
import org.junit.Assert.*
import org.junit.Test

class AccountRequestsTest {
    @Test
    fun switchingAccountsRejectsNativeIoReturningFromTheOldAccount() = runBlocking {
        val parent = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val requests = AccountRequests(parent)
        val started = CountDownLatch(1)
        val release = CountDownLatch(1)
        val applied = AtomicInteger()
        val job =
            requests.scope.launch {
                requests.io {
                    started.countDown()
                    release.await(3, TimeUnit.SECONDS)
                }
                applied.incrementAndGet()
            }
        assertTrue(started.await(3, TimeUnit.SECONDS))
        requests.reset()
        release.countDown()
        job.join()
        assertEquals(0, applied.get())
        requests.scope
            .launch {
                requests.io { "new account" }
                applied.incrementAndGet()
            }
            .join()
        assertEquals(1, applied.get())
        parent.cancel()
    }

    @Test
    fun ioFromAnExternalCallerAlsoChecksTheAccountGeneration() = runBlocking {
        val parent = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val requests = AccountRequests(parent)
        val started = CountDownLatch(1)
        val release = CountDownLatch(1)
        val applied = AtomicInteger()
        val caller = parent.launch {
            requests.io {
                started.countDown()
                release.await(3, TimeUnit.SECONDS)
            }
            applied.incrementAndGet()
        }
        assertTrue(started.await(3, TimeUnit.SECONDS))
        requests.reset()
        release.countDown()
        caller.join()
        assertEquals(0, applied.get())
        parent.cancel()
    }
}

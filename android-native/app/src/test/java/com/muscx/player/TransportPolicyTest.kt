package com.muscx.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TransportPolicyTest {
    @Test
    fun httpsIsAlwaysAllowed() {
        TransportPolicy.validateServerUrl("https://music.example.com") { false }
        TransportPolicy.validateServerUrl("  HTTPS://music.example.com:8443/subsonic  ") { false }
    }

    @Test
    fun httpRespectsPlatformCleartextPolicy() {
        var checkedHost: String? = null
        TransportPolicy.validateServerUrl("http://192.168.1.10:4533") { host ->
            checkedHost = host
            true
        }
        assertEquals("192.168.1.10", checkedHost)

        val err = runCatching {
            TransportPolicy.validateServerUrl("http://10.0.2.15:4533") { false }
        }.exceptionOrNull()
        assertTrue("Expected SecurityException, got $err", err is SecurityException)
    }

    @Test
    fun ipv6HostBracketsAreStrippedForPolicyCheck() {
        var checkedHost: String? = null
        TransportPolicy.validateServerUrl("http://[::1]:4533") { host ->
            checkedHost = host
            true
        }
        assertEquals("::1", checkedHost)
    }

    @Test
    fun nonHttpSchemesAndInvalidUrlsAreRejected() {
        val badScheme = runCatching {
            TransportPolicy.validateServerUrl("ftp://music.example.com") { true }
        }.exceptionOrNull()
        assertTrue(badScheme is IllegalArgumentException)

        val badUrl = runCatching {
            TransportPolicy.validateServerUrl("not a url") { true }
        }.exceptionOrNull()
        assertTrue(badUrl is IllegalArgumentException)
    }
}

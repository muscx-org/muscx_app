package com.muscx.player

import android.security.NetworkSecurityPolicy
import java.net.URI

/**
 * Enforces Android's network security cleartext policy before native Rust/UniFFI HTTP calls.
 *
 * `reqwest` inside `muscx-core` bypasses Android's XML `network_security_config.xml`, so callers
 * must validate server URLs against [NetworkSecurityPolicy] before constructing or restoring a
 * [uniffi.muscx_ffi.MuscxClient].
 */
internal object TransportPolicy {
    fun validateServerUrl(
        address: String,
        isCleartextPermitted: (String) -> Boolean = { host ->
            NetworkSecurityPolicy.getInstance().isCleartextTrafficPermitted(host)
        },
    ) {
        val trimmed = address.trim()
        val parsed =
            runCatching { URI(trimmed) }.getOrNull()
                ?: throw IllegalArgumentException("Enter a full server URL, including https://")
        when (parsed.scheme?.lowercase()) {
            "https" -> return
            "http" -> {
                val rawHost = parsed.host
                if (rawHost.isNullOrBlank()) {
                    throw IllegalArgumentException("Enter a full server URL, including https://")
                }
                val host = rawHost.removePrefix("[").removeSuffix("]")
                val permitted = runCatching { isCleartextPermitted(host) }.getOrDefault(false)
                if (!permitted) {
                    throw SecurityException(
                        "Cleartext HTTP to $host is blocked by this build's network security policy. Use https://"
                    )
                }
            }
            else -> throw IllegalArgumentException("Use an HTTP or HTTPS server URL")
        }
    }
}

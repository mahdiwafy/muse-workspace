package id.ncholis.muse

import java.net.URI

private val origins = listOf("muse.ai", "agent.meta.ai", "meta.com", "facebook.com",
    "instagram.com", "accounts.google.com", "appleid.apple.com")

fun allowed(url: String?, scripts: Boolean = false): Boolean {
    val uri = runCatching { URI(url ?: return false) }.getOrNull() ?: return false
    val host = uri.host?.lowercase() ?: return false
    if (uri.scheme != "https" || uri.userInfo != null || uri.port !in listOf(-1, 443)) return false
    return if (scripts) host == "muse.ai"
    else origins.any { host == it || host.endsWith(".$it") }
}

fun remaining(used: Int) = if (used in 0..100) "Sisa ${100 - used}%" else "Kuota belum terbaca"

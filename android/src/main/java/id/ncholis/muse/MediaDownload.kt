package id.ncholis.muse

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.util.Base64
import android.webkit.CookieManager
import android.webkit.DownloadListener
import android.webkit.URLUtil
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import kotlinx.coroutines.*
import org.json.JSONObject
import java.io.File
import java.io.OutputStream
import java.net.URI
import java.util.UUID
import javax.net.ssl.HttpsURLConnection

private const val mediaLimit = 128 * 1024 * 1024
private const val museOrigin = "https://muse.ai"
private val mediaHosts = setOf("muse.ai", "meta.ai", "agent.meta.ai", "fbcdn.net", "fbsbx.com", "cdninstagram.com")

private fun localMedia(url: String) = url.startsWith("blob:$museOrigin/") || url.startsWith("data:")

internal fun mediaUrl(value: String): URI? {
    val uri = runCatching { URI(value) }.getOrNull() ?: return null
    val host = uri.host?.lowercase() ?: return null
    return uri.takeIf {
        it.scheme.equals("https", true) && it.userInfo == null && it.port in listOf(-1, 443) &&
            mediaHosts.any { domain -> host == domain || host.endsWith(".$domain") }
    }
}

private fun mediaName(url: String, disposition: String?, mime: String): String =
    URLUtil.guessFileName(url, disposition, mime)
        .map { if (it.isISOControl() || it in "/\\:") '_' else it }.joinToString("")
        .take(180).trim(' ', '.').ifBlank { "Unduhan Muse" }

internal class PageMedia(private val session: Session) {
    private var pending: Pair<String, CompletableDeferred<JSONObject>>? = null
    private val page = session.page
    private val supported = WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) &&
        WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)

    init {
        if (supported) {
            WebViewCompat.addWebMessageListener(page, "museDownloadResult", setOf(museOrigin)) { _, message, origin, main, _ ->
                val (token, result) = pending ?: return@addWebMessageListener
                if (!main || !allowed(origin.toString(), true) || !allowed(page.url, true)) return@addWebMessageListener
                val raw = runCatching { message.data }.getOrNull() ?: return@addWebMessageListener
                if (raw.length > 270000) return@addWebMessageListener
                val value = runCatching { JSONObject(raw) }.getOrNull() ?: return@addWebMessageListener
                if (value.optString("token") == token) result.complete(value)
            }
            val script = page.context.assets.open("media_download.js").bufferedReader().use { it.readText() }
            WebViewCompat.addDocumentStartJavaScript(page, script, setOf(museOrigin))
        }
    }

    suspend fun copy(url: String, output: OutputStream): String {
        check(supported) { "Perbarui Android System WebView untuk menyimpan media dari halaman Muse." }
        val generation = session.generation
        suspend fun read(offset: Int): JSONObject {
            check(session.samePage(generation) && MuseVpn.allowed())
            val token = UUID.randomUUID().toString()
            val result = CompletableDeferred<JSONObject>()
            pending = token to result
            val source = JSONObject.quote(if (offset < 0) url else "")
            try {
                page.evaluateJavascript("if (location.origin === '$museOrigin') window.museReadDownload('$token', $source, $offset)", null)
                return withTimeoutOrNull(20000) { result.await() }?.also { check(!it.optBoolean("failed")) }
                    ?: error("Media tidak merespons. Coba unduh lagi.")
            } finally {
                pending = null
            }
        }
        try {
            val info = read(-1)
            val size = info.getInt("size")
            require(size in 0..mediaLimit) { "Ukuran media maksimal 128 MB." }
            var offset = 0
            while (offset < size) {
                val data = Base64.decode(read(offset).getString("data"), Base64.DEFAULT)
                check(data.isNotEmpty() && data.size <= size - offset)
                withContext(Dispatchers.IO) { output.write(data) }
                offset += data.size
            }
            return info.optString("mime")
        } finally {
            if (session.samePage(generation)) page.evaluateJavascript("window.museClearDownload?.()", null)
        }
    }
}

private suspend fun copyMediaUrl(url: URI, userAgent: String?, cookies: CookieManager, output: OutputStream): Pair<String?, String> {
    val network = MuseVpn.downloadNetwork()
    return withContext(Dispatchers.IO) {
        var source = url
        repeat(6) {
            check(MuseVpn.allowed())
            val address = source.toURL()
            val connection = (network?.openConnection(address) ?: address.openConnection()) as HttpsURLConnection
            try {
                connection.connectTimeout = 15000
                connection.readTimeout = 20000
                connection.instanceFollowRedirects = false
                if (!userAgent.isNullOrBlank()) connection.setRequestProperty("User-Agent", userAgent)
                connection.setRequestProperty("Referer", "$museOrigin/")
                // Cookie akun hanya dikirim ke origin Muse, termasuk setelah redirect.
                if (allowed(source.toString(), true)) {
                    val cookie = withContext(Dispatchers.Main) { cookies.getCookie(source.toString()) }
                    if (!cookie.isNullOrBlank()) connection.setRequestProperty("Cookie", cookie)
                }
                when (val status = connection.responseCode) {
                    301, 302, 303, 307, 308 -> {
                        val location = checkNotNull(connection.getHeaderField("Location"))
                        source = mediaUrl(source.resolve(location).toString()) ?: error("Tujuan unduhan tidak diizinkan.")
                    }
                    200 -> {
                        var total = 0
                        connection.inputStream.use { input ->
                            val buffer = ByteArray(32768)
                            while (true) {
                                ensureActive()
                                check(MuseVpn.allowed())
                                val n = input.read(buffer)
                                if (n < 0) break
                                total += n
                                require(total <= mediaLimit) { "Ukuran media maksimal 128 MB." }
                                output.write(buffer, 0, n)
                            }
                        }
                        return@withContext connection.getHeaderField("Content-Disposition") to connection.contentType.orEmpty()
                    }
                    else -> error("Muse gagal menyediakan berkas (HTTP $status). Coba unduh lagi.")
                }
            } finally {
                connection.disconnect()
            }
        }
        error("Terlalu banyak pengalihan saat mengunduh.")
    }
}

@Composable
internal fun MediaDownloadPicker(session: Session): String? {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val page = session.page
    val media = session.media
    var status by remember(session) { mutableStateOf<String?>(null) }
    var prepared by remember(session) { mutableStateOf<File?>(null) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val file = prepared ?: return@rememberLauncherForActivityResult
        val destination = result.data?.data?.takeIf { result.resultCode == Activity.RESULT_OK && it.scheme == "content" }
        if (destination != null) status = "Menyimpan unduhan…"
        scope.launch {
            try {
                if (destination != null) {
                    withContext(Dispatchers.IO) {
                        checkNotNull(context.contentResolver.openOutputStream(destination, "w")).use { output ->
                            file.inputStream().use { it.copyTo(output) }
                        }
                    }
                    Toast.makeText(context, "Unduhan tersimpan.", Toast.LENGTH_SHORT).show()
                }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                session.error = "Gagal menyimpan berkas. Coba pilih lokasi lain."
            } finally {
                file.delete()
                prepared = null
                status = null
            }
        }
    }
    DisposableEffect(session) {
        val listener = DownloadListener { url, userAgent, disposition, mime, length ->
            if (status != null || !allowed(page.url, true)) return@DownloadListener
            val address = mediaUrl(url)
            val local = localMedia(url)
            if (!MuseVpn.allowed() || (address == null && !local) || length > mediaLimit || url.length > 512 * 1024) {
                session.error = when {
                    !MuseVpn.allowed() -> "Sambungkan VPN untuk mengunduh."
                    length > mediaLimit -> "Ukuran media maksimal 128 MB."
                    url.length > 512 * 1024 -> "Tautan media terlalu panjang untuk disimpan."
                    else -> "Alamat unduhan media tidak diizinkan."
                }
                return@DownloadListener
            }
            status = "Menyiapkan unduhan…"
            session.error = ""
            scope.launch {
                var file: File? = null
                try {
                    val cached = File.createTempFile("muse-media-", ".tmp", context.cacheDir)
                    file = cached
                    val (header, type) = cached.outputStream().use { output ->
                        if (address == null) disposition to media.copy(url, output) else {
                            val cookies = if (profilesAvailable()) WebViewCompat.getProfile(page).cookieManager
                                else CookieManager.getInstance()
                            copyMediaUrl(address, userAgent, cookies, output)
                        }
                    }
                    val content = type.substringBefore(';').ifBlank { mime.orEmpty() }.ifBlank { "application/octet-stream" }
                    val name = mediaName(if (local) "" else url, header ?: disposition, content)
                    prepared = cached
                    picker.launch(Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        this.type = content
                        putExtra(Intent.EXTRA_TITLE, name)
                        putExtra(Intent.EXTRA_LOCAL_ONLY, true)
                        putExtra(DocumentsContract.EXTRA_INITIAL_URI,
                            DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", "primary:Download"))
                    })
                    file = null
                } catch (e: CancellationException) {
                    throw e
                } catch (e: IllegalStateException) {
                    session.error = e.message ?: "Gagal mengunduh media. Coba lagi."
                } catch (e: IllegalArgumentException) {
                    session.error = e.message ?: "Gagal mengunduh media. Coba lagi."
                } catch (_: Exception) {
                    session.error = "Gagal mengunduh media. Periksa koneksi dan ruang penyimpanan."
                } finally {
                    if (file != null) {
                        file.delete()
                        prepared = null
                    }
                    if (prepared == null) status = null
                }
            }
        }
        page.setDownloadListener(listener)
        session.downloadLink = { url, userAgent ->
            if (mediaUrl(url) != null || localMedia(url)) {
                listener.onDownloadStart(url, userAgent, null, null, -1)
                true
            } else false
        }
        onDispose {
            session.downloadLink = null
            prepared?.delete()
        }
    }
    return status
}

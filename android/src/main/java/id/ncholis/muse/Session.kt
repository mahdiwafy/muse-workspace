package id.ncholis.muse

import android.annotation.SuppressLint
import android.content.Context
import android.view.ViewGroup.LayoutParams
import android.webkit.*
import androidx.core.view.doOnLayout
import androidx.compose.runtime.*
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import kotlinx.coroutines.*
import org.json.JSONObject
import org.json.JSONTokener
import kotlin.coroutines.resume

data class Message(val user: Boolean, val text: String, val id: String)

@SuppressLint("SetJavaScriptEnabled")
class Session(private val context: Context, private val profile: String, val saveQuota: (String) -> Unit) {
    private companion object {
        val scripts = mutableMapOf<String, String>()
    }
    private fun script(name: String) = scripts.getOrPut(name) {
        context.assets.open("$name.js").bufferedReader().use { it.readText() }
    }
    var messages by mutableStateOf(emptyList<Message>())
    var status by mutableStateOf("Menghubungkan…")
    var ready by mutableStateOf(false)
    var approval by mutableStateOf(false)
        private set
    var sending by mutableStateOf(false)
    var original by mutableStateOf(true)
    var error by mutableStateOf("")
    var loading by mutableStateOf(true)
    var needsLogin by mutableStateOf(false)
    var generation = 0
        private set
    var switching by mutableStateOf(false)
    var thread by mutableStateOf("")
        private set
    private var emptyThread = java.util.UUID.randomUUID().toString()

    fun samePage(start: Int) = start == generation && loaded && allowed(page.url, true)

    private var loaded = false
    var downloadLink: ((String, String) -> Boolean)? = null

    val page = WebView(context).apply {
        if (profile != "default") WebViewCompat.setProfile(this, profile)
        // WebView dengan tinggi WRAP_CONTENT dapat menghitung 100dvh sebagai nol.
        layoutParams = LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)
        settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        }
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val url = request.url.toString()
                if (!request.isForMainFrame || allowed(url)) return false
                if (request.method == "GET" && request.hasGesture() && allowed(view.url, true) &&
                    downloadLink?.invoke(url, view.settings.userAgentString) == true) return true
                error = "Alamat di luar Muse dan penyedia login diblokir."
                return true
            }

            override fun onPageStarted(view: WebView, url: String, icon: android.graphics.Bitmap?) {
                generation++
                loading = true
                needsLogin = false
                loaded = false
                ready = false
                approval = false
                thread = ""
                emptyThread = java.util.UUID.randomUUID().toString()
                messages = emptyList()
                status = "Memuat…"
                error = ""
                if (!MuseVpn.allowed() || !allowed(url)) {
                    view.stopLoading()
                    error = "Alamat tidak diizinkan."
                }
                if (!allowed(url, true)) original = true
            }

            override fun onPageFinished(view: WebView, url: String) {
                if (url != view.url) return
                loading = false
                loaded = allowed(url, true)
                if (!loaded) status = "Masuk ke Muse"
            }

            override fun onReceivedError(view: WebView, request: WebResourceRequest, e: WebResourceError) {
                if (request.isForMainFrame) {
                    loading = false
                    error = "Gagal membuka Muse. Periksa koneksi lalu muat ulang."
                }
            }
        }
        doOnLayout {
            if (MuseVpn.allowed()) loadUrl("https://muse.ai/")
            else {
                loading = false
                error = "Akses Muse dijeda. Periksa VPN."
            }
        }
    }

    // Periksa lagi di dokumen tujuan jika navigasi terjadi saat perintah mengantre.
    private suspend fun runScript(js: String): JSONObject? {
        if (!loaded || !MuseVpn.allowed() || !allowed(page.url, true)) return null
        val start = generation
        val value = withTimeoutOrNull(5000) {
            suspendCancellableCoroutine<String?> { c ->
                page.evaluateJavascript("location.origin === 'https://muse.ai' ? ($js) : null") {
                    if (c.isActive) c.resume(it)
                }
            }
        } ?: return null
        if (start != generation) return null
        return runCatching { JSONObject(JSONTokener(value).nextValue() as String) }.getOrNull()
    }

    var openingActivity by mutableStateOf(false)
        private set

    internal suspend fun openNetworkActivity(request: PeerVisit) {
        val link = request.link
        if (openingActivity || switching || sending) return
        if (!MuseVpn.allowed()) return
        if (link != null) {
            if (!invitePattern.matches(link)) return
            original = true
            page.loadUrl(link)
            return
        }
        openingActivity = true
        original = true
        val start = generation
        try {
            var js = script("network_activity")
            var navigate = request.share || request.contact != null
            repeat(12) { attempt ->
                delay(if (attempt == 0) 150L else 300L)
                if (!samePage(start) || !original) return
                when (runScript(js.replace("__OPEN_PANEL__", (attempt == 0).toString()))?.optString("status")) {
                    "open", "selected" -> {
                        if (!navigate) return
                        navigate = false
                        val action = JSONObject().put("name", request.contact).put("share", request.share)
                        js = script("peers").replace("__PEER_ACTION__", action.toString())
                    }
                    "waiting" -> Unit
                    else -> {
                        error = "Halaman Muse belum siap. Coba lagi setelah masuk."
                        return
                    }
                }
            }
            error = "Buka Muse Network dari menu navigasi Muse."
        } finally {
            openingActivity = false
        }
    }

    suspend fun observe(onlyQuota: Boolean = false, onPeers: ((JSONObject) -> Unit)? = null, onReply: ((String) -> Unit)? = null) {
        var previousReply: String? = null
        var watching = false
        var seenApproval = false
        var lastPage = -1
        var nextQuota = 0L
        val peerScript = if (onPeers == null) "" else script("peers").replace("__PEER_ACTION__", "null")
        val read = if (onlyQuota) "" else script("read_chat").replace("__LIMIT__", "80")
        while (true) {
            delay(if (ready && !sending && !watching && onReply != null && !onlyQuota) 3000L else 1500L)
            if (!loaded || switching) continue
            if (lastPage != generation) {
                watching = false
                previousReply = null
                seenApproval = false
                lastPage = generation
                nextQuota = 0
            }
            if (onPeers != null) runScript(peerScript)?.let(onPeers)
            val chat = if (onlyQuota) null else runScript(read)
            if (generation != lastPage || switching) continue
            needsLogin = chat?.optBoolean("loggedIn", true) == false
            if (needsLogin) {
                original = true
                messages = emptyList()
            }
            ready = chat != null && (chat.optBoolean("ok") || chat.optBoolean("emptyStart"))
            if (ready && chat != null) {
                val rows = chat.optJSONArray("messages")
                val previous = messages.lastOrNull()?.id
                messages = (0 until (rows?.length() ?: 0)).mapNotNull {
                    val m = rows?.optJSONObject(it) ?: return@mapNotNull null
                    Message(m.optString("role") == "user", m.optString("text"), m.optString("id"))
                }
                // Pertahankan draf saat batas 80 pesan menggeser pesan pertama.
                if (previous.isNullOrEmpty() || messages.none { it.id == previous }) {
                    if (messages.isEmpty() && !previous.isNullOrEmpty()) {
                        emptyThread = java.util.UUID.randomUUID().toString()
                    }
                    thread = messages.firstOrNull()?.id?.takeIf { it.isNotBlank() } ?: emptyThread
                }
                approval = chat.optBoolean("pendingApproval")
                val working = chat.optBoolean("working")
                if (working || approval) ready = false
                if (onReply != null) {
                    val reply = messages.lastOrNull()?.takeUnless { it.user }?.id
                    if (approval && !seenApproval) alert(context, "Muse menunggu persetujuan.", profile)
                    if (watching && !working && !approval && reply != null && reply != previousReply) {
                        onReply(reply)
                        watching = false
                    }
                    if (working || messages.lastOrNull()?.user == true) watching = true
                    if (!working) previousReply = reply
                    seenApproval = approval
                }
                status = when {
                    chat.optBoolean("pendingApproval") -> "Periksa izin di halaman Muse"
                    chat.optBoolean("working") -> "Muse sedang menulis…"
                    else -> "Terhubung"
                }
            } else {
                status = if (needsLogin) "Masuk ke Muse" else "Pilih obrolan di Muse"
            }
            val now = android.os.SystemClock.elapsedRealtime()
            if (now >= nextQuota) {
                val quota = runScript(script("quota")) ?: continue
                if (quota.optBoolean("pending")) continue
                val login = quota.optBoolean("loggedIn")
                val prefs = context.getSharedPreferences("workspace", Context.MODE_PRIVATE)
                if (quota.optBoolean("ok")) prefs.edit()
                    .putString("reset-$profile", quota.optString("resetText", ""))
                    .putInt("extra-$profile", quota.optInt("extraUsedPercent", -1)).apply()
                saveQuota(when {
                    !quota.optBoolean("ok") -> "Kuota belum terbaca"
                    !login -> "Perlu masuk"
                    quota.optString("planValue") == "Tanpa batas" -> "Tanpa batas"
                    else -> remaining(quota.optInt("planUsedPercent", -1))
                })
                if (onlyQuota) return
                nextQuota = now + if (login) 60000 else 8000
            }
        }
    }

    suspend fun tasks(): List<Scheduled>? = withTimeoutOrNull(35000) {
        while (!loaded) delay(500)
        delay(2500)
        repeat(30) {
            val data = runScript(script("tasks"))
            if (data?.optBoolean("ok") == true) {
                val rows = data.getJSONArray("tasks")
                return@withTimeoutOrNull List(rows.length()) { i ->
                    val row = rows.getJSONObject(i)
                    Scheduled(row.optString("title"), row.optString("next"), row.optString("repeat"), row.optBoolean("paused"))
                }
            }
            delay(700)
        }
        null
    }

    suspend fun switchChat(new: Boolean): Boolean {
        if (sending || switching || !loaded) return false
        switching = true
        ready = false
        error = ""
        val start = generation
        val js = script("main_chat").replace("__ACTION__", if (new) "new" else "main")
        try {
            repeat(8) {
                if (!samePage(start)) return false
                val result = runScript(js) ?: return@repeat
                if (result.optBoolean("ok")) {
                    messages = emptyList()
                    thread = ""
                    emptyThread = java.util.UUID.randomUUID().toString()
                    delay(2200)
                    return true
                }
                delay(600)
            }
            original = true
            error = "Pilih obrolan langsung di halaman Muse."
            return false
        } finally {
            switching = false
        }
    }

    private suspend fun fill(text: String): Boolean {
        val current = runScript("""
            (() => {
              const editor = [...document.querySelectorAll('textarea,[contenteditable=true],[role=textbox]')]
                .filter(e => !e.disabled && !e.readOnly && e.getBoundingClientRect().width >= 80)
                .sort((a,b) => b.getBoundingClientRect().bottom - a.getBoundingClientRect().bottom)[0];
              const value = (editor?.value ?? editor?.innerText ?? '').trim();
              return JSON.stringify({ safe: !value || value === ${JSONObject.quote(text.trim())} });
            })()
        """.trimIndent())
        if (current?.optBoolean("safe") != true) {
            error = "Periksa draf yang sudah ada di halaman Muse."
            return false
        }
        val js = script("send").replace("__APPEND__", "false")
            .replace("__TEXT__", JSONObject.quote(text))
        return runScript(js)?.optBoolean("ok") == true
    }

    suspend fun attach(text: String) {
        if (!ready || sending || switching) return
        val start = generation
        sending = true
        error = ""
        try {
            original = true
            delay(250)
            if (!samePage(start)) return
            if (text.isNotBlank() && !fill(text)) {
                if (error.isEmpty()) error = "Draf masih ada di chat teks. Salin ke Muse sebelum mengirim."
                return
            }
            val js = """
                (() => {
                  const file = [...document.querySelectorAll('input[type=file]:not(:disabled)')]
                    .find(e => e.parentElement.querySelector('textarea,[contenteditable=true]'));
                  if (!file) return JSON.stringify({ok:false});
                  // Android memerlukan ketukan pengguna di dokumen untuk membuka pemilih.
                  document.getElementById('mw-attachment')?.remove();
                  const dialog = document.createElement('dialog');
                  dialog.id = 'mw-attachment';
                  dialog.style.cssText = 'margin:auto;padding:22px;border:0;border-radius:20px;width:min(85vw,340px);background:#202522;color:#fff;font:16px/1.5 system-ui;box-shadow:0 10px 40px #0005';
                  const label = document.createElement('strong');
                  label.textContent = 'Lampiran Muse';
                  const note = document.createElement('p');
                  note.style.cssText = 'color:#dee7e3;margin:10px 0 18px;font-size:14px';
                  note.textContent = 'Muse dapat langsung mengunggah berkas yang dipilih. Periksa pratinjau sebelum mengirim.';
                  dialog.append(label, note);
                  for (const pick of [true, false]) {
                    const button = document.createElement('button');
                    button.type = 'button';
                    button.style.cssText = 'width:100%;min-height:48px;border-radius:12px;font-weight:600;color:white;background:' + (pick ? '#176853' : 'transparent');
                    button.textContent = pick ? 'Pilih berkas' : 'Batal';
                    button.onclick = () => {
                      dialog.close();
                      if (pick && file.isConnected) file.click();
                    };
                    dialog.append(button);
                  }
                  dialog.onclose = () => dialog.remove();
                  document.body.append(dialog);
                  dialog.showModal();
                  return JSON.stringify({ok:true});
                })()
            """.trimIndent()
            if (samePage(start) && runScript(js)?.optBoolean("ok") != true)
                error = "Gunakan tombol lampiran di halaman Muse."
        } finally {
            sending = false
        }
    }

    suspend fun send(text: String): Boolean {
        if (!ready || sending || switching || text.isBlank()) return false
        sending = true
        val start = generation
        val before = messages.map { it.id }.toSet()
        val target = thread
        return try {
            if (!fill(text)) return false
            delay(400)
            if (!samePage(start) || !ready || thread != target ||
                runScript(script("submit"))?.optBoolean("ok") != true) return false
            // Jangan mengirim ulang jika klik berhasil tetapi pesan belum muncul.
            repeat(20) {
                delay(500)
                if (!samePage(start)) return false
                if (messages.any { it.user && it.id.isNotEmpty() && it.id !in before &&
                        it.text.trim() == text.trim() }) return true
            }
            false
        } finally {
            sending = false
        }
    }
}

fun profilesAvailable() = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)

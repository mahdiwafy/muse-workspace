package id.ncholis.muse

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import android.view.ViewGroup.LayoutParams
import android.webkit.*
import androidx.core.view.doOnLayout
import androidx.compose.runtime.*
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import kotlinx.coroutines.*
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import kotlin.coroutines.resume

data class Message(val user: Boolean, val text: String, val id: String)

/** Aplikasi sedang terlihat (termasuk jendela kecil). Polling berhenti di latar belakang. */
internal object AppForeground {
    var resumed by mutableStateOf(false)
}

/** Avatar Muse per akun; disimpan juga di preferensi agar tampil sebelum halamannya dibuka. */
internal val avatars = mutableStateMapOf<String, String>()

internal fun dataImage(url: String?): ImageBitmap? = runCatching {
    val bytes = Base64.decode(url!!.substringAfter(";base64,"), Base64.DEFAULT)
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)!!.asImageBitmap()
}.getOrNull()

@SuppressLint("SetJavaScriptEnabled")
class Session(private val context: Context, private val profile: String, val saveQuota: (String) -> Unit) {
    private companion object {
        val scripts = mutableMapOf<String, String>()
    }
    private fun script(name: String) = scripts.getOrPut(name) {
        context.assets.open("$name.js").bufferedReader().use { it.readText() }
    }

    /** Hanya bekerja bila pemilik menyalakannya di Pengaturan. */
    private suspend fun autoApprove() {
        if (context.getSharedPreferences("workspace", Context.MODE_PRIVATE).getBoolean("auto-approve", false))
            runScript(script("approve"))
    }
    var messages by mutableStateOf(emptyList<Message>())
    var status by mutableStateOf("Menghubungkan…")
    var ready by mutableStateOf(false)
    var approval by mutableStateOf(false)
        private set
    var sending by mutableStateOf(false)
    var working by mutableStateOf(false)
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

    // Satu per WebView: listener yang sama tidak boleh didaftarkan dua kali.
    internal val media by lazy { PageMedia(this) }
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

    /** Membuka Muse Network lalu mengulang skrip sampai hasilnya siap. */
    private suspend fun network(js: String, done: (JSONObject) -> Boolean): JSONObject? {
        repeat(60) {
            if (sending || switching || !MuseVpn.allowed()) return null
            if (loaded && page.url?.startsWith("https://muse.ai/connections") != true) {
                page.loadUrl("https://muse.ai/connections")
                delay(1000)
            } else runScript(js)?.let { if (done(it)) return it }
            delay(350)
        }
        return null
    }

    /** Satu langkah sambung Muse Network (lihat connect.js). `url` null berarti tetap di halaman sekarang. */
    internal suspend fun connect(step: JSONObject, url: String? = "https://muse.ai/connections"): JSONObject? {
        if (sending || switching || !MuseVpn.allowed()) return null
        if (url != null) {
            page.loadUrl(url)
            delay(1000)
        }
        val js = script("connect").replace("__STEP__", step.toString())
        repeat(60) {
            val found = runScript(js)
            when (found?.optString("status")) {
                "ok" -> return found
                "unavailable" -> return null
            }
            delay(350)
        }
        return null
    }

    internal suspend fun peerNames(): List<String>? {
        val found = network(script("peers").replace("__PEER_ACTION__", "null")) { it.has("names") } ?: return null
        val names = found.getJSONArray("names")
        return List(names.length()) { names.getString(it) }
    }

    internal suspend fun peerChat(contact: String): PeerLog? {
        val js = script("peer_chat").replace("__FILE__", "null").replace("__CONTACT__", JSONObject.quote(contact))
        val data = network(js) { it.optString("status") == "ok" } ?: return null
        captureAvatar()
        val rows = data.getJSONArray("messages")
        val faces = data.optJSONObject("avatars") ?: JSONObject()
        return PeerLog(List(rows.length()) {
            val m = rows.getJSONObject(it)
            val files = m.optJSONArray("files") ?: JSONArray()
            PeerMessage(m.optString("from"), m.optBoolean("mine"), m.optString("time"), m.optString("text"),
                List(files.length()) { i ->
                    val file = files.getJSONObject(i)
                    PeerFile(file.optString("name"), file.optString("thumb"))
                }, m.optString("id"), contact)
        }, faces.keys().asSequence().associateWith { faces.optString(it) })
    }

    /** Isi satu lampiran sebagai data URL, atau null bila belum bisa diambil. */
    internal suspend fun peerFile(message: PeerMessage, name: String): String? {
        val wanted = JSONObject().put("message", message.id).put("name", name)
        val js = script("peer_chat").replace("__FILE__", wanted.toString())
            .replace("__CONTACT__", JSONObject.quote(message.contact))
        val data = network(js) { it.optString("status") == "ok" } ?: return null
        return data.optJSONObject("file")?.optString("data")?.takeIf { it.startsWith("data:") }
    }

    private suspend fun captureAvatar() {
        if (profile in avatars) return
        val photo = runScript(script("avatar"))?.optString("avatar").orEmpty()
        if (!photo.startsWith("data:image/")) return
        avatars[profile] = photo
        context.getSharedPreferences("workspace", Context.MODE_PRIVATE).edit().putString("avatar-$profile", photo).apply()
    }

    /** Membaca tombol Muse di obrolan utama, atau menekan satu bila `click` diisi. */
    /** Membaca halaman yang sedang terbuka tanpa memindahkannya, untuk layar Akun. */
    internal suspend fun glance(): JSONObject? {
        if (!loaded || sending || switching || !MuseVpn.allowed()) return null
        return runScript(script("glance"))?.takeIf { it.optBoolean("ok") }
    }

    /** Menekan tombol di halaman yang sedang terbuka. */
    internal suspend fun pressHere(click: JSONObject): Boolean =
        loaded && MuseVpn.allowed() && runScript(script("actions").replace("__CLICK__", click.toString()))?.optBoolean("ok") == true

    internal suspend fun actions(click: JSONObject? = null): JSONObject? {
        if (sending || switching || !MuseVpn.allowed()) return null
        if (page.url != "https://muse.ai/") {
            if (page.url == null) return null
            page.loadUrl("https://muse.ai/")
            delay(1000)
        }
        withTimeoutOrNull(20000) { while (!loaded) delay(500) } ?: return null
        delay(2000)
        captureAvatar()
        autoApprove()
        return runScript(script("actions").replace("__CLICK__", click?.toString() ?: "null"))
            ?.takeIf { it.optBoolean("ok") }
    }

    /** Obrolan yang sedang terbuka terbukti sampingan (bukan utama). Fail-closed. */
    private suspend fun isSideChat(): Boolean {
        repeat(16) {
            val found = runScript(script("current_chat"))
            if (found?.optBoolean("known") == true) return !found.optBoolean("isMain", true)
            delay(400)
        }
        return false
    }

    /** Pesan terbaca langsung dari halaman, tanpa menunggu observe(). */
    private suspend fun readNow(): List<Message>? {
        val chat = runScript(script("read_chat").replace("__LIMIT__", "80")) ?: return null
        if (!chat.optBoolean("ok") && !chat.optBoolean("emptyStart")) return null
        val rows = chat.optJSONArray("messages") ?: JSONArray()
        return (0 until rows.length()).mapNotNull {
            val m = rows.optJSONObject(it) ?: return@mapNotNull null
            Message(m.optString("role") == "user", m.optString("text"), m.optString("id"))
        }
    }

    private fun groupTitle(name: String) =
        name.lines().firstOrNull()?.trim()?.take(60)?.ifEmpty { "Grup" } ?: "Grup"

    /** Membuka ulang obrolan sampingan lama lewat pencarian panel; mendarat di utama selalu ditolak. */
    private suspend fun reopenSearch(query: String, exact: Boolean, anchor: Message?, adoptTitle: Boolean): Boolean {
        if (query.isBlank()) return false
        fun js(index: Int) = script("reopen_chat")
            .replace("__QUERY__", JSONObject.quote(query))
            .replace("__INDEX__", index.toString())
            .replace("__EXACT__", exact.toString())
        var index = 0
        var none = 0
        repeat(40) {
            val state = runScript(js(index)) ?: run { delay(500); return@repeat }
            when (state.optString("state")) {
                "clicked" -> {
                    val rows = state.optInt("rows")
                    delay(1500)
                    if (isSideChat()) {
                        val anchored = anchor != null && readNow()?.any {
                            it.id == anchor.id || it.text.trim() == anchor.text.trim()
                        } == true
                        if (anchored || (exact && adoptTitle && (rows == 1 || anchor == null))) return true
                    }
                    if (++index > 5) return false
                }
                "none", "exhausted" -> if (++none >= 3) return false else delay(700)
                "login" -> return false
                else -> delay(500)
            }
        }
        runScript(js(-1))
        return false
    }

    /**
     * Memastikan obrolan sampingan grup terbuka, atau membuat yang baru.
     * Hasil true = obrolan lama (sudah berjudul), false = baru, null = gagal (jangan kirim).
     */
    private suspend fun ensureGroupChat(groupId: String, title: String): Boolean? {
        val prefs = context.getSharedPreferences("workspace", Context.MODE_PRIVATE)
        val saved = runCatching {
            JSONObject(prefs.getString("groupchat-$groupId-$profile", null) ?: return@runCatching null)
        }.getOrNull()
        val verified = saved?.optBoolean("verified") == true
        val anchor = saved?.takeIf { it.optString("anchorText").isNotEmpty() }?.let {
            Message(true, it.optString("anchorText"), it.optString("anchorId"))
        }
        if (anchor != null && isSideChat() && readNow()?.any {
                it.id == anchor.id || it.text.trim() == anchor.text.trim()
            } == true) return true
        val savedTitle = saved?.optString("title")?.takeIf { it.isNotEmpty() && it != title }
        if (savedTitle != null && reopenSearch(savedTitle, true, anchor, verified)) return true
        if (reopenSearch(title, true, anchor, verified)) return true
        if (anchor != null) {
            val query = anchor.text.lines().firstOrNull()?.trim()?.take(60).orEmpty()
            if (reopenSearch(query, false, anchor, false)) return true
        }
        if (!switchChat(true)) return null
        repeat(20) {
            delay(500)
            if (readNow()?.isEmpty() == true) {
                delay(2000)
                return if (isSideChat()) false else null
            }
        }
        return null
    }

    private fun saveGroupChat(groupId: String, title: String, anchor: Message?) {
        val prefs = context.getSharedPreferences("workspace", Context.MODE_PRIVATE)
        val row = JSONObject().put("title", title).put("verified", true)
        if (anchor != null) row.put("anchorId", anchor.id).put("anchorText", anchor.text.take(500))
        prefs.edit().putString("groupchat-$groupId-$profile", row.toString()).apply()
    }

    /**
     * Pesan antar-Muse tidak bisa diketik langsung, jadi dititipkan ke Muse milik akun ketua
     * lewat obrolan sampingan persisten berjudul nama grup — tidak pernah obrolan utama.
     */
    internal suspend fun sendToPeers(groupId: String, groupName: String, to: List<String>, text: String,
                                     files: JSONArray = JSONArray()): Boolean {
        if (!loaded || !MuseVpn.allowed()) return false
        if (page.url != "https://muse.ai/") page.loadUrl("https://muse.ai/")
        withTimeoutOrNull(30000) { delay(1000); while (!ready) delay(500) } ?: return false
        val title = groupTitle(groupName)
        val known = ensureGroupChat(groupId, title)
        if (known == null) {
            error = "Obrolan sampingan grup belum terbukti terbuka, pesan tidak dikirim agar tidak masuk obrolan utama. Buka Muse untuk memeriksa."
            return false
        }
        withTimeoutOrNull(15000) { while (!ready) delay(500) } ?: return false
        val prompt = "Kirim pesan berikut lewat Muse Network ke Muse milik: ${to.joinToString()}. " +
            "Teruskan isinya persis seperti tertulis, lalu kabari saya balasannya.\n\n$text"
        // Pesan pertama diawali baris persis nama grup agar judul otomatisnya nama grup.
        val body = if (known || prompt.lines().firstOrNull()?.trim() == title) prompt else "$title\n\n$prompt"
        if (sending || switching) return false
        sending = true
        val start = generation
        return try {
            if (!isSideChat()) {
                error = "Halaman berpindah dari obrolan sampingan grup, pesan tidak dikirim."
                return false
            }
            val before = readNow()?.map { it.id }?.toSet().orEmpty()
            if (!fill(body)) return false
            if (files.length() > 0) {
                if (runScript(script("attach").replace("__FILES__", files.toString()))?.optBoolean("ok") != true)
                    return false
                // Muse mengunggah lampiran dulu; tombol kirim yang ditekan terlalu cepat diabaikan.
                delay(6000)
            }
            if (!samePage(start) || !isSideChat()) {
                error = "Halaman berpindah dari obrolan sampingan grup, pesan tidak dikirim."
                return false
            }
            if (runScript(script("submit"))?.optBoolean("ok") != true) return false
            // Tombol kirim sudah ditekan: jangan laporkan gagal agar draf tidak terkirim dua kali.
            var anchor: Message? = null
            repeat(24) {
                if (anchor != null) return@repeat
                delay(500)
                anchor = readNow()?.firstOrNull { it.user && it.id.isNotEmpty() && it.id !in before }
            }
            if (anchor != null && !isSideChat()) anchor = null
            saveGroupChat(groupId, title, anchor)
            true
        } finally {
            sending = false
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
            // Di latar belakang tidak ada polling DOM; lanjut lagi saat aplikasi terlihat.
            if (!AppForeground.resumed) { delay(5000); continue }
            delay(when {
                sending || watching || working -> 1500L
                ready && onReply != null && !onlyQuota -> 5000L
                else -> 2500L
            })
            if (!loaded || switching) continue
            if (lastPage != generation) {
                watching = false
                previousReply = null
                seenApproval = false
                lastPage = generation
                nextQuota = 0
            }
            if (onPeers != null) runScript(peerScript)?.let(onPeers)
            if (!onlyQuota) autoApprove()
            val chat = if (onlyQuota) null else runScript(read)
            if (generation != lastPage || switching) continue
            if (chat?.optBoolean("ok") == true) captureAvatar()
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
                this@Session.working = working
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
                nextQuota = now + if (login) 120000 else 15000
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

/** Hasil sambung: `pending` berisi nama penerima yang masih menunggu konfirmasi pemilik. */
internal data class Linked(val message: String, val done: Boolean = false, val pending: String? = null)

private fun step(action: String) = JSONObject().put("do", action)

private fun JSONObject.text(key: String) = if (isNull(key)) null else optString(key).ifEmpty { null }

/** Konfirmasi di akun ketua atas nama penerima. */
internal suspend fun confirmPeer(leader: Session, name: String) =
    if (leader.connect(step("confirm").put("name", name)) != null) Linked("$name terhubung.", done = true)
    else Linked("Konfirmasi belum bisa ditekan. Buka Muse untuk memeriksa.")

/** Sekali tekan: tautan, persetujuan anggota, lalu konfirmasi ketua. Undangan yang sudah menunggu
 * sebelumnya bisa milik orang lain, jadi tidak dikonfirmasi otomatis. */
internal suspend fun connectPeers(leader: Session, member: Session): Linked {
    val failed = Linked("Belum berhasil. Buka Muse untuk menghubungkan secara manual.")
    val before = leader.connect(step("pending")) ?: return failed
    before.text("name")?.let { return Linked("$it sudah menerima undangan.", pending = it) }
    val link = leader.connect(step("link"))?.text("link")?.takeIf(invitePattern::matches) ?: return failed
    val found = member.connect(step("read"), link) ?: return failed
    if (found.optBoolean("connected")) return Linked("Sudah terhubung.", done = true)
    val name = found.text("name") ?: return failed
    member.connect(step("accept").put("name", name), null) ?: return failed
    val next = leader.connect(step("pending").put("wait", true))?.text("name") ?: return failed
    return confirmPeer(leader, next)
}

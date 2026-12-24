package id.ncholis.muse

import android.content.Context
import android.content.SharedPreferences
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.text.DateFormat
import java.time.Instant
import java.util.Date
import java.util.UUID

private data class Group(val id: String, val name: String, val members: List<String>, val roles: Map<String, String> = emptyMap())
@Composable
fun ColumnScope.Groups(prefs: SharedPreferences, accounts: List<Account>, active: String?, open: (String?) -> Unit) {
    var groups by remember {
        mutableStateOf(prefs.all.mapNotNull { (key, value) ->
            if (!key.startsWith("group-") || value !is String) return@mapNotNull null
            val data = JSONArray(value)
            val members = (1 until data.length()).map { data.getString(it) }
            val roles = JSONObject(prefs.getString("roles-$key", null) ?: "{}")
            Group(key, data.getString(0), members, members.associateWith { roles.optString(it) })
        })
    }
    var edit by remember { mutableStateOf<Group?>(null) }
    val current = groups.find { it.id == active }
    if (current == null) {
        Row(Modifier.padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Smart Group", Modifier.weight(1f), style = MaterialTheme.typography.headlineSmall)
            Button({ edit = Group("group-" + UUID.randomUUID(), "", emptyList()) }) { Text("Buat grup") }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(18.dp)) {
            if (groups.isEmpty()) item {
                Text("Siapa yang akan bekerja bersama?", style = MaterialTheme.typography.titleMedium)
                Text("Pilih 2–50 akun Muse, tentukan ketua, lalu beri setiap anggota peran.",
                    Modifier.padding(vertical = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (accounts.size < 2) item { Text("Masuk ke dua akun dan perbarui kuota di tab Akun.", Modifier.padding(vertical = 12.dp)) }
            itemsIndexed(groups, key = { _, it -> it.id }) { index, g ->
                Surface(onClick = { open(g.id) }, modifier = Modifier.rise(index).fillMaxWidth().padding(bottom = 14.dp), shape = RoundedCornerShape(26.dp)) {
                    Column {
                        val room = roomColor(g.members.first())
                        // Ketua berdiri paling depan dan paling besar.
                        Row(Modifier.fillMaxWidth().background(room, RoundedCornerShape(26.dp)).padding(18.dp, 16.dp),
                            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy((-10).dp)) {
                            g.members.take(4).forEachIndexed { i, id ->
                                accounts.find { it.id == id }?.let { AccountAvatar(it, size = if (i == 0) 82.dp else 62.dp, around = room) }
                            }
                            if (g.members.size > 4) Text("+${g.members.size - 4}", Modifier.padding(start = 20.dp),
                                style = MaterialTheme.typography.titleMedium)
                        }
                        Row(Modifier.padding(start = 18.dp, end = 8.dp, top = 12.dp, bottom = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(g.name, style = MaterialTheme.typography.titleLarge)
                                val people = g.members.map { id -> accounts.find { it.id == id }?.name ?: "Perlu masuk" }
                                Text("${people[0]} memimpin ${people.drop(1).take(3).joinToString(", ")}" +
                                    if (people.size > 4) " dan ${people.size - 4} lagi" else "",
                                    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            TextButton({ edit = g }) { Text("Atur") }
                        }
                    }
                }
            }
        }
    } else {
        BackHandler { open(null) }
        val leader = current.members.firstNotNullOfOrNull { id -> accounts.find { it.id == id } }
        key(current.id) {
            if (leader != null) GroupChat(current, leader, accounts.filter { it.id in current.members }) { open(null) }
            else {
                TextButton({ open(null) }) { Text("Semua grup") }
                Text("Masuk ke akun anggota dan perbarui kuota di tab Akun.", Modifier.padding(18.dp))
            }
        }
    }
    edit?.let { g ->
        var name by remember { mutableStateOf(g.name) }
        var members by remember { mutableStateOf(g.members.filter { id -> accounts.any { it.id == id } }) }
        var roles by remember { mutableStateOf(g.roles) }
        AlertDialog({ edit = null }, title = { Text("Anggota grup") }, text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                OutlinedTextField(name, { name = it.take(60) }, label = { Text("Nama grup") }, singleLine = true)
                Text("Pilih 2–50 akun yang terhubung.", Modifier.padding(vertical = 8.dp))
                accounts.forEach { a ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(a.id in members, { members = if (it) members + a.id else members - a.id },
                            enabled = a.id in members || members.size < 50)
                        Text(a.name, Modifier.weight(1f))
                        if (a.id == members.firstOrNull()) Text("Ketua")
                        else if (a.id in members) TextButton({ members = listOf(a.id) + (members - a.id) }) {
                            Text("Jadikan ketua")
                        }
                    }
                    if (a.id in members) {
                        OutlinedTextField(roles[a.id].orEmpty(), { roles = roles + (a.id to it.take(80)) },
                            label = { Text("Peran (opsional)") }, singleLine = true)
                    }
                }
            }
        }, confirmButton = { Button({
            val saved = Group(g.id, name.trim(), members, roles.filterKeys { it in members })
            prefs.edit().putString(g.id, JSONArray(listOf(saved.name) + members).toString())
                .putString("roles-${g.id}", JSONObject(saved.roles).toString()).apply()
            groups = groups.filterNot { it.id == g.id } + saved
            edit = null
        }, enabled = name.isNotBlank() && members.size in 2..50) { Text("Simpan") } },
            dismissButton = { TextButton({ edit = null }) { Text("Batal") } })
    }
}

// Muse bisa memakai nama kontak yang berbeda dari alias akun di perangkat.
internal data class PeerFile(val name: String, val thumb: String)
internal data class PeerMessage(val from: String, val mine: Boolean, val time: String, val text: String,
    val files: List<PeerFile> = emptyList(), val id: String = "", val contact: String = "")
internal data class PeerLog(val messages: List<PeerMessage>, val avatars: Map<String, String>)
private data class Upload(val name: String, val size: Int, val json: JSONObject)
/** Tombol yang ditawarkan Muse satu anggota; `title` kosong untuk saran balasan. */
private data class MuseCard(val account: Account, val title: String, val detail: String, val buttons: List<String>)

private const val uploadLimit = 15 * 1024 * 1024

private fun readUpload(context: Context, uri: Uri): Upload? = runCatching {
    val resolver = context.contentResolver
    val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
        if (it.moveToFirst()) it.getString(0) else null
    }.orEmpty().ifBlank { "berkas" }
    // Batas dibaca lebih satu byte agar berkas kebesaran ketahuan tanpa memuat seluruhnya.
    val bytes = resolver.openInputStream(uri)!!.use { input ->
        val out = ByteArrayOutputStream()
        val buffer = ByteArray(32768)
        while (out.size() <= uploadLimit) {
            val n = input.read(buffer)
            if (n < 0) break
            out.write(buffer, 0, n)
        }
        out.toByteArray()
    }
    Upload(name, bytes.size, JSONObject().put("name", name).put("type", resolver.getType(uri).orEmpty())
        .put("data", Base64.encodeToString(bytes, Base64.NO_WRAP)))
}.getOrNull()

private fun cards(account: Account, found: JSONObject): List<MuseCard> {
    fun texts(list: JSONArray?) = List(list?.length() ?: 0) { list!!.getString(it) }
    val approvals = found.optJSONArray("approvals") ?: JSONArray()
    val replies = texts(found.optJSONArray("replies"))
    return List(approvals.length()) {
        val a = approvals.getJSONObject(it)
        MuseCard(account, a.optString("title"), a.optString("detail"), texts(a.optJSONArray("buttons")))
    } + if (replies.isEmpty()) emptyList() else listOf(MuseCard(account, "", "", replies))
}

/** Semua anggota sekaligus: status dan balasan terakhirnya. Ketuk untuk membuka halamannya. */
@Composable
private fun MemberList(members: List<Pair<Account, Session>>, open: (String) -> Unit) {
    val seen = remember { mutableStateMapOf<String, JSONObject>() }
    LaunchedEffect(members) {
        while (true) {
            if (!AppForeground.resumed) { delay(5000); continue }
            members.forEach { (account, member) -> member.glance()?.let { seen[account.id] = it } }
            delay(8000)
        }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(members, key = { it.first.id }) { (account, _) ->
            val state = seen[account.id]
            val waiting = (state?.optJSONArray("approvals")?.length() ?: 0) > 0
            OutlinedCard(onClick = { open(account.id) }, modifier = Modifier.fillMaxWidth()) {
                Row(Modifier.padding(12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    AccountAvatar(account)
                    Column(Modifier.weight(1f)) {
                        Text(account.name, style = MaterialTheme.typography.titleSmall)
                        Text(when {
                            state == null -> "Memuat…"
                            waiting -> "Menunggu Anda"
                            state.optBoolean("working") -> "Sedang menulis"
                            else -> "Santai"
                        }, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                        val last = state?.optString("last").orEmpty()
                        if (last.isNotEmpty()) Text(last, style = MaterialTheme.typography.bodySmall,
                            maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

private fun millis(time: String) = runCatching { Instant.parse(time).toEpochMilli() }.getOrDefault(0L)

/** Urut menurut waktu. Pesan sendiri yang sama ke beberapa kontak tampil sekali saja. */
internal fun mergePeerLogs(logs: Collection<List<PeerMessage>>): List<PeerMessage> {
    val all = logs.flatten().sortedBy { millis(it.time) }
    return all.filterIndexed { i, m ->
        !m.mine || all.take(i).none {
            it.mine && it.text == m.text && it.files.map(PeerFile::name) == m.files.map(PeerFile::name) &&
                millis(m.time) - millis(it.time) < 60000
        }
    }
}

@Composable
private fun ColumnScope.GroupChat(group: Group, leader: Account, members: List<Account>, close: () -> Unit) {
    val context = LocalContext.current
    val host = context as MainActivity
    val scope = rememberCoroutineScope()
    val session = remember(leader.id) { Session(context, leader.id) {} }
    // Anggota lain butuh halaman sendiri agar tombol Muse-nya ikut tampil di kolom grup.
    // shortcut: hanya 10 halaman hidup agar HP tidak kehabisan memori; anggota ke-11 dan seterusnya tanpa tombol Muse.
    val others = remember { members.filter { it.id != leader.id }.take(9).map { it to Session(context, it.id) {} } }
    val faces = remember { mutableStateMapOf<String, String>() }
    val actions = remember { mutableStateMapOf<String, List<MuseCard>>() }
    var uploads by remember { mutableStateOf(emptyList<Upload>()) }
    var saving by remember { mutableStateOf<Pair<String, String>?>(null) }
    // Membaca transkrip dan mengirim sama-sama memindahkan halaman, jadi bergantian.
    val page = remember { Mutex() }
    var names by remember { mutableStateOf(host.peers[leader.id]?.names.orEmpty()) }
    var skip by remember { mutableStateOf(emptySet<String>()) }
    val logs = remember { host.peerLogs.getOrPut(group.id) { mutableStateMapOf() } }
    var pending by remember { mutableStateOf<Pair<String, Long>?>(null) }
    var sending by remember { mutableStateOf(false) }
    var linking by remember { mutableStateOf(false) }
    var linkMenu by remember { mutableStateOf(false) }
    var confirmName by remember { mutableStateOf<String?>(null) }
    var problem by remember { mutableStateOf("") }
    var draft by rememberSaveable(group.id) { mutableStateOf("") }
    /** Akun yang halaman Muse-nya sedang dibuka; null berarti chat grup. */
    var shown by remember { mutableStateOf<String?>(null) }
    val showMuse = shown != null
    val list = rememberLazyListState()
    val messages = mergePeerLogs(logs.values)
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { chosen ->
        scope.launch {
            val added = withContext(Dispatchers.IO) { chosen.take(5).mapNotNull { readUpload(context, it) } }
            val all = uploads + added.filter { it.size > 0 }
            if (all.size > 4 || all.sumOf { it.size } > uploadLimit) problem = "Maksimal 4 berkas, total 15 MB."
            else uploads = all
        }
    }
    val saver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { target ->
        val data = saving?.second
        saving = null
        if (target != null && data != null) scope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(target, "w")!!.use {
                        it.write(Base64.decode(data.substringAfter(";base64,"), Base64.DEFAULT))
                    }
                }.isSuccess
            }
            problem = if (ok) "" else "Gagal menyimpan berkas."
        }
    }
    fun download(m: PeerMessage, name: String) {
        scope.launch {
            problem = "Menyiapkan $name…"
            val data = page.withLock { session.peerFile(m, name) }
            if (data == null) problem = "Berkas belum bisa diambil. Coba lagi."
            else {
                problem = ""
                saving = name to data
                saver.launch(name)
            }
        }
    }
    fun press(card: MuseCard, label: String) {
        val target = if (card.account.id == leader.id) session
            else others.first { it.first.id == card.account.id }.second
        actions.remove(card.account.id)
        scope.launch {
            val click = JSONObject().put("title", card.title).put("label", label)
            if (page.withLock { target.actions(click) } == null) problem = "Tombol belum bisa ditekan. Buka Muse untuk memeriksa."
        }
    }
    fun link(waitingFor: String, work: suspend () -> Linked) {
        linking = true
        confirmName = null
        scope.launch {
            try {
                problem = "Menghubungkan $waitingFor… sekitar satu menit."
                val result = page.withLock {
                    work().also { if (it.done) names = emptyList() }
                }
                confirmName = result.pending
                problem = result.message
            } finally {
                linking = false
            }
        }
    }
    LaunchedEffect(session) { session.observe() }
    LaunchedEffect(shown) { others.find { it.first.id == shown }?.second?.observe() }
    LaunchedEffect(session, showMuse) {
        var turn = 0
        val everyone = listOf(leader to session) + others
        while (!showMuse) {
            if (!AppForeground.resumed) { delay(5000); continue }
            page.withLock {
                val found = if (names.isEmpty()) session.peerNames() else names
                if (found == null) problem = "Muse Network belum terbaca. Ketuk Buka Muse untuk memeriksa."
                else {
                    names = found
                    for (name in found) {
                        val log = session.peerChat(name)
                        if (log == null) problem = "Percakapan belum terbaca. Mencoba lagi…"
                        else {
                            logs[name] = log.messages
                            faces.putAll(log.avatars)
                            if (!linking && confirmName == null) problem = ""
                        }
                    }
                }
                // Satu anggota per giliran, agar halaman Muse tidak terus berpindah.
                if (turn++ % 3 == 0) {
                    val (account, member) = everyone[(turn - 1) / 3 % everyone.size]
                    val buttons = member.actions()
                    if (buttons == null) actions.remove(account.id) else actions[account.id] = cards(account, buttons)
                }
            }
            pending?.let { (_, since) ->
                if (logs.values.flatten().any { it.mine && millis(it.time) > since }) pending = null
            }
            delay(6000)
        }
    }
    val waiting = actions.values.flatten()
    LaunchedEffect(messages.size, pending, waiting.size) {
        val count = messages.size + waiting.size + if (pending != null) 1 else 0
        if (count > 0) list.animateScrollToItem(count - 1)
    }
    BackHandler(showMuse) { shown = null }
    Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        TextButton({ if (showMuse) shown = null else close() }) { Text(if (showMuse) "Kembali ke grup" else "Semua grup") }
        Text(group.name, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium,
            maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (!showMuse) TextButton({ shown = "" }) { Text("Tampilan Muse") }
    }
    if (showMuse) Row(Modifier.padding(horizontal = 16.dp).horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        FilterChip(shown == "", { shown = "" }, { Text("Semua") })
        (listOf(leader) + others.map { it.first }).forEach { account ->
            FilterChip(shown == account.id, { shown = account.id }, { Text(account.name) })
        }
    }
    // Kontak punya baris sendiri, supaya namanya tidak terjepit tombol di layar HP.
    if (!showMuse) Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        AccountAvatar(leader)
        Text(leader.name, Modifier.weight(1f).padding(start = 8.dp), style = MaterialTheme.typography.titleSmall,
            maxLines = 1, overflow = TextOverflow.Ellipsis)
        Box {
            TextButton({ linkMenu = true }, enabled = !linking && others.isNotEmpty()) { Text("Hubungkan") }
            DropdownMenu(linkMenu, { linkMenu = false }) {
                others.forEach { (account, member) ->
                    DropdownMenuItem({ Text(account.name) }, {
                        linkMenu = false
                        link(account.name) { connectPeers(session, member) }
                    })
                }
            }
        }
        TextButton({ host.peerMenu = PeerMenu(leader.id) }) { Text("Kontak") }
    }
    if (!showMuse) Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val phase by rememberInfiniteTransition(label = "Aliran").animateFloat(0f, 1f,
            infiniteRepeatable(tween(2000, easing = LinearEasing)), label = "Koneksi")
        val color = MaterialTheme.colorScheme.primary
        Canvas(Modifier.width(40.dp).height(8.dp)) {
            val y = size.height / 2
            drawLine(color, Offset(0f, y), Offset(size.width, y), 2.dp.toPx())
            drawCircle(color, 4.dp.toPx(), Offset(phase * size.width, y))
        }
        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            names.forEach { name ->
                FilterChip(name !in skip, { skip = if (name in skip) skip - name else skip + name }, { Text(name) },
                    leadingIcon = { Face(faces[name], name, 22) })
            }
            if (names.isEmpty()) Text("Membaca kontak…", style = MaterialTheme.typography.bodySmall)
        }
    }
    Box(Modifier.fillMaxWidth().weight(1f)) {
        others.forEach { (account, member) -> SessionPage(member, visible = shown == account.id) }
        SessionPage(session, visible = shown == leader.id)
        if (shown == "") MemberList(listOf(leader to session) + others) { shown = it }
        if (!showMuse) LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (messages.isEmpty() && pending == null) item {
                Text(if (names.isEmpty()) "Kontak Muse Network akan tampil di sini." else "Belum ada percakapan. Kirim pesan pertama.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            items(messages) { m ->
                Row(Modifier.animateItem().fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp,
                    if (m.mine) Alignment.End else Alignment.Start)) {
                    if (!m.mine) Face(faces[m.from], m.from, 32)
                    ChatBubble(m.mine, m.from, m.text,
                        runCatching { DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(millis(m.time))) }.getOrDefault(""),
                        m.files) { name -> download(m, name) }
                    if (m.mine) Face(avatars[leader.id] ?: faces[""], leader.name, 32)
                }
            }
            pending?.let { item {
                Box(Modifier.animateItem().fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
                    ChatBubble(true, "", it.first, "Diteruskan Muse…")
                }
            } }
            items(waiting) { card ->
                Row(Modifier.animateItem(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    AccountAvatar(card.account)
                    OutlinedCard(Modifier.widthIn(max = 300.dp)) {
                        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(card.account.name, style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary)
                            Text(card.title.ifEmpty { "Saran balasan di Muse" })
                            if (card.detail.isNotEmpty()) Text(card.detail, style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant)
                            card.buttons.forEach { label ->
                                OutlinedButton({ press(card, label) }) { Text(label) }
                            }
                        }
                    }
                }
            }
        }
    }
    if (showMuse) return
    if (problem.isNotEmpty()) Text(problem, Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.error)
    confirmName?.let { name ->
        TextButton({ link(name) { confirmPeer(session, name) } }, Modifier.padding(horizontal = 8.dp)) { Text("Konfirmasi $name") }
    }
    if (uploads.isNotEmpty()) Row(Modifier.padding(horizontal = 12.dp).horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        uploads.forEach { file -> InputChip(true, { uploads = uploads - file }, { Text("${file.name} ✕") }) }
    }
    Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        TextButton({ picker.launch(arrayOf("*/*")) }, enabled = !sending) { Text("Lampirkan") }
        OutlinedTextField(draft, { if (it.length <= 4000) draft = it }, Modifier.weight(1f), maxLines = 4,
            placeholder = { Text("Tulis pesan untuk grup") })
        val to = names.filterNot { it in skip }
        FilledTonalButton(enabled = !sending && (draft.isNotBlank() || uploads.isNotEmpty()) && to.isNotEmpty(), onClick = {
            val text = draft.trim()
            val files = uploads
            sending = true
            // Pesan langsung tampil; meneruskannya lewat Muse butuh beberapa detik.
            draft = ""
            uploads = emptyList()
            pending = (listOf(text) + files.map { "📎 ${it.name}" }).filter { it.isNotEmpty() }
                .joinToString("\n") to System.currentTimeMillis() - 5000
            scope.launch {
                try {
                    val payload = JSONArray(files.map { it.json })
                    if (page.withLock { session.sendToPeers(group.id, group.name, to, text, payload) }) problem = ""
                    else {
                        // Gagal: teks dan lampiran dikembalikan ke kolom tulis.
                        pending = null
                        if (draft.isEmpty()) draft = text
                        uploads = files
                        problem = session.error.ifEmpty { "Belum terkirim. Buka Muse untuk memeriksa." }
                    }
                } finally {
                    sending = false
                }
            }
        }) { Text(if (sending) "Mengirim…" else "Kirim") }
    }
}

@Composable
private fun Face(photo: String?, name: String, size: Int) {
    val image = remember(photo) { dataImage(photo) }
    Box(Modifier.size(size.dp).clip(CircleShape).background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center) {
        if (image != null) Image(image, name, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Text(name.take(1).uppercase(), style = MaterialTheme.typography.labelMedium)
    }
}

@Composable
private fun ChatBubble(mine: Boolean, from: String, text: String, time: String,
    files: List<PeerFile> = emptyList(), download: (String) -> Unit = {}) {
    Surface(Modifier.widthIn(max = 280.dp), shape = MaterialTheme.shapes.large,
        color = if (mine) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerHigh) {
        Column(Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
            if (!mine) Text(from, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
            if (text.isNotEmpty()) SelectionContainer { Text(text) }
            if (text.isNotEmpty()) {
                val clipboard = LocalClipboardManager.current
                TextButton({ clipboard.setText(AnnotatedString(text)) },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)) {
                    Text("Salin", style = MaterialTheme.typography.labelSmall)
                }
            }
            files.forEach { file ->
                val image = remember(file.thumb) { dataImage(file.thumb) }
                if (image != null) Image(image, file.name,
                    Modifier.padding(top = 6.dp).fillMaxWidth().heightIn(max = 220.dp).clickable { download(file.name) },
                    contentScale = ContentScale.Fit)
                TextButton({ download(file.name) }) { Text("Unduh ${file.name}") }
            }
            Text(time, Modifier.align(Alignment.End), style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

package id.ncholis.muse

import android.content.SharedPreferences
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.*
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

enum class Mode { Serentak, Tinjau, Estafet, TeamLeader, Network, Hybrid;
    val label get() = when (this) {
        TeamLeader -> "Team Leader"
        Network -> "Muse Network"
        else -> name
    }
}

fun groupPrompt(question: String, answers: List<String>, review: Boolean): String {
    if (answers.isEmpty()) return question
    val instruction = if (review) "Tinjau jawaban berikut dan susun jawaban akhir."
        else "Lanjutkan dan perbaiki jawaban sebelumnya."
    return question + "\n\n" + instruction + "\n\n" + answers.joinToString("\n\n") {
        it.take(6000).lineSequence().joinToString("\n") { line -> "> $line" }
    }
}

internal suspend fun <T> runGroup(mode: Mode, members: List<T>, question: String,
    networkInput: String = "", name: (T) -> String = { it.toString() }, role: (T) -> String = { "" },
    turn: suspend (T, String) -> String?): Boolean = coroutineScope {
    require(members.size in 2..3 && members.distinct().size == members.size)
    if (mode == Mode.Network) return@coroutineScope false
    suspend fun send(member: T, prompt: String): String? {
        ensureActive()
        val duty = role(member).trim()
        return turn(member, if (duty.isEmpty()) prompt else "Peranmu di grup ini: $duty.\n\n$prompt")
    }
    val first = members.first()
    if (mode == Mode.TeamLeader) {
        val team = members.drop(1)
        val roster = team.joinToString { name(it) + role(it).let { r -> if (r.isBlank()) "" else " ($r)" } }
        val plan = send(first, "$question\n\nSebagai ketua, buat rencana dan bagi tugas untuk $roster.")
            ?: return@coroutineScope false
        val tasks = team.map { member -> async {
            val task = "Kerjakan bagian ${name(member)} dari rencana ketua berikut."
            val quoted = plan.take(6000).lineSequence().joinToString("\n") { "> $it" }
            send(member, "$question\n\n$task\n$quoted")?.let { "${name(member)}: $it" }
        } }.awaitAll().filterNotNull()
        return@coroutineScope tasks.size == team.size &&
            send(first, groupPrompt(question, listOf("Rencana: $plan") + tasks, true)) != null
    }
    if (mode == Mode.Estafet) {
        var prior = emptyList<String>()
        for (member in members) {
            ensureActive()
            val answer = send(member, groupPrompt(question, prior, false)) ?: return@coroutineScope false
            prior = listOf(answer)
        }
        true
    } else {
        val prompt = if (mode == Mode.Hybrid) {
            if (networkInput.isBlank() || networkInput.length > 12000) return@coroutineScope false
            question + "\n\nMasukan Muse Network (kutipan):\n" +
                networkInput.lineSequence().joinToString("\n") { "> $it" }
        } else question
        val answers = members.map { async { send(it, prompt) } }.awaitAll().filterNotNull()
        ensureActive()
        answers.size == members.size && (mode == Mode.Serentak ||
            send(first, groupPrompt(prompt, answers, true)) != null)
    }
}

private data class Group(val id: String, val name: String, val members: List<String>, val roles: Map<String, String> = emptyMap())
private data class Result(val label: String, val text: String, val ok: Boolean = true, val member: String? = null, val summary: Boolean = false)

private suspend fun ask(session: Session, prompt: String): String? = withTimeoutOrNull(150000) {
    while (!session.ready && !session.needsLogin && !session.approval) delay(400)
    if (!session.ready || !session.switchChat(true)) return@withTimeoutOrNull null
    // Jangan pernah menulis ke obrolan yang dipulihkan Muse.
    delay(2500)
    if (!session.ready || session.messages.isNotEmpty() || !session.send(prompt)) return@withTimeoutOrNull null
    var previous = ""
    while (!session.needsLogin) {
        delay(1700)
        val message = session.messages.lastOrNull()
        if (session.ready && message != null && !message.user && message.text.isNotBlank()) {
            if (message.text == previous) return@withTimeoutOrNull previous
            previous = message.text
        }
    }
    null
}

private val Mode.description get() = when (this) {
    Mode.Serentak -> "Bandingkan jawaban mandiri dari setiap akun."
    Mode.Estafet -> "Teruskan jawaban ke anggota berikutnya untuk diperbaiki."
    Mode.Tinjau -> "Semua menjawab, lalu ketua meninjau hasilnya."
    Mode.TeamLeader -> "Ketua membagi tugas dan merangkum pekerjaan anggota."
    Mode.Network -> "Pilih kontak dan periksa draf di Muse sebelum mengirim."
    Mode.Hybrid -> "Bagikan kutipan ke seluruh tim untuk dirangkum ketua."
}

private fun SharedPreferences.groupMode(id: String): Mode {
    val saved = getString("mode-$id", null)
    return Mode.entries.find { it.name == saved } ?: Mode.Serentak
}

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
            Text("Smart Group", Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
            Button({ edit = Group("group-" + UUID.randomUUID(), "", emptyList()) }) { Text("Buat grup") }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(18.dp)) {
            if (groups.isEmpty()) item {
                Text("Siapa yang akan bekerja bersama?", style = MaterialTheme.typography.titleMedium)
                Text("Pilih 2–3 akun Muse, tentukan ketua, lalu beri setiap anggota peran.",
                    Modifier.padding(vertical = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (accounts.size < 2) item { Text("Masuk ke dua akun dan perbarui kuota di tab Akun.", Modifier.padding(vertical = 12.dp)) }
            items(groups, key = { it.id }) { g ->
                val mode = prefs.groupMode(g.id)
                Card(onClick = { open(g.id) }, modifier = Modifier.fillMaxWidth().padding(bottom = 14.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow)) {
                    Column(Modifier.padding(horizontal = 16.dp).padding(bottom = 16.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(mode.label, Modifier.weight(1f), style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.primary)
                            TextButton({ edit = g }) { Text("Atur") }
                        }
                        Text(g.name, style = MaterialTheme.typography.titleLarge)
                        Text(mode.description, Modifier.padding(top = 4.dp, bottom = 14.dp),
                            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        HorizontalDivider()
                        g.members.forEachIndexed { index, id ->
                            val a = accounts.find { it.id == id }
                            Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                if (a != null) AccountAvatar(a)
                                Column(Modifier.weight(1f)) {
                                    Text(a?.name ?: "Perlu masuk", style = MaterialTheme.typography.titleSmall)
                                    g.roles[id]?.takeIf { it.isNotBlank() }?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
                                }
                                if (index == 0) Text("Ketua", style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.primary)
                            }
                        }
                    }
                }
            }
        }
    } else {
        BackHandler { open(null) }
        key(current.id) { GroupRoom(current, accounts, prefs) { open(null) } }
    }
    edit?.let { g ->
        var name by remember { mutableStateOf(g.name) }
        var members by remember { mutableStateOf(g.members.filter { id -> accounts.any { it.id == id } }) }
        var roles by remember { mutableStateOf(g.roles) }
        AlertDialog({ edit = null }, title = { Text("Anggota grup") }, text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                OutlinedTextField(name, { name = it.take(60) }, label = { Text("Nama grup") }, singleLine = true)
                Text("Pilih 2–3 akun yang terhubung.", Modifier.padding(vertical = 8.dp))
                accounts.forEach { a ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(a.id in members, { members = if (it) members + a.id else members - a.id },
                            enabled = a.id in members || members.size < 3)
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
        }, enabled = name.isNotBlank() && members.size in 2..3) { Text("Simpan") } },
            dismissButton = { TextButton({ edit = null }) { Text("Batal") } })
    }
}

@Composable
private fun ColumnScope.GroupRoom(group: Group, accounts: List<Account>, prefs: SharedPreferences, close: () -> Unit) {
    val context = LocalContext.current
    val members = group.members.mapNotNull { id -> accounts.find { it.id == id } }
    val scope = rememberCoroutineScope()
    val modeKey = "mode-${group.id}"
    var mode by remember { mutableStateOf(prefs.groupMode(group.id)) }
    var networkTab by rememberSaveable(group.id) { mutableStateOf(mode == Mode.Network) }
    var peerDraft by rememberSaveable(group.id) { mutableStateOf("") }
    var source by rememberSaveable(group.id) { mutableStateOf<String?>(null) }
    var contact by rememberSaveable(group.id) { mutableStateOf<String?>(null) }
    val host = context as MainActivity
    val recipient = contact?.takeIf { name -> members.any { it.id == source && host.peers[it.id]?.names?.contains(name) == true } }
    var chooseMode by remember { mutableStateOf(false) }
    var networkInput by remember { mutableStateOf("") }
    var draft by rememberSaveable(group.id) { mutableStateOf("") }
    var job by remember { mutableStateOf<Job?>(null) }
    val running = job != null
    val results = remember { mutableStateListOf<Result>() }
    val export = rememberExport()
    val sessions = remember { mutableStateMapOf<String, Session>() }
    val answering = remember { mutableStateMapOf<String, Boolean>() }
    val seen = remember { mutableStateMapOf<String, Int>() }
    var detail by remember { mutableStateOf<Result?>(null) }
    var roundStart by remember { mutableIntStateOf(0) }
    var selected by remember { mutableStateOf<String?>(null) }
    var transcript by rememberSaveable(group.id) { mutableStateOf(false) }
    val opened = selected?.let { sessions[it] }
    val state = rememberLazyListState()
    val panels = rememberLazyListState()
    val approvals = sessions.filter { (id, session) -> answering[id] == true && session.approval }.keys.toSet()
    LaunchedEffect(approvals) {
        if (approvals.isNotEmpty()) alert(context, "${group.name} menunggu persetujuan anggota.", group.id)
    }
    LaunchedEffect(transcript, results.size) {
        if (transcript && results.isNotEmpty()) state.scrollToItem(results.lastIndex)
    }
    BackHandler(opened != null) { selected = null }
    Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        if (opened != null) TextButton({ selected = null }) { Text("Kembali ke grup") }
        else TextButton(close) { Text("Semua grup") }
        Text(members.find { it.id == selected }?.name ?: group.name, Modifier.weight(1f),
            style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (opened == null && results.isNotEmpty() && !running) TextButton({
            export(results.map { it.label to it.text })
        }) { Text("Ekspor") }
    }
    if (opened == null) {
        Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(!networkTab, {
                if (mode == Mode.Network) {
                    mode = Mode.Serentak
                    prefs.edit().putString(modeKey, mode.name).apply()
                }
                networkTab = false
            }, { Text("Workspace") })
            FilterChip(networkTab, { networkTab = true }, { Text("Muse Network") }, enabled = !running)
        }
        if (chooseMode) AlertDialog(onDismissRequest = { chooseMode = false },
            title = { Text("Cara kerja grup") },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    Mode.entries.filterNot { it == Mode.Network }.forEach { option ->
                        ListItem(headlineContent = { Text(option.label) }, supportingContent = { Text(option.description) },
                            leadingContent = { RadioButton(mode == option, onClick = null) },
                            modifier = Modifier.clickable {
                                mode = option
                                networkTab = false
                                prefs.edit().putString(modeKey, option.name).apply()
                                chooseMode = false
                            })
                    }
                    Text("Setiap kiriman grup otomatis membuka chat baru dan memakai kuota. Ekspor sebelum keluar agar hasil tersimpan.")
                }
            }, confirmButton = { TextButton({ chooseMode = false }) { Text("Tutup") } })
        val total = members.size + if (mode in listOf(Mode.TeamLeader, Mode.Tinjau, Mode.Hybrid)) 1 else 0
        if (!networkTab) Surface(Modifier.fillMaxWidth().padding(horizontal = 16.dp), shape = MaterialTheme.shapes.medium,
            color = MaterialTheme.colorScheme.primaryContainer) {
            Row(Modifier.padding(start = 14.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(mode.label, style = MaterialTheme.typography.titleSmall)
                    Text(if (running) "${results.drop(roundStart).count { it.ok && it.member != null }} dari $total selesai"
                        else mode.description, style = MaterialTheme.typography.bodySmall)
                }
                if (!running) TextButton({ chooseMode = true }) { Text("Ganti mode") }
            }
        }
        if (!networkTab) Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(!transcript, { transcript = false }, { Text("Anggota") })
            FilterChip(transcript, { transcript = true }, { Text("Percakapan") })
            results.lastOrNull()?.takeIf { it.summary && it.ok }?.let { final ->
                TextButton({ detail = final }) { Text("Hasil akhir") }
            }
        }
        if (members.size != group.members.size) Text("Ada anggota yang belum masuk.", Modifier.padding(12.dp))
        if (!running && !networkTab) Text("Hingga $total kiriman • Ekspor hasil sebelum keluar",
            Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    if (opened != null) {
        if (opened.error.isNotEmpty()) Text(opened.error, Modifier.padding(horizontal = 16.dp),
            color = MaterialTheme.colorScheme.error)
    }
    Box(Modifier.fillMaxWidth().weight(1f)) {
        sessions.forEach { (id, session) -> key(id) {
            SessionPage(session, visible = selected == id)
            LaunchedEffect(session) { session.observe() }
        } }
        if (opened == null && networkTab) {
            GroupConnections(members, host.peers, source, recipient) { account, name ->
                if (name == null) {
                    host.peerMenu = PeerMenu(account.id, members.map { it.id }, peerDraft)
                } else {
                    source = account.id
                    contact = name
                }
            }
        }
        if (opened == null && !networkTab && transcript) LazyColumn(Modifier.fillMaxSize(), state, contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            items(results.toList()) { result ->
                Column {
                    Text(result.label, color = if (result.ok) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error)
                    SelectionContainer { Text(result.text) }
                }
            }
        }
        if (opened == null && !networkTab && !transcript) LazyColumn(Modifier.fillMaxSize(), panels,
            contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            items(group.members, key = { it }) { id ->
                val account = members.find { it.id == id }
                val lastIndex = results.indexOfLast { it.member == id }
                val last = results.getOrNull(lastIndex)?.takeIf { lastIndex >= roundStart }
                val session = sessions[id]
                val fresh = last?.ok == true && lastIndex != seen[id]
                val reply = last?.takeIf { it.ok }
                val card = Modifier.fillMaxWidth().then(if (reply != null) Modifier.clickable {
                    seen[id] = lastIndex
                    detail = reply
                } else Modifier)
                Card(modifier = card, colors = CardDefaults.cardColors(
                    containerColor = if (answering[id] == true) MaterialTheme.colorScheme.secondaryContainer
                    else MaterialTheme.colorScheme.surfaceContainerLow)) {
                    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (account != null) AccountAvatar(account)
                            Text(account?.name ?: prefs.getString(id, "Anggota") ?: "Anggota", Modifier.weight(1f),
                                style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            if (session != null && (!running || session.approval)) TextButton({
                                if (reply != null) seen[id] = lastIndex
                                selected = id
                            }) { Text("Buka Muse") }
                        }
                        val role = listOfNotNull("Ketua".takeIf { id == group.members.first() },
                            group.roles[id]?.takeIf { it.isNotBlank() }).joinToString(" · ")
                        if (role.isNotEmpty()) Text(role, style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary)
                        HorizontalDivider()
                        val status = when {
                            account == null -> "Perlu masuk"
                            session?.approval == true -> "Perlu persetujuan"
                            answering[id] == true -> "Sedang menjawab"
                            running && lastIndex < roundStart -> "Menunggu giliran"
                            last == null -> "Belum ada jawaban"
                            !last.ok -> last.text
                            fresh -> "Balasan baru"
                            else -> "Jawaban tersedia"
                        }
                        Text(status, style = MaterialTheme.typography.bodySmall,
                            color = when {
                                session?.approval == true || last?.ok == false && !running -> MaterialTheme.colorScheme.error
                                fresh -> MaterialTheme.colorScheme.primary
                                else -> MaterialTheme.colorScheme.onSurfaceVariant
                            })
                        if (fresh && status != "Balasan baru") Text("Balasan baru", color = MaterialTheme.colorScheme.primary,
                            style = MaterialTheme.typography.labelSmall)
                        if (reply != null) SelectionContainer {
                            Text(reply.text, maxLines = 6, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        }
    }
    detail?.let { reply ->
        AlertDialog(onDismissRequest = { detail = null }, title = { Text(reply.label) },
            text = { SelectionContainer { Text(reply.text, Modifier.verticalScroll(rememberScrollState())) } },
            confirmButton = { TextButton({ detail = null }) { Text("Tutup") } })
    }
    if (opened != null) return
    if (networkTab && recipient != null) {
        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(members.first { it.id == source }.name + " → " + recipient, Modifier.weight(1f),
                style = MaterialTheme.typography.titleSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
            TextButton({ source?.let { host.groupVisit = PeerVisit(it, contact = recipient) } }) { Text("Buka di Muse") }
        }
    }
    if (!running && !networkTab && mode == Mode.Hybrid) {
        OutlinedTextField(networkInput, { if (it.length <= 12000) networkInput = it },
            Modifier.fillMaxWidth().padding(horizontal = 12.dp), maxLines = 2,
            label = { Text("Kutipan Network untuk semua anggota") })
    }
    if (running) {
        LinearProgressIndicator(Modifier.fillMaxWidth())
        TextButton({ job?.cancel() }) { Text("Hentikan putaran") }
    } else Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(if (networkTab) peerDraft else draft,
            { if (networkTab) peerDraft = it else draft = it }, Modifier.weight(1f), maxLines = 4,
            placeholder = { Text(if (networkTab) "Draf untuk kontak" else "Pesan grup") })
        val canSend = if (networkTab) recipient != null && peerDraft.isNotBlank()
            else draft.isNotBlank() && members.size == group.members.size && (mode != Mode.Hybrid || networkInput.isNotBlank())
        FilledTonalButton(enabled = canSend, onClick = {
            if (networkTab) {
                val name = recipient ?: return@FilledTonalButton
                copyPeerDraft(context, name, peerDraft)
                return@FilledTonalButton
            }
            val question = draft.trim()
            roundStart = results.size
            val shared = if (mode == Mode.Hybrid) networkInput.trim() else ""
            if (shared.isNotEmpty()) networkInput = ""
            results.add(Result("Anda · ${mode.label}", question + if (shared.isEmpty()) "" else "\n\nMasukan Network:\n$shared"))
            draft = ""
            job = scope.launch {
                try {
                    suspend fun turn(a: Account, prompt: String): String? {
                        val session = sessions.getOrPut(a.id) { Session(context, a.id) {} }
                        answering[a.id] = true
                        try {
                            val answer = ask(session, prompt)
                            val failure = if (session.approval) "Tinjau izin di Muse." else "Jawaban belum terkonfirmasi. Periksa Muse."
                            val final = a == members.first() && results.drop(roundStart).any { it.member == a.id }
                            val label = when {
                                final -> "Hasil akhir"
                                mode == Mode.TeamLeader && a == members.first() -> "Rencana"
                                else -> group.roles[a.id].orEmpty()
                            }
                            results.add(Result(a.name + if (label.isEmpty()) "" else " · $label",
                                answer ?: failure, answer != null, a.id, final))
                            return answer
                        } finally {
                            answering.remove(a.id)
                        }
                    }
                    val complete = runGroup(mode, members, question, shared, { it.name }, { group.roles[it.id].orEmpty() }, ::turn)
                    alert(context, if (complete) "${group.name} selesai menjawab."
                        else "Sebagian jawaban ${group.name} belum tersedia.", group.id)
                } catch (e: CancellationException) {
                    results.add(Result("Dihentikan", "Permintaan yang sudah terkirim dapat tetap berjalan di Muse.", false))
                    throw e
                } finally {
                    job = null
                }
            }
        }) { Text(if (networkTab) "Salin draf" else "Kirim") }
    }
}

// Nama kontak resmi bisa berbeda dari alias yang disimpan di perangkat.
@Composable
private fun GroupConnections(members: List<Account>, peers: Map<String, PeerState>,
    source: String?, contact: String?, manage: (Account, String?) -> Unit) {
    val colors = MaterialTheme.colorScheme
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp)) {
        item {
            Text("Peta koneksi", style = MaterialTheme.typography.titleLarge)
            Text("Pilih kontak, tulis tugas, lalu salin draf. Kirim lewat Buka di Muse. Animasi hanya menandai koneksi.",
                style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
        }
        items(members, key = { it.id }) { account ->
            val peer = peers[account.id]
            Column {
                Card(onClick = { manage(account, null) }, colors = CardDefaults.cardColors(containerColor = colors.primaryContainer)) {
                    Row(Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        AccountAvatar(account)
                        Column(Modifier.weight(1f)) {
                            Text(account.name, style = MaterialTheme.typography.titleMedium)
                            Text(if (peer?.pending == true) "Aktivitas baru" else peer?.status ?: "Belum diperiksa",
                                style = MaterialTheme.typography.bodySmall)
                        }
                        Text(if (peer?.names.isNullOrEmpty()) "Cek koneksi" else "Kelola", style = MaterialTheme.typography.labelLarge)
                    }
                }
                peer?.names?.forEachIndexed { i, name ->
                    val selected = source == account.id && name == contact
                    val transition = rememberInfiniteTransition(label = "Aliran")
                    val phase by transition.animateFloat(0f, 1f,
                        infiniteRepeatable(tween(2000, easing = LinearEasing)), label = "Koneksi")
                    Row(Modifier.height(IntrinsicSize.Min)) {
                        Canvas(Modifier.width(38.dp).fillMaxHeight()) {
                            val x = size.width / 2
                            val y = size.height * .58f
                            val bend = androidx.compose.ui.geometry.Offset(x, y)
                            drawLine(colors.primary, androidx.compose.ui.geometry.Offset(x, 0f),
                                androidx.compose.ui.geometry.Offset(x, if (i == peer.names.lastIndex) y else size.height), 2.dp.toPx())
                            drawLine(colors.primary, bend, androidx.compose.ui.geometry.Offset(size.width, y), 2.dp.toPx())
                            val distance = phase * (y + x)
                            val point = androidx.compose.ui.geometry.Offset(x + (distance - y).coerceAtLeast(0f), minOf(distance, y))
                            drawCircle(colors.primary, 4.dp.toPx(), point)
                            drawCircle(colors.surface, 2.dp.toPx(), point)
                        }
                        OutlinedCard(onClick = { manage(account, name) },
                            colors = CardDefaults.outlinedCardColors(containerColor = if (selected) colors.primaryContainer else colors.surface),
                            modifier = Modifier.padding(top = 10.dp).weight(1f)) {
                            Column(Modifier.fillMaxWidth().padding(12.dp)) {
                                Text(name, style = MaterialTheme.typography.titleSmall)
                                Text(if (selected) "Dipilih" else "Pilih kontak", style = MaterialTheme.typography.labelMedium, color = colors.primary)
                            }
                        }
                    }
                }
                peer?.events?.firstOrNull()?.let { Text(it, Modifier.padding(top = 8.dp),
                    style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis) }
            }
        }
    }
}

package id.ncholis.muse

import android.content.SharedPreferences
import androidx.activity.compose.BackHandler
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
import java.util.UUID

enum class Mode { Serentak, Tinjau, Estafet }

fun groupPrompt(question: String, answers: List<String>, review: Boolean): String {
    if (answers.isEmpty()) return question
    val instruction = if (review) "Tinjau jawaban berikut dan susun jawaban akhir."
        else "Lanjutkan dan perbaiki jawaban sebelumnya."
    return question + "\n\n" + instruction + "\n\n" + answers.joinToString("\n\n") {
        it.take(6000).lineSequence().joinToString("\n") { line -> "> $line" }
    }
}

internal suspend fun <T> runGroup(mode: Mode, members: List<T>, question: String,
    turn: suspend (T, String) -> String?): Boolean = coroutineScope {
    require(members.size in 2..3 && members.distinct().size == members.size)
    if (mode == Mode.Estafet) {
        var prior = emptyList<String>()
        for (member in members) {
            ensureActive()
            val answer = turn(member, groupPrompt(question, prior, false)) ?: return@coroutineScope false
            prior = listOf(answer)
        }
        true
    } else {
        val answers = members.map { async { turn(it, question) } }.awaitAll().filterNotNull()
        ensureActive()
        answers.size == members.size && (mode != Mode.Tinjau ||
            turn(members.first(), groupPrompt(question, answers, true)) != null)
    }
}

private data class Group(val id: String, val name: String, val members: List<String>)
private data class Result(val label: String, val text: String, val ok: Boolean = true, val member: String? = null)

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

@Composable
fun ColumnScope.Groups(prefs: SharedPreferences, accounts: List<Account>, active: String?, open: (String?) -> Unit) {
    var groups by remember {
        mutableStateOf(prefs.all.mapNotNull { (key, value) ->
            if (!key.startsWith("group-") || value !is String) return@mapNotNull null
            val data = JSONArray(value)
            Group(key, data.getString(0), (1 until data.length()).map { data.getString(it) })
        })
    }
    var edit by remember { mutableStateOf<Group?>(null) }
    val current = groups.find { it.id == active }
    if (current == null) {
        Row(Modifier.padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Grup", Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
            Button({ edit = Group("group-" + UUID.randomUUID(), "", emptyList()) }) { Text("Buat grup") }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(18.dp)) {
            if (groups.isEmpty()) item { Text("Bandingkan jawaban dua atau tiga akun Muse dalam satu putaran.") }
            if (accounts.size < 2) item { Text("Masuk ke dua akun dan perbarui kuota di tab Akun.", Modifier.padding(vertical = 12.dp)) }
            items(groups) { g ->
                ListItem(headlineContent = { Text(g.name) }, supportingContent = { Text("${g.members.size} anggota") },
                    trailingContent = { TextButton({ edit = g }) { Text("Atur") } },
                    modifier = Modifier.clickable { open(g.id) })
            }
        }
    } else {
        BackHandler { open(null) }
        key(current.id) { GroupRoom(current, accounts, prefs) { open(null) } }
    }
    edit?.let { g ->
        var name by remember { mutableStateOf(g.name) }
        var members by remember { mutableStateOf(g.members.filter { id -> accounts.any { it.id == id } }) }
        AlertDialog({ edit = null }, title = { Text("Anggota grup") }, text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                OutlinedTextField(name, { name = it.take(60) }, label = { Text("Nama grup") }, singleLine = true)
                Text("Pilih 2–3 akun yang terhubung.", Modifier.padding(vertical = 8.dp))
                accounts.forEach { a ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(a.id in members, { members = if (it) members + a.id else members - a.id },
                            enabled = a.id in members || members.size < 3)
                        Text(a.name)
                    }
                }
            }
        }, confirmButton = { Button({
            val saved = Group(g.id, name.trim(), members)
            prefs.edit().putString(g.id, JSONArray(listOf(saved.name) + members).toString()).apply()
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
    var mode by remember { mutableStateOf(Mode.Serentak) }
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
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Mode.entries.forEach { m -> FilterChip(mode == m, { mode = m }, { Text(m.name) }, enabled = !running) }
        }
        Row(Modifier.padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(!transcript, { transcript = false }, { Text("Anggota") })
            FilterChip(transcript, { transcript = true }, { Text("Percakapan") })
            TextButton({
                (context as MainActivity).peerMenu = PeerMenu(members.first().id, members.map { it.id }, draft)
            }, enabled = members.isNotEmpty() && !running) { Text("Muse Network") }
        }
        if (members.size != group.members.size) Text("Ada anggota yang belum masuk.", Modifier.padding(12.dp))
        Text(when (mode) {
            Mode.Serentak -> "Setiap akun menjawab sendiri."
            Mode.Tinjau -> "Akun pertama meninjau semua jawaban dalam satu kiriman tambahan."
            Mode.Estafet -> "Jawaban tiap akun diteruskan ke akun berikutnya."
        } + " Setiap kiriman membuka chat baru dan memakai kuota. Hasil lokal hanya tampil selama grup terbuka.",
            Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.bodySmall)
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
        if (opened == null && transcript) LazyColumn(Modifier.fillMaxSize(), state, contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            items(results.toList()) { result ->
                Column {
                    Text(result.label, color = if (result.ok) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error)
                    SelectionContainer { Text(result.text) }
                }
            }
        }
        if (opened == null && !transcript) LazyColumn(Modifier.fillMaxSize(), panels,
            contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            items(group.members, key = { it }) { id ->
                val account = members.find { it.id == id }
                val lastIndex = results.indexOfLast { it.member == id }
                val last = results.getOrNull(lastIndex)
                val session = sessions[id]
                val fresh = last?.ok == true && lastIndex != seen[id]
                val reply = last?.takeIf { it.ok }
                val card = Modifier.fillMaxWidth().then(if (reply != null) Modifier.clickable {
                    seen[id] = lastIndex
                    detail = reply
                } else Modifier)
                OutlinedCard(card) {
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
    if (running) {
        LinearProgressIndicator(Modifier.fillMaxWidth())
        TextButton({ job?.cancel() }) { Text("Hentikan putaran") }
    } else Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(draft, { draft = it }, Modifier.weight(1f), maxLines = 4, placeholder = { Text("Pesan grup") })
        TextButton(enabled = draft.isNotBlank() && members.size == group.members.size, onClick = {
            val question = draft.trim()
            roundStart = results.size
            results.add(Result("Anda", question))
            draft = ""
            job = scope.launch {
                try {
                    suspend fun turn(a: Account, prompt: String): String? {
                        val session = sessions.getOrPut(a.id) { Session(context, a.id) {} }
                        answering[a.id] = true
                        try {
                            val answer = ask(session, prompt)
                            val failure = if (session.approval) "Tinjau izin di Muse." else "Jawaban belum terkonfirmasi. Periksa Muse."
                            results.add(Result(a.name, answer ?: failure, answer != null, a.id))
                            return answer
                        } finally {
                            answering.remove(a.id)
                        }
                    }
                    val complete = runGroup(mode, members, question, ::turn)
                    alert(context, if (complete) "${group.name} selesai menjawab."
                        else "Sebagian jawaban ${group.name} belum tersedia.", group.id)
                } catch (e: CancellationException) {
                    results.add(Result("Dihentikan", "Permintaan yang sudah terkirim dapat tetap berjalan di Muse.", false))
                    throw e
                } finally {
                    job = null
                }
            }
        }) { Text("Kirim") }
    }
}

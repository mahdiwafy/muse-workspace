package id.ncholis.muse

import android.content.SharedPreferences
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.viewModels
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Close
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import java.util.UUID

class MainActivity : ComponentActivity() {
    internal val peers = mutableStateMapOf<String, PeerState>()
    internal var groupVisit by mutableStateOf<PeerVisit?>(null)
    internal var peerMenu by mutableStateOf<PeerMenu?>(null)
    val drafts by viewModels<Drafts>()
    private var openTarget by mutableStateOf<String?>(null)
    private var resumed by mutableStateOf(false)

    private fun readTarget(intent: Intent) {
        if (intent.action != OPEN_ACTIVITY) return
        openTarget = intent.data?.pathSegments?.singleOrNull()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        readTarget(intent)
    }

    override fun onResume() {
        super.onResume()
        resumed = true
    }

    override fun onPause() {
        resumed = false
        super.onPause()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) readTarget(intent)
        else openTarget = savedInstanceState.getString("open-target")
        enableEdgeToEdge()
        val prefs = getSharedPreferences("workspace", MODE_PRIVATE)
        prefs.cleanRemovedProfiles()
        MuseVpn.init(applicationContext, prefs)
        setContent {
            var dark by remember { mutableStateOf(prefs.getBoolean("dark", true)) }
            val colors = if (dark) darkColorScheme(
                secondaryContainer = Color(0xFF243D35), onSecondaryContainer = Color(0xFFBDF4E2),
                secondary = Color(0xFF83DDC1),
                primary = Color(0xFF83DDC1), onPrimary = Color(0xFF00382E),
                primaryContainer = Color(0xFF243D35), onPrimaryContainer = Color(0xFFBDF4E2),
                background = Color(0xFF161817), surface = Color(0xFF202321),
                surfaceContainerHigh = Color(0xFF22302C), outlineVariant = Color(0xFF35403C)
            ) else lightColorScheme(
                secondaryContainer = Color(0xFFDDF2E9), onSecondaryContainer = Color(0xFF005341),
                secondary = Color(0xFF00634F),
                primary = Color(0xFF00634F), primaryContainer = Color(0xFFDDF2E9),
                onPrimaryContainer = Color(0xFF005341), background = Color(0xFFF4F6F3),
                surface = Color.White, surfaceContainerHigh = Color.White, outlineVariant = Color(0xFFDEE5E0)
            )
            MaterialTheme(colorScheme = colors) {
                Surface(Modifier.fillMaxSize(), color = colors.background) {
                    Column(Modifier.safeDrawingPadding().imePadding()) { Workspace(prefs, dark, resumed, openTarget, { openTarget = null }) {
                        dark = !dark
                        prefs.edit().putBoolean("dark", dark).apply()
                    } }
                }
            }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        outState.putString("open-target", openTarget)
        super.onSaveInstanceState(outState)
    }
}

private class AccountChat(context: android.content.Context, prefs: SharedPreferences, id: String) {
    var quota by mutableStateOf(prefs.getString("quota-$id", "Memeriksa kuota…").orEmpty())
    val session = Session(context, id) {
        quota = it
        prefs.recordQuota(id, it)
    }
    val page = movableContentOf<Boolean> { visible -> SessionPage(session, visible = visible) }
}

@Composable
private fun ColumnScope.Workspace(prefs: SharedPreferences, dark: Boolean, resumed: Boolean,
    target: String?, consume: () -> Unit, toggle: () -> Unit) {
    val context = LocalContext.current
    val multi = remember { profilesAvailable() }
    var active by rememberSaveable { mutableStateOf<String?>(null) }
    var revision by remember { mutableIntStateOf(0) }
    val ids = remember(active, revision) { prefs.getStringSet("ids", emptySet()).orEmpty().sortedBy { prefs.getString(it, "") } }
    var adding by rememberSaveable { mutableStateOf(false) }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    var groupId by rememberSaveable { mutableStateOf<String?>(null) }
    var chats by remember { mutableStateOf(emptyMap<String, AccountChat>()) }
    var visit by remember { mutableStateOf<PeerVisit?>(null) }
    val activity = context as MainActivity
    val peers = activity.peers
    val holder = rememberSaveableStateHolder()
    val blocked = MuseVpn.blocked
    val visibleAccount = rememberUpdatedState(active.takeIf { resumed && !blocked })
    fun open(id: String) {
        val chat = chats[id] ?: AccountChat(context, prefs, id)
        // Pertahankan tiga chat terakhir agar balasan masih bisa terdeteksi saat berganti akun.
        chats = (chats - id).entries.toList().takeLast(2).associate { it.toPair() } + (id to chat)
        prefs.edit().putString("last", id).apply()
        active = id
    }
    LaunchedEffect(target, blocked) {
        if (target == null) return@LaunchedEffect
        if (target.startsWith("peers/") && target.removePrefix("peers/") in ids) {
            activity.peerMenu = PeerMenu(target.removePrefix("peers/"))
            consume()
            return@LaunchedEffect
        }
        val group = target.startsWith("group-") && prefs.contains(target)
        val account = target in ids && (multi || target == "default")
        if (group || account) {
            if (blocked) {
                active = null
                tab = 5
                return@LaunchedEffect
            }
            adding = false
            if (group) {
                active = null
                groupId = target
                tab = 2
            } else open(target)
        }
        consume()
    }
    LaunchedEffect(blocked, ids) {
        peers.keys.toList().filterNot { it in ids }.forEach { peers.remove(it) }
        chats = if (blocked) emptyMap() else chats.filterKeys { it in ids }
        if (blocked && active != null) {
            active = null
            tab = 5
        }
    }
    val current = active
    if (!blocked) activity.groupVisit?.let { request ->
        LaunchedEffect(request) {
            activity.groupVisit = null
            visit = request
            open(request.account)
        }
    }
    if (!blocked) activity.peerMenu?.let { menu ->
        val choices = ids.filter { (multi || it == "default") && (menu.members == null || it in menu.members) }
        PeerDialog(menu, choices.map { prefs.account(it) }, peers, { activity.peerMenu = null }) {
            activity.peerMenu = null
            visit = it
            open(it.account)
        }
    }
    if (!blocked) chats.forEach { (id, chat) -> key(id) {
        LaunchedEffect(chat) {
            chat.session.observe(onPeers = { snapshot ->
                val old = peers[id] ?: PeerState()
                val next = old.update(snapshot)
                peers[id] = next
                if (next.pending && !old.pending) alert(context, "Aktivitas baru di Muse Network · ${prefs.getString(id, "Muse")}", "peers/$id")
            }) { reply ->
                if (visibleAccount.value != id) {
                    prefs.edit().putString("unread-$id", reply).apply()
                    alert(context, "${prefs.getString(id, "Muse")} sudah membalas.", id)
                }
            }
        }
        if (id != current) Box(Modifier.size(1.dp)) { chat.page(false) }
    } }
    if (current != null && !blocked) {
        val chat = chats[current]
        if (chat == null) LaunchedEffect(current) { open(current) }
        else key(current) {
            LaunchedEffect(visit, chat.session.loading) {
                val request = visit ?: return@LaunchedEffect
                if (request.account != current || chat.session.loading) return@LaunchedEffect
                visit = null
                chat.session.openNetworkActivity(request)
            }
            val unread = prefs.getString("unread-$current", null)
            val hasReply = unread != null && chat.session.messages.any { it.id == unread }
            LaunchedEffect(resumed, unread, hasReply) {
                if (resumed && hasReply && unread == prefs.getString("unread-$current", null)) {
                    prefs.edit().remove("unread-$current").apply()
                }
            }
            Room(current, prefs, chat, ::open) { active = null }
        }
        return
    }
    val column = this
    holder.SaveableStateProvider("dashboard") {
        column.Dashboard(ids, prefs, multi, dark, toggle, tab, { tab = it },
            groupId, { groupId = it }, { revision++ }, { adding = true }, ::open)
    }
    if (adding) {
        var name by rememberSaveable { mutableStateOf("") }
        val duplicate = ids.any { prefs.getString(it, "").equals(name.trim(), true) }
        val valid = name.isNotBlank() && !duplicate
        fun create() {
            if (!valid) return
            val id = if (multi) UUID.randomUUID().toString() else "default"
            prefs.edit().putString(id, name.trim()).putString("last", id).putStringSet("ids", ids.toSet() + id).apply()
            adding = false
            open(id)
        }
        AlertDialog(onDismissRequest = { adding = false }, title = { Text("Tambah akun") },
            text = {
                OutlinedTextField(name, { name = it.take(48) }, singleLine = true,
                    isError = duplicate, label = { Text("Nama akun") },
                    placeholder = { Text("Misalnya, Pribadi") },
                    supportingText = { Text(if (duplicate) "Nama ini sudah dipakai." else "Nama ini hanya tampil di HP ini.") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                    keyboardActions = KeyboardActions(onNext = { create() }))
            },
            dismissButton = { TextButton({ adding = false }) { Text("Batal") } },
            confirmButton = { Button(enabled = valid, onClick = { create() }) { Text("Lanjut masuk") } })
    }
}

@Composable
private fun ColumnScope.Room(id: String, prefs: SharedPreferences, chat: AccountChat, switch: (String) -> Unit, close: () -> Unit) {
    val context = LocalContext.current
    val quota = chat.quota
    val session = chat.session
    val scope = rememberCoroutineScope()
    val drafts = (context as MainActivity).drafts
    val thread = session.thread
    var draft by remember(thread) { mutableStateOf(drafts.read(id, thread)) }
    var menu by remember { mutableStateOf(false) }
    var videoVpnNoticeDismissed by remember(prefs) { mutableStateOf(prefs.getBoolean("video-vpn-notice-dismissed", false)) }
    val busy = session.sending || session.switching
    val entries = remember { prefs.entries() }
    var transferring by remember { mutableStateOf(false) }
    var choosing by remember { mutableStateOf(false) }
    val accounts = remember {
        prefs.getStringSet("ids", emptySet()).orEmpty().filter { it == "default" || profilesAvailable() }
            .map { prefs.account(it) }.sortedBy { it.name.lowercase() }.sortedByDescending { it.pinned }
    }
    if (choosing) AlertDialog({ choosing = false }, title = { Text("Pilih akun chat") },
        text = {
            LazyColumn(Modifier.heightIn(max = 360.dp)) {
                items(accounts, key = { it.id }) { account ->
                    Row(Modifier.fillMaxWidth().clickable {
                        choosing = false
                        if (account.id != id) switch(account.id)
                    }.padding(vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        AccountAvatar(account)
                        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                            Text(account.name, style = MaterialTheme.typography.titleMedium)
                            Text(if (account.id == id) quota else account.quota, style = MaterialTheme.typography.bodySmall)
                        }
                        if (account.id == id) Text("Aktif", color = MaterialTheme.colorScheme.primary)
                    }
                }
            }
        }, confirmButton = { TextButton({ choosing = false }) { Text("Tutup") } })
    val updateDraft: (String) -> Unit = remember(id, thread) {
        { value ->
            draft = value
            drafts.write(id, thread, value)
        }
    }
    if (transferring) {
        val targets = remember {
            prefs.getStringSet("ids", emptySet()).orEmpty().filter { it != id && (it == "default" || profilesAvailable()) }
                .map { prefs.account(it) }.filter { it.percent != null }
        }
        ContinueDialog(targets, remember { contextDraft(session.messages) }, { transferring = false }) { dest, text ->
            drafts.pending = dest to text
            switch(dest)
        }
    }
    AttachmentPicker(session)
    val downloadStatus = MediaDownloadPicker(session)
    val export = rememberExport()
    BackHandler { if (!busy) close() }
    val colors = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    Surface {
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = close, enabled = !busy) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Kembali ke akun") }
            Column(Modifier.weight(1f).clickable(enabled = accounts.size > 1 && !busy) { choosing = true }
                .padding(horizontal = 6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(prefs.getString(id, "").orEmpty(), Modifier.weight(1f, fill = false), style = type.titleMedium,
                        fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (accounts.size > 1) Icon(Icons.Default.ArrowDropDown, "Ganti akun chat")
                }
                Text(when {
                    session.openingActivity -> "Membuka Muse Network…"
                    session.switching -> "Membuka obrolan…"
                    session.sending -> "Memproses…"
                    session.loading -> "Menghubungkan…"
                    session.needsLogin -> "Masuk ke Muse"
                    session.status == "Terhubung" -> quota + if (MuseVpn.active) " · VPN" else ""
                    else -> session.status
                }, style = type.bodySmall, color = colors.onSurfaceVariant)
            }
            if (session.original && (session.ready || session.messages.isNotEmpty())) {
                TextButton({ session.original = false }, enabled = !busy) { Text("Chat teks") }
            } else if (!session.original) {
                IconButton({ scope.launch { session.switchChat(true) } }, enabled = !busy && session.ready) {
                    Icon(Icons.Default.Add, "Obrolan baru")
                }
            }
            Box {
                IconButton({ menu = true }, enabled = !busy) { Icon(Icons.Default.MoreVert, "Menu obrolan") }
                DropdownMenu(menu, { menu = false }) {
                    if (!session.original) DropdownMenuItem({ Text("Lihat halaman Muse") }, {
                        menu = false
                        session.original = true
                    })
                    if (!session.needsLogin && (session.ready || session.messages.isNotEmpty())) {
                        DropdownMenuItem({ Text("Ekspor ${session.messages.size} pesan ke Markdown") }, {
                            menu = false
                            export(session.messages.map { (if (it.user) "Anda" else "Muse") to it.text })
                        }, enabled = session.messages.isNotEmpty())
                        DropdownMenuItem({ Text("Lanjut di akun lain") }, {
                            menu = false
                            transferring = true
                        }, enabled = session.messages.isNotEmpty())
                        listOf("Obrolan baru", "Obrolan utama").forEachIndexed { i, label ->
                            DropdownMenuItem({ Text(label) }, {
                                menu = false
                                scope.launch { session.switchChat(i == 0) }
                            }, enabled = session.ready)
                        }
                    }
                    DropdownMenuItem({ Text("Muse Network") }, {
                        menu = false
                        context.peerMenu = PeerMenu(id)
                    }, enabled = !busy && !session.loading && !session.needsLogin && !session.openingActivity)
                    DropdownMenuItem({ Text("Muat ulang") }, { menu = false; session.page.reload() })
                }
            }
        }
    }
    if (session.loading || busy || downloadStatus != null) LinearProgressIndicator(Modifier.fillMaxWidth()) else HorizontalDivider()
    if (downloadStatus != null) Text(downloadStatus,
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        color = colors.onSurfaceVariant, style = type.bodySmall)
    if (!videoVpnNoticeDismissed && !session.loading && !session.needsLogin && !MuseVpn.active) {
        Surface(color = colors.secondaryContainer, contentColor = colors.onSecondaryContainer) {
            Row(Modifier.fillMaxWidth().padding(start = 14.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Pembuatan video di Muse perlu VPN. Gunakan VPN Muse Workspace atau VPN lain yang mencakup aplikasi ini.",
                    Modifier.weight(1f).padding(vertical = 10.dp), style = type.bodySmall)
                IconButton({
                    prefs.edit().putBoolean("video-vpn-notice-dismissed", true).apply()
                    videoVpnNoticeDismissed = true
                }) { Icon(Icons.Default.Close, "Tutup pengingat VPN video") }
            }
        }
    }
    if (session.error.isNotEmpty()) Row(verticalAlignment = Alignment.CenterVertically) {
        Text(session.error, Modifier.weight(1f).padding(12.dp), color = colors.error, style = type.bodyMedium)
        IconButton({ session.error = "" }) { Icon(Icons.Default.Close, "Tutup pemberitahuan") }
    }
    Box(Modifier.weight(1f).fillMaxWidth()) {
        chat.page(session.original)
        if (session.loading && session.error.isEmpty()) {
            Box(Modifier.fillMaxSize().background(colors.background), contentAlignment = Alignment.Center) {
                Text("Membuka Muse…", color = colors.onSurfaceVariant)
            }
        }
        if (!session.original) {
            val state = rememberLazyListState()
            val rows = session.messages
            LaunchedEffect(thread, rows.lastOrNull()?.id) {
                if (rows.isNotEmpty() && (state.firstVisibleItemIndex == 0 ||
                        (state.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0) >= rows.lastIndex - 1))
                    state.scrollToItem(rows.lastIndex)
            }
            Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
                LazyColumn(Modifier.weight(1f).fillMaxWidth(), state, contentPadding = PaddingValues(18.dp),
                    verticalArrangement = Arrangement.spacedBy(18.dp)) {
                    if (rows.isEmpty() && session.ready) item { Text("Mulai percakapan dengan Muse.") }
                    items(rows) { message ->
                        Row(Modifier.fillMaxWidth(), horizontalArrangement =
                            if (message.user) Arrangement.End else Arrangement.Start) {
                            if (message.user) {
                                Surface(Modifier.widthIn(max = 294.dp), shape = RoundedCornerShape(18.dp, 18.dp, 4.dp, 18.dp),
                                    color = colors.primaryContainer) {
                                    SelectionContainer { Text(message.text, Modifier.padding(14.dp, 10.dp)) }
                                }
                            } else {
                                Column {
                                    Text("Muse", style = type.labelLarge, color = colors.primary)
                                    SelectionContainer { Text(message.text, Modifier.padding(top = 5.dp)) }
                                }
                            }
                        }
                    }
                }
                val canInsert = !busy && thread.isNotBlank()
                drafts.pending?.takeIf { it.first == id }?.let { (_, text) ->
                    Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("Konteks dari akun lain", Modifier.weight(1f), style = type.bodySmall)
                        TextButton({
                            updateDraft(if (draft.isBlank()) text else draft + "\n\n" + text)
                            drafts.pending = null
                        }, enabled = canInsert) { Text("Sisipkan") }
                        IconButton({ drafts.pending = null }) { Icon(Icons.Default.Close, "Buang konteks") }
                    }
                }
                key(thread) { Shortcuts(entries, draft, canInsert, updateDraft) }
                Surface(Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    shape = RoundedCornerShape(24.dp), color = colors.background,
                    border = BorderStroke(1.dp, colors.outlineVariant)) {
                    Row(Modifier.fillMaxWidth().padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
                        IconButton({ scope.launch { session.attach(draft) } }, enabled = session.ready && !busy) {
                            Icon(Icons.Default.Add, "Lampirkan foto atau berkas")
                        }
                        BasicTextField(draft, updateDraft, Modifier.weight(1f).padding(vertical = 10.dp).semantics { contentDescription = "Pesan" },
                            textStyle = type.bodyLarge.copy(color = colors.onBackground),
                            cursorBrush = SolidColor(colors.primary), maxLines = 5,
                            enabled = !busy && thread.isNotBlank(),
                            decorationBox = { field ->
                                if (draft.isEmpty()) Text("Tulis pesan", color = colors.onSurfaceVariant)
                                field()
                            })
                        FilledIconButton(enabled = draft.isNotBlank() && session.ready && !busy,
                            onClick = {
                                scope.launch {
                                    session.error = ""
                                    if (session.send(draft)) {
                                        draft = ""
                                        drafts.write(id, thread, "")
                                    } else if (session.error.isEmpty()) session.error = "Pengiriman belum pasti. Periksa halaman Muse sebelum mencoba lagi."
                                }
                            }) { Icon(Icons.AutoMirrored.Filled.Send, "Kirim") }
                    }
                }
            }
        }
    }
}

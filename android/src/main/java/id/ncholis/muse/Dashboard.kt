package id.ncholis.muse

import android.content.SharedPreferences
import android.text.format.DateUtils
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.*
import androidx.compose.ui.viewinterop.AndroidView
import kotlinx.coroutines.delay
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

data class Account(val id: String, val name: String, val tags: String, val pinned: Boolean,
                   val quota: String, val extra: Int, val reset: String, val time: Long, val stale: Boolean = false) {
    val percent = if (quota == "Tanpa batas") 100 else quota.removePrefix("Sisa ").removeSuffix("%")
        .toIntOrNull()?.takeIf { it in 0..100 }
    val login = quota == "Perlu masuk"
}

fun bestAccount(accounts: List<Account>): Account? {
    val known = accounts.filter { it.percent != null && !it.stale }
    return known.filter { it.percent!! > 0 }.maxByOrNull { it.percent!! }
        ?: known.filter { it.extra in 0..99 }.minByOrNull { it.extra }
}

fun SharedPreferences.account(id: String) = Account(
    id, getString(id, "").orEmpty(), getString("tags-$id", "").orEmpty(),
    getBoolean("pin-$id", false), getString("quota-$id", "Belum diperiksa").orEmpty(),
    getInt("extra-$id", -1), getString("reset-$id", "").orEmpty(), getLong("time-$id", 0), getBoolean("stale-$id", false)
)

@Composable
fun ColumnScope.Dashboard(ids: List<String>, prefs: SharedPreferences, multi: Boolean,
    dark: Boolean, toggle: () -> Unit, tab: Int, showTab: (Int) -> Unit,
    groupId: String?, openGroup: (String?) -> Unit,
    refreshed: () -> Unit, add: () -> Unit, open: (String) -> Unit) {
    val c = MaterialTheme.colorScheme
    val t = MaterialTheme.typography
    var query by rememberSaveable { mutableStateOf("") }
    var filter by rememberSaveable { mutableIntStateOf(0) }
    var sorted by rememberSaveable { mutableStateOf(false) }
    var expanded by rememberSaveable { mutableStateOf<String?>(null) }
    var revision by remember { mutableIntStateOf(0) }
    val all = remember(ids, revision) { ids.map { prefs.account(it) } }
    val usable = all.filter { multi || it.id == "default" }
    var unread by remember(ids) { mutableStateOf(ids.filter { prefs.contains("unread-$it") }.toSet()) }
    DisposableEffect(prefs, ids) {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
            if (key == null || key.startsWith("unread-")) unread = ids.filter { prefs.contains("unread-$it") }.toSet()
        }
        prefs.registerOnSharedPreferenceChangeListener(listener)
        onDispose { prefs.unregisterOnSharedPreferenceChangeListener(listener) }
    }
    val drafts = (LocalContext.current as MainActivity).drafts
    val best = bestAccount(usable)
    val last = usable.find { it.id == prefs.getString("last", null) } ?: best ?: usable.firstOrNull()
    val chatTarget = last?.takeIf { it.id in unread } ?: usable.firstOrNull { it.id in unread } ?: last
    val accent = if (dark) Color(0xFFFF945F) else Color(0xFFAE400E)
    var queue by remember { mutableStateOf(emptyList<String>()) }
    var failed by remember { mutableIntStateOf(0) }
    val blocked = MuseVpn.blocked
    LaunchedEffect(blocked) { if (blocked) queue = emptyList() }
    val updating = queue.firstOrNull()?.takeUnless { blocked }
    if (updating != null) key(updating) {
        RefreshAccount(updating, prefs) { success ->
            if (!success) failed++
            revision++
            queue = queue.drop(1)
        }
    }
    BackHandler(tab != 0) { showTab(0) }
    Row(Modifier.padding(start = 20.dp, end = 12.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Canvas(Modifier.size(28.dp)) {
            repeat(3) {
                val x = size.width * it * .36f
                val y = size.height * if (it == 1) .16f else .32f
                drawPath(Path().apply {
                    moveTo(x, size.height * .9f)
                    lineTo(x, y)
                    lineTo(x + size.width * .22f, y - size.height * .16f)
                    lineTo(x + size.width * .22f, size.height * .9f)
                    close()
                }, Color(0xFFFF895B))
            }
        }
        Spacer(Modifier.width(10.dp))
        Text(buildAnnotatedString {
            withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append("Muse") }
            append(" Workspace")
        }, Modifier.weight(1f), style = t.titleMedium)
        IconButton(onClick = toggle) {
            Canvas(Modifier.size(22.dp).semantics { contentDescription = if (dark) "Tema terang" else "Tema gelap" }) {
                drawCircle(c.onBackground, size.width * .2f, style = androidx.compose.ui.graphics.drawscope.Stroke(1.6.dp.toPx()))
                repeat(8) {
                    val angle = PI * it / 4
                    val d = Offset(cos(angle).toFloat(), sin(angle).toFloat()) * size.width
                    drawLine(c.onBackground, center + d * .34f, center + d * .46f, 1.6.dp.toPx())
                }
            }
        }
    }
    val connected = usable.filter { it.percent != null }
    if (blocked && tab in listOf(2, 4)) {
        Column(Modifier.weight(1f).padding(20.dp)) {
            Text("Sambungkan VPN untuk membuka Muse.", style = t.titleMedium)
            TextButton({ showTab(5) }) { Text("Atur VPN") }
        }
    } else if (tab == 2) {
        Groups(prefs, connected, groupId, openGroup)
    } else if (tab == 3) {
        Skills(prefs)
    } else if (tab == 4) {
        Tasks(connected, open)
    } else if (tab == 5) {
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp)) {
            Text("Pengaturan", style = t.headlineSmall, fontWeight = FontWeight.Bold)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Tema gelap", Modifier.weight(1f))
                Switch(dark, { toggle() })
            }
            HorizontalDivider()
            VpnSettings()
            HorizontalDivider()
            AlertsSetting(prefs)
            HorizontalDivider()
            Backup(prefs, refreshed)
            HorizontalDivider()
            Text("Muse Workspace untuk Android", Modifier.padding(top = 20.dp), style = t.titleMedium)
            UpdateSettings()
            Text("Sesi akun disimpan di HP ini. Untuk keluar, buka menu akun di halaman Muse.",
                Modifier.padding(top = 12.dp), style = t.bodyMedium)
        }
    } else {
        Row(Modifier.padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Akun", style = t.titleLarge, fontWeight = FontWeight.Bold)
            Text("  " + ids.size, Modifier.weight(1f), color = c.onSurfaceVariant)
            if (!blocked && usable.isNotEmpty()) IconButton(onClick = {
                if (queue.isEmpty()) {
                    failed = 0
                    queue = usable.map { it.id }
                } else queue = emptyList()
            }) {
                if (updating == null) Icon(Icons.Default.Refresh, "Perbarui semua kuota")
                else Icon(Icons.Default.Close, "Hentikan pembaruan")
            }
            if (multi || ids.isEmpty()) Button({ if (blocked) showTab(5) else add() }, shape = RoundedCornerShape(9.dp),
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF205F50), contentColor = Color.White),
                contentPadding = PaddingValues(horizontal = 14.dp)) {
                Icon(Icons.Default.Add, null, Modifier.size(20.dp))
                Text(" Tambah")
            }
        }
        if (updating != null) LinearProgressIndicator(Modifier.fillMaxWidth())
        if (failed > 0) Text("$failed akun gagal diperbarui. Data lama tetap ditampilkan.",
            Modifier.padding(horizontal = 18.dp), style = t.bodySmall, color = c.error)
        val labels = listOf("Semua akun", "Terhubung", "Perlu masuk", "Disematkan")
        val visible = all.filter {
            (it.name + " " + it.tags).contains(query.trim(), true) && when(filter) {
                1 -> it.percent != null
                2 -> it.login
                3 -> it.pinned
                else -> true
            }
        }.sortedByDescending { if (sorted) it.percent ?: -1 else if (it.pinned) 1 else 0 }
        val state = rememberLazyListState()
        val recent = prefs.getString("last", null)
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state, contentPadding = PaddingValues(10.dp, 8.dp)) {
            if (blocked) item {
                TextButton({ showTab(5) }) { Text("VPN terputus · Atur koneksi", color = c.error) }
            }
            if (ids.size > 1 || query.isNotEmpty() || filter != 0) item {
                OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    singleLine = true, shape = RoundedCornerShape(10.dp),
                    colors = OutlinedTextFieldDefaults.colors(unfocusedContainerColor = c.surface, unfocusedBorderColor = c.outlineVariant),
                    leadingIcon = { Icon(Icons.Default.Search, null) },
                    trailingIcon = { if (query.isNotEmpty()) IconButton({ query = "" }) { Icon(Icons.Default.Close, "Hapus pencarian") } },
                    placeholder = { Text("Cari akun atau tag") })
                Row(Modifier.fillMaxWidth().padding(6.dp, 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    var menu by remember { mutableStateOf(false) }
                    Box(Modifier.weight(1f)) {
                        TextButton({ menu = true }) {
                            Text(labels[filter], color = if (filter == 0) c.onSurfaceVariant else c.primary)
                            Icon(Icons.Default.ArrowDropDown, null, tint = c.onSurfaceVariant)
                        }
                        DropdownMenu(menu, { menu = false }) {
                            labels.forEachIndexed { i, label ->
                                DropdownMenuItem({ Text(label) }, { filter = i; menu = false })
                            }
                        }
                    }
                    TextButton({ sorted = !sorted }, shape = RoundedCornerShape(8.dp),
                        colors = ButtonDefaults.textButtonColors(containerColor = if (sorted) c.primaryContainer else Color.Transparent)) {
                        Text(if (sorted) "↓  Sisa kuota" else "↕  Sisa kuota")
                    }
                }
            }
            if (filter != 0 || query.isNotBlank()) item {
                Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("${visible.size} dari ${ids.size} akun", Modifier.weight(1f), style = t.bodySmall)
                    TextButton({ filter = 0; query = "" }) { Text("Tampilkan semua") }
                }
            }
            if (visible.isEmpty()) item {
                Text(if (ids.isEmpty()) "Ketuk Tambah untuk masuk ke akun Muse pertama." else "Tidak ada akun yang cocok.",
                    Modifier.padding(16.dp), color = c.onSurfaceVariant)
            }
            items(visible, key = { it.id }) { a ->
                AccountRow(a, expanded == a.id, a in usable, updating == a.id, accent, recent == a.id, a.id in unread,
                    { expanded = if (expanded == a.id) null else a.id },
                    { queue = emptyList(); if (blocked) showTab(5) else open(a.id) },
                    { name, tags, pinned ->
                        prefs.edit().putString(a.id, name).putString("tags-"+a.id, tags)
                            .putBoolean("pin-"+a.id, pinned).apply()
                        revision++
                    }, all, updating == null, !blocked && a in usable && updating == null,
                    { failed = 0; queue = listOf(a.id) },
                    { prefs.affectedGroups(a.id) },
                    {
                        prefs.removeAccount(a.id, drafts)
                        expanded = null
                        query = ""
                        filter = 0
                        failed = 0
                        refreshed()
                    })
            }
        }
        HorizontalDivider(Modifier.padding(horizontal = 18.dp))
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            if (best != null && usable.size > 1) OutlinedButton({ queue = emptyList(); if (blocked) showTab(5) else open(best.id) },
                Modifier.weight(1f, fill = false), enabled = updating == null,
                shape = RoundedCornerShape(9.dp), border = BorderStroke(1.dp, c.outlineVariant)) {
                Text("ϟ  ", color = accent, style = t.titleLarge)
                Text("Akun terbaik", color = c.onSurface)
            } else Spacer(Modifier.weight(1f))
            TextButton({ showTab(5) }) {
                Text(MuseVpn.label, color = if (blocked) c.error else c.primary)
            }
        }
    }
    Surface {
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
            listOf("Akun", "Chat", "Grup", "Skills", "Tugas", "Setelan").forEachIndexed { i, title ->
                val ink = if (i == tab) accent else c.onSurfaceVariant
                Column(Modifier.weight(1f).clickable(enabled = i != 1 || chatTarget != null) {
                    if (i == 1 && chatTarget != null) {
                        queue = emptyList()
                        if (blocked) showTab(5) else open(chatTarget.id)
                    } else {
                        queue = emptyList()
                        showTab(i)
                    }
                }.padding(vertical = 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    BadgedBox(badge = {
                        if (i == 1 && unread.isNotEmpty()) Badge {
                            Text(unread.size.toString(), Modifier.semantics { contentDescription = "${unread.size} akun belum dibaca" })
                        }
                    }) {
                        Icon(listOf(Icons.AutoMirrored.Filled.List, Icons.Default.Email, Icons.Default.Person, Icons.Default.Star, Icons.Default.CheckCircle, Icons.Default.Settings)[i], null, tint = ink)
                    }
                    Text(title, style = t.labelSmall, color = ink)
                }
            }
        }
    }
}

@Composable
private fun RefreshAccount(id: String, prefs: SharedPreferences, done: (Boolean) -> Unit) {
    val context = LocalContext.current
    val session = remember {
        Session(context, id) {
            val ok = it != "Kuota belum terbaca"
            prefs.recordQuota(id, it)
            done(ok)
        }
    }
    AndroidView({ session.page }, Modifier.size(1.dp), onRelease = { it.stopLoading(); it.destroy() },
        update = { it.visibility = android.view.View.INVISIBLE })
    LaunchedEffect(session) { session.observe(onlyQuota = true) }
    LaunchedEffect(session) { delay(30000); prefs.recordQuota(id, "Kuota belum terbaca"); done(false) }
}

@Composable
fun AccountAvatar(a: Account, unread: Boolean = false) {
    val c = MaterialTheme.colorScheme
    val t = MaterialTheme.typography
    val percent = a.percent
    val palette = listOf(0xFFD5E8ED, 0xFFCDE6DA, 0xFFF7DCC6, 0xFFEED8E1, 0xFFF9E9BE)
    Box {
        Box(Modifier.size(42.dp).background(Color(palette[Math.floorMod(a.id.hashCode(), palette.size)]),
            RoundedCornerShape(12.dp)), contentAlignment = Alignment.Center) {
            Text(a.name.split(Regex("\\s+")).take(2).joinToString("") { it.take(1) }.uppercase(),
                color = Color(0xFF24423C), style = t.labelLarge, fontWeight = FontWeight.Bold)
        }
        if (percent != null) Box(Modifier.align(Alignment.BottomEnd).size(11.dp)
            .background(Color(0xFF21A47E), CircleShape).border(2.dp, c.background, CircleShape))
        if (unread) Badge(Modifier.align(Alignment.TopEnd).semantics { contentDescription = "Balasan belum dibaca" })
    }
}

@Composable
private fun AccountRow(a: Account, expanded: Boolean, enabled: Boolean, updating: Boolean,
    accent: Color, recent: Boolean, unread: Boolean, expand: () -> Unit, open: () -> Unit,
    save: (String, String, Boolean) -> Unit, all: List<Account>, canDelete: Boolean, canRefresh: Boolean,
    refresh: () -> Unit, affected: () -> List<GroupChange>, remove: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val t = MaterialTheme.typography
    var menu by remember { mutableStateOf(false) }
    var edit by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    val percent = a.percent
    val ink = when {
        percent == null || a.stale -> c.onSurfaceVariant
        percent < 20 -> accent
        else -> c.primary
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 2.dp).background(
        if (recent || expanded || all.size == 1) c.primaryContainer else c.surface, RoundedCornerShape(12.dp))) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).clickable(enabled, onClick = open).padding(start = 12.dp, top = 16.dp, bottom = 16.dp),
                verticalAlignment = Alignment.CenterVertically) {
            AccountAvatar(a, unread)
                Column(Modifier.weight(1f).padding(horizontal = 10.dp)) {
                    Text(a.name, style = t.titleMedium, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(when {
                        !enabled -> "Perbarui WebView"
                        updating -> "Memperbarui…"
                        a.login -> "Perlu masuk"
                        a.stale && percent != null -> "Kuota terakhir"
                        percent != null && all.size == 1 -> a.tags.ifBlank { "Terhubung" }
                        recent && percent != null -> "Lanjut chat"
                        a.pinned -> "Disematkan"
                        a.tags.isNotBlank() -> a.tags
                        percent != null -> "Terhubung"
                        else -> a.quota
                    }, style = t.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Column(Modifier.clickable(onClickLabel = "Detail kuota", onClick = expand)
                    .padding(vertical = 8.dp), horizontalAlignment = Alignment.End) {
                    val label = when {
                        a.quota == "Tanpa batas" -> "∞"
                        percent == null -> "—"
                        else -> "$percent%"
                    }
                    Text(label, style = t.titleMedium, color = ink, fontWeight = FontWeight.Bold)
                    Row(Modifier.padding(top = 3.dp).semantics {
                        contentDescription = if (percent == null) "Kuota belum tersedia" else a.quota
                    }, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                        repeat(10) { n ->
                            Box(Modifier.size(7.dp, 8.dp).background(c.onSurface.copy(alpha = .18f))) {
                                if (percent != null) Box(Modifier.fillMaxHeight()
                                    .fillMaxWidth(quotaPart(percent, n)).background(ink))
                            }
                        }
                    }
                }
            }
            Box {
                IconButton({ menu = true }) { Icon(Icons.Default.MoreVert, "Menu akun") }
                DropdownMenu(menu, { menu = false }) {
                    DropdownMenuItem({ Text(if (expanded) "Tutup detail" else "Detail kuota") }, { menu = false; expand() })
                    DropdownMenuItem({ Text(if (a.pinned) "Lepas sematan" else "Sematkan") },
                        { menu = false; save(a.name, a.tags, !a.pinned) })
                    DropdownMenuItem({ Text("Perbarui kuota") }, { menu = false; refresh() }, enabled = canRefresh)
                    DropdownMenuItem({ Text("Ubah nama dan tag") }, { menu = false; edit = true })
                    HorizontalDivider()
                    DropdownMenuItem({ Text("Hapus akun", color = c.error) },
                        { menu = false; deleting = true }, enabled = canDelete)
                }
            }
        }
        if (all.size == 1 && !expanded && percent != null) {
            Row(Modifier.fillMaxWidth().padding(start = 62.dp, end = 12.dp, bottom = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                TextButton(expand) { Text("Detail kuota") }
                Button(open, enabled = enabled, shape = RoundedCornerShape(10.dp)) { Text("Buka chat") }
            }
        }
        if (expanded) Column(Modifier.padding(start = 64.dp, end = 14.dp, bottom = 14.dp)) {
            val lines = buildList {
                add(when {
                    a.login -> "Masuk ke Muse untuk melihat kuota."
                    a.quota == "Tanpa batas" -> "Kuota tanpa batas"
                    percent == null -> "Sisa kuota belum tersedia."
                    else -> "Sisa kuota paket $percent%"
                })
                if (a.stale) add("Pembaruan terakhir gagal.")
                if (a.tags.isNotBlank()) add(a.tags)
                if (a.reset.isNotBlank() && a.reset != "null") add(a.reset)
                if (a.extra in 0..100) add("Sisa kuota tambahan ${100 - a.extra}%")
                if (a.time > 0) add("Diperbarui " + DateUtils.formatDateTime(LocalContext.current, a.time,
                    DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_SHOW_TIME))
            }
            Text(lines.joinToString("\n"), style = t.bodySmall)
            if (canRefresh) TextButton(refresh) { Text("Perbarui kuota") }
        }
    }
    if (deleting) {
        val groups = remember(a.id) { affected() }
        val lost = groups.filter { it.remaining.size < 2 }
        AlertDialog({ deleting = false }, title = { Text("Hapus akun dari HP?") },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    Text("Profil “${a.name}”, sesi login, dan draf lokalnya akan dihapus dari aplikasi ini. Akun dan obrolan di Muse tetap ada.")
                    if (groups.isNotEmpty()) Text("Akun akan keluar dari ${groups.size} grup.", Modifier.padding(top = 10.dp))
                    if (lost.isNotEmpty()) Text("Grup yang tersisa kurang dari dua anggota juga dihapus: " +
                        lost.joinToString { it.name } + ".", color = c.error)
                }
            },
            dismissButton = { TextButton({ deleting = false }) { Text("Batal") } },
            confirmButton = {
                Button({ deleting = false; remove() }, enabled = canDelete,
                    colors = ButtonDefaults.buttonColors(containerColor = c.error, contentColor = c.onError)) {
                    Text("Hapus dari HP")
                }
            })
    }
    if (edit) {
        var name by remember { mutableStateOf(a.name) }
        var tags by remember { mutableStateOf(a.tags) }
        val duplicate = all.any { it.id != a.id && it.name.equals(name.trim(), true) }
        AlertDialog({ edit = false }, title = { Text("Ubah akun") },
            text = {
                Column {
                    OutlinedTextField(name, { name = it.take(48) }, singleLine = true, isError = duplicate,
                        label = { Text("Nama akun") }, supportingText = { if (duplicate) Text("Nama sudah dipakai") })
                    OutlinedTextField(tags, { tags = it.take(100) }, singleLine = true, label = { Text("Tag") })
                }
            },
            confirmButton = { TextButton({ save(name.trim(), tags.trim(), a.pinned); edit = false },
                enabled = name.isNotBlank() && !duplicate) { Text("Simpan") } },
            dismissButton = { TextButton({ edit = false }) { Text("Batal") } })
    }
}

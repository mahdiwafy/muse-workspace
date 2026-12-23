package id.ncholis.muse

import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.*
import android.content.Context
import androidx.compose.ui.draw.clip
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
import androidx.compose.ui.unit.IntOffset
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
    refreshed: () -> Unit, add: () -> Unit, open: (String) -> Unit,
    live: Map<String, org.json.JSONObject>, press: (String, String, String) -> Unit) {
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
    val accent = if (dark) Color(0xFFFF9D6B) else Color(0xFFB83C0F)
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
                }, call)
            }
        }
        Spacer(Modifier.width(10.dp))
        Text(buildAnnotatedString {
            withStyle(SpanStyle(fontWeight = FontWeight.ExtraBold)) { append("Muse") }
            append(" Workspace")
        }, Modifier.weight(1f), style = t.titleMedium.copy(fontWeight = FontWeight.Medium), color = Color.White)
        IconButton(onClick = toggle) {
            Canvas(Modifier.size(22.dp).semantics { contentDescription = if (dark) "Tema terang" else "Tema gelap" }) {
                drawCircle(shellInk, size.width * .2f, style = androidx.compose.ui.graphics.drawscope.Stroke(1.6.dp.toPx()))
                repeat(8) {
                    val angle = PI * it / 4
                    val d = Offset(cos(angle).toFloat(), sin(angle).toFloat()) * size.width
                    drawLine(shellInk, center + d * .34f, center + d * .46f, 1.6.dp.toPx())
                }
            }
        }
    }
    val connected = usable.filter { it.percent != null }
    // Isi tab naik sambil muncul setiap kali tab berganti.
    val enter = remember(tab) { Animatable(0f) }
    LaunchedEffect(enter) { enter.animateTo(1f, tween(260, easing = EaseOut)) }
    Column(Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(c.background).padding(top = 14.dp).graphicsLayer {
        alpha = enter.value
        translationY = (1f - enter.value) * 14.dp.toPx()
    }) {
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
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 14.dp)) {
            Text("Pengaturan", Modifier.padding(6.dp, 4.dp, 6.dp, 14.dp), style = t.headlineSmall)
            Section("Tema", 0) { ThemePicker(prefs, dark) }
            Section("VPN", 1) { VpnSettings() }
            Section("Chat", 2) {
                AutoPipSetting(prefs)
                AutoApproveSetting(prefs)
            }
            Section("Notifikasi", 3) { AlertsSetting(prefs) }
            Section("Cadangan", 4) { Backup(prefs, refreshed) }
            Section("Muse Workspace untuk Android", 5) {
                UpdateSettings()
                Text("Sesi akun disimpan di HP ini. Untuk keluar, buka menu akun di halaman Muse.", style = t.bodyMedium)
            }
        }
    } else {
        Row(Modifier.padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Akun", style = t.headlineSmall)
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
            if (multi || ids.isEmpty()) Button({ if (blocked) showTab(5) else add() }, shape = corners.small,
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
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state, contentPadding = PaddingValues(12.dp, 8.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (blocked) item {
                TextButton({ showTab(5) }) { Text("VPN terputus · Atur koneksi", color = c.error) }
            }
            if (ids.size > 1 || query.isNotEmpty() || filter != 0) item {
                OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    singleLine = true, shape = corners.medium,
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
            // Deretan wajah untuk loncat ke satu akun.
            if (usable.size > 4 && query.isEmpty() && filter == 0) item(key = "wajah") {
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(8.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    usable.forEach { a ->
                        Column(Modifier.width(60.dp).clickable { if (blocked) showTab(5) else open(a.id) },
                            horizontalAlignment = Alignment.CenterHorizontally) {
                            Box(if (live[a.id]?.optBoolean("working") == true) Modifier.bob() else Modifier) {
                                AccountAvatar(a, a.id in unread, 54.dp)
                            }
                            Text(a.name, style = t.labelSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
            visible.forEach { a ->
                val card = live[a.id]?.optJSONArray("approvals")?.optJSONObject(0) ?: return@forEach
                item(key = "izin-" + a.id) {
                    val title = card.optString("title")
                    val buttons = card.optJSONArray("buttons")
                    Surface(Modifier.animateItem().fillMaxWidth(), shape = corners.large, color = call, contentColor = onCall) {
                        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Box(Modifier.knock()) { AccountAvatar(a, size = 52.dp, around = call) }
                                Column(Modifier.weight(1f)) {
                                    Text(a.name + " menunggu Anda", style = t.titleMedium)
                                    Text(title)
                                }
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                repeat(buttons?.length() ?: 0) { i ->
                                    val label = buttons!!.getString(i)
                                    if (i == 0) Button({ press(a.id, title, label) }, Modifier.weight(1f), shape = corners.small,
                                        colors = ButtonDefaults.buttonColors(onCall, Color.White)) { Text(label) }
                                    else OutlinedButton({ press(a.id, title, label) }, Modifier.weight(1f), shape = corners.small,
                                        border = BorderStroke(1.dp, onCall), colors = ButtonDefaults.outlinedButtonColors(contentColor = onCall)) { Text(label) }
                                }
                            }
                        }
                    }
                }
            }
            itemsIndexed(visible, key = { _, it -> it.id }) { index, a ->
                Box(Modifier.animateItem().rise(index)) { AccountRow(
                    last = live[a.id]?.optString("last").orEmpty(), working = live[a.id]?.optBoolean("working") == true,
                    live = live[a.id]?.let {
                        if (it.optJSONArray("approvals")?.length() ?: 0 > 0) "Menunggu Anda" else if (it.optBoolean("working")) "Sedang menulis" else null
                    },
                    a = a, expanded = expanded == a.id, enabled = a in usable, updating = updating == a.id, accent = accent,
                    recent = recent == a.id, unread = a.id in unread,
                    expand = { expanded = if (expanded == a.id) null else a.id },
                    open = { queue = emptyList(); if (blocked) showTab(5) else open(a.id) },
                    save = { name, tags, pinned ->
                        prefs.edit().putString(a.id, name).putString("tags-"+a.id, tags)
                            .putBoolean("pin-"+a.id, pinned).apply()
                        revision++
                    }, all = all, canDelete = updating == null, canRefresh = !blocked && a in usable && updating == null,
                    refresh = { failed = 0; queue = listOf(a.id) },
                    affected = { prefs.affectedGroups(a.id) },
                    remove = {
                        prefs.removeAccount(a.id, drafts)
                        expanded = null
                        query = ""
                        filter = 0
                        failed = 0
                        refreshed()
                    }) }
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            if (best != null && usable.size > 1) OutlinedButton({ queue = emptyList(); if (blocked) showTab(5) else open(best.id) },
                Modifier.weight(1f, fill = false), enabled = updating == null,
                shape = corners.small, border = BorderStroke(1.dp, c.outlineVariant)) {
                Text("ϟ  ", color = accent, style = t.titleLarge)
                Text("Akun terbaik", color = c.onSurface)
            } else Spacer(Modifier.weight(1f))
            TextButton({ showTab(5) }) {
                val lit = if (blocked) c.error else if (MuseVpn.active) c.primary else c.onSurfaceVariant
                Box(Modifier.size(8.dp).background(lit, CircleShape))
                Spacer(Modifier.width(6.dp))
                Text(if (MuseVpn.active || blocked) MuseVpn.label else "Tanpa VPN", color = lit)
            }
        }
    }
    }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 6.dp)) {
        val slot = maxWidth / tabIcons.size
        val at by animateDpAsState(slot * tab, spring(.72f, Spring.StiffnessMediumLow), label = "Tab")
        // Penanda meluncur ke tab yang dibuka.
        Box(Modifier.offset { IntOffset(at.roundToPx(), 0) }.width(slot).height(56.dp).background(Color.White.copy(alpha = .12f), corners.medium))
        Row {
            listOf("Akun", "Chat", "Grup", "Skills", "Tugas", "Setelan").forEachIndexed { i, title ->
                val ink = if (i == tab) Color.White else shellInk
                Column(Modifier.weight(1f).height(56.dp).clip(corners.medium).clickable(enabled = i != 1 || chatTarget != null) {
                    if (i == 1 && chatTarget != null) {
                        queue = emptyList()
                        if (blocked) showTab(5) else open(chatTarget.id)
                    } else {
                        queue = emptyList()
                        showTab(i)
                    }
                }.semantics { selected = i == tab }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                    BadgedBox(badge = {
                        if (i == 1 && unread.isNotEmpty()) Badge(containerColor = call, contentColor = onCall) {
                            Text(unread.size.toString(), Modifier.semantics { contentDescription = "${unread.size} akun belum dibaca" })
                        }
                    }) {
                        Icon(tabIcons[i], null, Modifier.size(23.dp), tint = if (i == tab) call else shellInk)
                    }
                    Text(title, Modifier.padding(top = 3.dp), style = t.labelSmall, color = ink, maxLines = 1)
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
private fun AccountRow(a: Account, expanded: Boolean, enabled: Boolean, updating: Boolean,
    accent: Color, recent: Boolean, unread: Boolean, expand: () -> Unit, open: () -> Unit,
    save: (String, String, Boolean) -> Unit, all: List<Account>, canDelete: Boolean, canRefresh: Boolean,
    refresh: () -> Unit, affected: () -> List<GroupChange>, remove: () -> Unit, live: String? = null,
    last: String = "", working: Boolean = false) {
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
    val press = remember { MutableInteractionSource() }
    val pressed by press.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) .97f else 1f, tween(130, easing = EaseOut), label = "Tekan")
    val room = roomColor(a.id)
    Surface(Modifier.fillMaxWidth().graphicsLayer {
        scaleX = scale
        scaleY = scale
    }, shape = RoundedCornerShape(24.dp)) { Column(Modifier.animateContentSize()) {
        Row(Modifier.clickable(press, LocalIndication.current, enabled, onClick = open).heightIn(min = 108.dp).height(IntrinsicSize.Min),
            verticalAlignment = Alignment.CenterVertically) {
            // Kamar berwarna milik akun ini.
            Box(Modifier.width(106.dp).fillMaxHeight().background(room, RoundedCornerShape(24.dp)), contentAlignment = Alignment.Center) {
                Box(if (updating || unread || working) Modifier.bob() else Modifier) { AccountAvatar(a, unread, 82.dp, room) }
            }
            Column(Modifier.weight(1f).padding(start = 14.dp, top = 12.dp, bottom = 12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(a.name, Modifier.weight(1f), style = t.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(when {
                        a.quota == "Tanpa batas" -> "∞"
                        percent == null -> "—"
                        else -> "$percent%"
                    }, Modifier.clickable(onClickLabel = "Detail kuota", onClick = expand).padding(horizontal = 6.dp, vertical = 4.dp).semantics {
                        contentDescription = if (percent == null) "Kuota belum tersedia" else a.quota
                    }, style = t.titleMedium, color = ink)
                }
                Text(when {
                    !enabled -> "Perbarui WebView"
                    updating -> "Memperbarui…"
                    live != null -> live
                    a.login -> "Perlu masuk"
                    a.stale && percent != null -> "Kuota terakhir"
                    recent && percent != null -> "Lanjut chat"
                    a.pinned -> "Disematkan"
                    a.tags.isNotBlank() -> a.tags
                    percent != null -> "Siap"
                    else -> a.quota
                }, style = t.bodyMedium, fontWeight = FontWeight.SemiBold, color = if (a.login || live == "Menunggu Anda") accent else c.primary,
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (working) Dots()
                else if (last.isNotBlank()) Text(last, Modifier.padding(top = 3.dp), style = t.bodySmall, color = c.onSurfaceVariant,
                    maxLines = 2, overflow = TextOverflow.Ellipsis)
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
        if (expanded) Column(Modifier.padding(horizontal = 18.dp, vertical = 14.dp)) {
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
    } }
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

@Composable
private fun AutoPipSetting(prefs: android.content.SharedPreferences) {
    var on by remember { mutableStateOf(prefs.getBoolean("auto-pip", false)) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("Jendela kecil saat keluar dari chat", Modifier.weight(1f))
        Switch(on, {
            on = it
            prefs.edit().putBoolean("auto-pip", it).apply()
        })
    }
}

@Composable
private fun AutoApproveSetting(prefs: android.content.SharedPreferences) {
    var on by remember { mutableStateOf(prefs.getBoolean("auto-approve", false)) }
    var warning by remember { mutableStateOf(false) }
    fun set(value: Boolean) {
        prefs.edit().putBoolean("auto-approve", value).apply()
        on = value
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("Setujui semua persetujuan Muse secara otomatis", Modifier.weight(1f))
        Switch(on, { if (it) warning = true else set(false) })
    }
    Text("Hanya berlaku di halaman Muse yang sedang terbuka. Undangan Muse Network tidak ikut.",
        style = MaterialTheme.typography.bodySmall)
    if (warning) AlertDialog({ warning = false }, title = { Text("Setujui semua secara otomatis?") },
        text = { Text("Muse bisa mengirim pesan dan berkas, menerima berkas dari kontak, serta memposting atau " +
            "mengikuti di akun sosial tanpa Anda lihat dulu. Yang sudah terkirim atau terposting belum tentu bisa dibatalkan.") },
        confirmButton = { Button({ set(true); warning = false }) { Text("Nyalakan") } },
        dismissButton = { TextButton({ warning = false }) { Text("Batal") } })
}

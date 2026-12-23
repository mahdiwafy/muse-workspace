package id.ncholis.muse

import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

data class Scheduled(val title: String, val next: String, val repeat: String, val paused: Boolean)

// Panel jadwal Muse hanya tersedia pada tata letak desktop.
@Composable
fun SessionPage(session: Session, desktop: Boolean = false, visible: Boolean = false) {
    val size = if (desktop) Modifier.requiredSize(1360.dp, 880.dp) else Modifier.fillMaxSize()
    AndroidView({ session.page }, size,
        onRelease = { it.stopLoading(); it.destroy() }, update = {
            it.visibility = if (visible) View.VISIBLE else View.INVISIBLE
            if (!visible) it.clearFocus()
        })
}

// Halaman akun chat berpindah antara layar chat dan wadah tersembunyi. Yang dipindah hanya WebView-nya:
// memindahkan AndroidView lewat movableContentOf membuat Compose berhenti saat chat dibuka ulang.
@Composable
fun HostedPage(session: Session, visible: Boolean, modifier: Modifier = Modifier.fillMaxSize()) {
    AndroidView({ FrameLayout(it) }, modifier, update = { box ->
        val page = session.page
        if (page.parent !== box) {
            (page.parent as? ViewGroup)?.removeView(page)
            box.addView(page)
        }
        page.visibility = if (visible) View.VISIBLE else View.INVISIBLE
        if (!visible) page.clearFocus()
    })
}

@Composable
fun ColumnScope.Tasks(accounts: List<Account>, open: (String) -> Unit) {
    val context = LocalContext.current
    val results = remember { mutableStateMapOf<String, List<Scheduled>?>() }
    var queue by remember { mutableStateOf(accounts) }
    val current = queue.firstOrNull()
    Row(Modifier.padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("Tugas", Modifier.weight(1f), style = MaterialTheme.typography.headlineSmall)
        TextButton({ queue = if (current == null) accounts else emptyList() }, enabled = accounts.isNotEmpty()) {
            Text(if (current == null) "Perbarui" else "Hentikan")
        }
    }
    if (current != null) LinearProgressIndicator(Modifier.fillMaxWidth())
    Box(Modifier.weight(1f).fillMaxWidth()) {
        if (current != null) key(current.id) {
            val session = remember { Session(context, current.id) {} }
            SessionPage(session, desktop = true)
            LaunchedEffect(session) {
                results[current.id] = session.tasks()
                queue = queue.drop(1)
            }
        }
        val rows = accounts.flatMap { a -> results[a.id].orEmpty().map { a to it } }
        val days = rows.sortedWith(compareBy({ dayOrder(it.second) }, { it.second.next.substringAfterLast(' ').padStart(5, '0') }))
            .groupBy { dayLabel(it.second) }
        LazyColumn(contentPadding = PaddingValues(18.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (accounts.isEmpty()) item { Text("Masuk ke akun Muse untuk melihat jadwal.") }
            days.forEach { (day, list) ->
                item(key = "hari-$day") { Text(day, style = MaterialTheme.typography.titleMedium) }
                itemsIndexed(list) { index, (a, row) ->
                    Surface(onClick = { open(a.id) }, shape = MaterialTheme.shapes.large, modifier = Modifier.rise(index).fillMaxWidth()) {
                        Row(Modifier.padding(14.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            if (!row.paused) Text(row.next.substringAfterLast(' '), Modifier.width(58.dp), maxLines = 1,
                                style = MaterialTheme.typography.titleMedium)
                            AccountAvatar(a, around = MaterialTheme.colorScheme.surface)
                            Column(Modifier.weight(1f)) {
                                Text(row.title, style = MaterialTheme.typography.titleSmall)
                                Text(listOf(a.name, row.repeat).filter { it.isNotBlank() }.joinToString(", "),
                                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        }
                    }
                }
            }
            items(accounts, key = { it.id }) { a ->
                val found = results[a.id]
                Text(a.name + ": " + when {
                    current == a -> "membaca jadwal…"
                    a in queue -> "menunggu giliran…"
                    !results.containsKey(a.id) -> "belum diperiksa."
                    found == null -> "jadwal belum terbaca. Periksa halaman Muse."
                    found.isEmpty() -> "tidak ada tugas terjadwal."
                    else -> "${found.size} tugas."
                }, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

/** "Tomorrow 13.15" menjadi "Besok". Jadwal dibaca saat itu juga, jadi tidak perlu dihitung ulang. */
internal fun dayLabel(row: Scheduled): String {
    if (row.paused) return "Dijeda"
    val day = row.next.substringBeforeLast(' ', "").removeSuffix(" at").trimEnd(',')
    return when (day.lowercase()) {
        "" -> "Lainnya"
        "today" -> "Hari ini"
        "tomorrow" -> "Besok"
        "mon" -> "Senin"
        "tue" -> "Selasa"
        "wed" -> "Rabu"
        "thu" -> "Kamis"
        "fri" -> "Jumat"
        "sat" -> "Sabtu"
        "sun" -> "Minggu"
        else -> day
    }
}

private fun dayOrder(row: Scheduled, today: Int = java.time.LocalDate.now().dayOfWeek.value): Int {
    val week = listOf("Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu")
    return when (val label = dayLabel(row)) {
        "Hari ini" -> 0
        "Besok" -> 1
        "Dijeda" -> 100
        "Lainnya" -> 90
        in week -> 2 + Math.floorMod(week.indexOf(label) + 1 - today - 2, 7)
        else -> 20
    }
}

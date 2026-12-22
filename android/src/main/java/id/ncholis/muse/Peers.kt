package id.ncholis.muse

import android.content.ClipData
import android.content.ClipboardManager
import android.widget.Toast
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import org.json.JSONObject
import java.text.DateFormat
import java.util.Date

internal val invitePattern = Regex("""https://muse\.ai/peer/accept#[A-Za-z0-9_.-]{1,4096}""")
internal data class PeerMenu(val account: String, val members: List<String>? = null, val draft: String = "", val contact: String? = null)
internal data class PeerVisit(val account: String, val link: String? = null, val contact: String? = null, val share: Boolean = false)

internal data class PeerState(
    val status: String = "Buka Muse Network untuk membaca koneksi.",
    val pending: Boolean = false,
    val names: List<String> = emptyList(),
    val events: List<String> = emptyList(),
    val history: List<String> = emptyList()
) {
    fun update(snapshot: JSONObject): PeerState {
        fun rows(key: String, previous: List<String>): List<String> {
            val list = snapshot.optJSONArray(key) ?: return previous
            return List(list.length()) { list.getString(it) }
        }
        val next = listOf(snapshot.optString("status"), snapshot.optString("name")).filter { it.isNotBlank() }.joinToString(" · ")
        val time = DateFormat.getTimeInstance().format(Date())
        return PeerState(next, snapshot.optBoolean("pending") || snapshot.optBoolean("fresh"),
            rows("names", names), rows("activity", events),
            if (status == next) history else (listOf("$time · $next") + history).take(40))
    }
}

@Composable
internal fun PeerDialog(menu: PeerMenu, accounts: List<Account>, states: Map<String, PeerState>,
    close: () -> Unit, visit: (PeerVisit) -> Unit) {
    val context = LocalContext.current
    var id by remember(menu) { mutableStateOf(menu.account) }
    var link by remember(id) { mutableStateOf("") }
    var task by remember(menu) { mutableStateOf(menu.draft) }
    var choosing by remember { mutableStateOf(false) }
    val selected = accounts.find { it.id == id } ?: return
    val state = states[id] ?: PeerState()
    val valid = invitePattern.matches(link.trim())
    AlertDialog(onDismissRequest = close, title = { Text("Muse Network") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Box {
                OutlinedButton({ choosing = true }) { Text("Akun · ${selected.name} ▾") }
                DropdownMenu(choosing, { choosing = false }) {
                    accounts.forEach { account ->
                        DropdownMenuItem({ Text(account.name) }, { id = account.id; choosing = false })
                    }
                }
            }
            Text("Untuk berbagi, buka Muse lalu pilih Connect → Copy link atau pilih aplikasi. Tautan berlaku sekali. Pilih akun penerima sebelum menempelkan tautan.")
            TextButton({ visit(PeerVisit(id, share = true)) }) { Text("Salin atau bagikan di Muse") }
            OutlinedTextField(link, { link = it }, label = { Text("Undangan untuk ${selected.name}") },
                singleLine = true, visualTransformation = PasswordVisualTransformation(), isError = link.isNotBlank() && !valid,
                supportingText = { if (link.isNotBlank() && !valid) Text("Gunakan tautan resmi muse.ai/peer/accept") })
            if (link.isNotBlank()) Button({ visit(PeerVisit(id, link.trim())) }, enabled = valid) { Text("Tinjau undangan") }
            Text("Permintaan dan izin", style = MaterialTheme.typography.titleSmall)
            val pending = accounts.filter { states[it.id]?.pending == true }
            if (pending.isEmpty()) Text("Belum ada permintaan terdeteksi.")
            pending.forEach { a -> TextButton({ visit(PeerVisit(a.id)) }) { Text("Tinjau · ${a.name}") } }
            Text("Peta koneksi", style = MaterialTheme.typography.titleSmall)
            Text(state.status)
            if (menu.members != null) OutlinedTextField(task, { task = it }, label = { Text("Tugas grup") }, maxLines = 5)
            state.names.sortedByDescending { it == menu.contact && id == menu.account }.forEach { name ->
                OutlinedCard(Modifier.fillMaxWidth()) {
                    Text("${selected.name}  ↔  $name", Modifier.padding(12.dp), color = if (name == menu.contact && id == menu.account) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                    TextButton({ visit(PeerVisit(id, contact = name)) }) { Text("Izin dan percakapan") }
                    if (menu.members != null) TextButton({
                        copyPeerDraft(context, name, task)
                        visit(PeerVisit(id, contact = name))
                    }, enabled = task.isNotBlank()) { Text("Siapkan kolaborasi") }
                }
            }
            Text("Aktivitas Muse", style = MaterialTheme.typography.titleSmall)
            if (state.events.isEmpty()) Text("Belum ada aktivitas yang terbaca.")
            state.events.forEach { Text(it) }
            if (state.history.isNotEmpty()) Text("Riwayat sesi", style = MaterialTheme.typography.titleSmall)
            state.history.forEach { Text(it, style = MaterialTheme.typography.bodySmall) }
        }
    }, confirmButton = { TextButton({ visit(PeerVisit(id)) }, enabled = link.isBlank()) { Text("Buka di Muse") } },
        dismissButton = { TextButton(close) { Text("Tutup") } })
}

internal fun copyPeerDraft(context: android.content.Context, name: String, task: String) {
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Tugas grup", "Koordinasikan tugas berikut dengan Muse milik $name melalui Muse Network. Minta persetujuan saya sebelum berbagi informasi pribadi.\n\n$task"))
    Toast.makeText(context, "Draf disalin. Pilih Conversation → Ask Muse about this, lalu tempel dan tinjau.", Toast.LENGTH_LONG).show()
}

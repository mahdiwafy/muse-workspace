package id.ncholis.muse

import android.content.SharedPreferences
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.*

@Composable
fun ColumnScope.Skills(prefs: SharedPreferences) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var entries by remember { mutableStateOf(prefs.entries()) }
    var skill by rememberSaveable { mutableStateOf(true) }
    var premium by rememberSaveable { mutableStateOf(true) }
    var edit by remember { mutableStateOf<Entry?>(null) }
    var remove by remember { mutableStateOf<Entry?>(null) }
    var error by remember { mutableStateOf("") }
    var reading by remember { mutableStateOf(false) }
    var importSkill by rememberSaveable { mutableStateOf(false) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val asSkill = importSkill
        scope.launch {
            reading = true
            error = ""
            premium = false
            skill = asSkill
            try {
                edit = withContext(Dispatchers.IO) {
                    require(uri.scheme == "content") { "Pilih dokumen dari HP." }
                    val limit = if (asSkill) 1024 * 1024 else 256 * 1024
                    val bytes = context.contentResolver.openInputStream(uri)?.use { input ->
                        val buffer = ByteArray(limit + 1)
                        var n = 0
                        while (n < buffer.size) {
                            val count = input.read(buffer, n, buffer.size - n)
                            if (count <= 0) break
                            n += count
                        }
                        require(n <= limit) {
                            if (asSkill) "Ukuran SKILL.md maksimal 1 MB." else "Ukuran berkas prompt maksimal 256 KB."
                        }
                        buffer.copyOf(n)
                    } ?: error("Berkas tidak terbaca")
                    val markdown = bytes.decodeToString(throwOnInvalidSequence = true)
                    if (asSkill) parseSkill(markdown) else {
                        val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME),
                            null, null, null)?.use { cursor ->
                            if (cursor.moveToFirst()) cursor.getString(0) else null
                        }
                        parsePromptMarkdown(markdown, name)
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: IllegalArgumentException) {
                error = e.message ?: "Periksa format berkas .md."
            } catch (_: Exception) {
                error = "Gagal membaca dokumen. Pilih berkas .md berformat UTF-8."
            } finally {
                reading = false
            }
        }
    }
    fun chooseMarkdown(asSkill: Boolean) {
        importSkill = asSkill
        pick.launch(arrayOf("*/*"))
    }
    val type = MaterialTheme.typography
    val selected = entries.filter { it.skill == skill }
    Column(Modifier.weight(1f).padding(horizontal = 18.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Koleksi", Modifier.weight(1f), style = type.headlineSmall)
            if (!premium) Button({ edit = Entry(skill) }, enabled = !reading) {
                Icon(Icons.Default.Add, null, Modifier.size(18.dp))
                Text(if (skill) " Buat skill" else " Buat prompt")
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(premium, { premium = true }, { Text("Premium") }, enabled = !reading)
            FilterChip(!premium && skill, { premium = false; skill = true }, { Text("Skills") }, enabled = !reading)
            FilterChip(!premium && !skill, { premium = false; skill = false }, { Text("Prompt cepat") }, enabled = !reading)
        }
        if (premium) {
            TextButton({ chooseMarkdown(false) }) { Text("Sudah punya filenya? Impor ke Prompt cepat") }
            Products()
        } else LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (selected.isEmpty()) item {
                Text(if (skill) "Simpan instruksi untuk dipakai sebelum pesan di chat."
                    else "Simpan pesan yang sering kamu pakai. Kamu bisa mengeditnya sebelum mengirim.",
                    Modifier.padding(vertical = 18.dp), style = type.bodyMedium)
            }
            items(selected, key = { it.id }) { entry ->
                Surface(Modifier.animateItem().fillMaxWidth(), shape = MaterialTheme.shapes.large) { Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f).clickable { edit = entry }.padding(18.dp, 16.dp)) {
                        Text(entry.name, style = type.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(entry.description.ifBlank { entry.body }, style = type.bodySmall,
                            maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                    IconButton({ remove = entry }) { Icon(Icons.Default.Delete, "Hapus " + entry.name) }
                } }
            }
        }
        if (!premium) {
            if (error.isNotEmpty()) Text(error, color = MaterialTheme.colorScheme.error)
            OutlinedButton({ chooseMarkdown(skill) }, Modifier.fillMaxWidth().padding(vertical = 12.dp),
                enabled = !reading) { Text(when {
                    reading -> "Membaca…"
                    skill -> "Impor SKILL.md"
                    else -> "Impor .md"
                }) }
        }
    }
    edit?.let { initial ->
        var entry by remember(initial) { mutableStateOf(initial) }
        val duplicate = entries.any { it.id != entry.id && it.skill == entry.skill && it.name.equals(entry.name.trim(), true) }
        AlertDialog({ edit = null }, title = { Text(if (entry.skill) "Skill" else "Prompt cepat") },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(entry.name, { entry = entry.copy(name = it) }, singleLine = true,
                        label = { Text("Nama") }, isError = duplicate)
                    if (duplicate) Text("Nama sudah dipakai.", color = MaterialTheme.colorScheme.error)
                    if (entry.skill) OutlinedTextField(entry.description, { entry = entry.copy(description = it) },
                        label = { Text("Deskripsi") }, maxLines = 3)
                    OutlinedTextField(entry.body, { entry = entry.copy(body = it) },
                        label = { Text(if (entry.skill) "Instruksi" else "Isi prompt") }, minLines = 4, maxLines = 9)
                    Text("Tersimpan di HP ini. Periksa isinya sebelum dipakai.", style = type.bodySmall)
                }
            },
            dismissButton = { TextButton({ edit = null }) { Text("Batal") } },
            confirmButton = { Button({
                prefs.saveEntry(entry.copy(name = entry.name.trim()))
                entries = prefs.entries()
                edit = null
            }, enabled = !duplicate && entry.name.isNotBlank() && entry.body.isNotBlank()) { Text("Simpan") } })
    }
    remove?.let { entry ->
        AlertDialog({ remove = null }, title = { Text("Hapus " + entry.name + "?") },
            dismissButton = { TextButton({ remove = null }) { Text("Batal") } },
            confirmButton = { TextButton({
                prefs.edit().remove("entry-" + entry.id).apply()
                entries = prefs.entries()
                remove = null
            }) { Text("Hapus", color = MaterialTheme.colorScheme.error) } })
    }
}

@Composable
fun Shortcuts(entries: List<Entry>, draft: String, enabled: Boolean, insert: (String) -> Unit) {
    if (entries.isEmpty()) return
    val slash = draft.startsWith("/") && !draft.contains('\n')
    val matches = if (slash) entries.filter { it.name.contains(draft.drop(1), true) } else entries
    LazyRow(contentPadding = PaddingValues(horizontal = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(matches, key = { it.id }) { entry ->
            AssistChip({ insert(entry.insert(if (slash) "" else draft)) },
                { Text((if (entry.skill) "Skill · " else "") + entry.name,
                    Modifier.widthIn(max = 200.dp), maxLines = 1, overflow = TextOverflow.Ellipsis) }, enabled = enabled)
        }
    }
}

@Composable
fun ContinueDialog(accounts: List<Account>, initial: String, dismiss: () -> Unit, transfer: (String, String) -> Unit) {
    var text by remember { mutableStateOf(initial) }
    var target by remember { mutableStateOf(bestAccount(accounts)?.id ?: accounts.firstOrNull()?.id) }
    AlertDialog(dismiss, title = { Text("Lanjut di akun lain") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            if (accounts.isEmpty()) Text("Masuk ke akun kedua dan perbarui kuotanya dari halaman Akun.")
            else {
                Text("Pilih tujuan dan periksa teks. Pesan belum dikirim.")
                accounts.forEach { a ->
                    Row(Modifier.fillMaxWidth().clickable { target = a.id }, verticalAlignment = Alignment.CenterVertically) {
                        RadioButton(target == a.id, { target = a.id })
                        Text(a.name + " · " + a.quota)
                    }
                }
                OutlinedTextField(text, { text = it }, label = { Text("Konteks terakhir") }, minLines = 4, maxLines = 9)
            }
        }
    }, dismissButton = { TextButton(dismiss) { Text("Batal") } },
        confirmButton = { if (target != null) Button({ target?.let { transfer(it, text) } },
            enabled = text.isNotBlank()) { Text("Buka akun") } })
}

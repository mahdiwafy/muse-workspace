package id.ncholis.muse

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import java.net.URL
import javax.net.ssl.HttpsURLConnection

private const val releases = "https://api.github.com/repos/mahdiwafy/muse-workspace/releases?per_page=30"
private const val releasePage = "https://github.com/mahdiwafy/muse-workspace/releases/tag/"
private val versionPattern = Regex("(\\d{1,6})\\.(\\d{1,6})\\.(\\d{1,6})(?:-beta(\\d{1,6}))?(?:-custom)?")

internal data class AndroidVersion(val name: String, val major: Int, val minor: Int, val patch: Int, val beta: Int) :
    Comparable<AndroidVersion> {
    override fun compareTo(other: AndroidVersion) = compareValuesBy(this, other,
        AndroidVersion::major, AndroidVersion::minor, AndroidVersion::patch, AndroidVersion::beta)
}

internal fun androidVersion(name: String): AndroidVersion? {
    val version = versionPattern.matchEntire(name) ?: return null
    val (major, minor, patch, beta) = version.destructured
    return AndroidVersion(name, major.toInt(), minor.toInt(), patch.toInt(), beta.toIntOrNull() ?: Int.MAX_VALUE)
}

internal fun androidReleaseNotes(lines: Sequence<String>, version: String): List<String> = lines
    .dropWhile { !it.startsWith("## Android $version - ") }
    .drop(1)
    .takeWhile { !it.startsWith("## ") }
    .filter { it.startsWith("- ") }
    .map { it.removePrefix("- ").replace("`", "") }
    .toList()

private fun latestAndroid(): AndroidVersion {
    val connection = URL(releases).openConnection() as HttpsURLConnection
    try {
        connection.connectTimeout = 6000
        connection.readTimeout = 6000
        connection.instanceFollowRedirects = false
        connection.setRequestProperty("Accept", "application/vnd.github+json")
        check(connection.responseCode == 200)
        val payload = connection.inputStream.bufferedReader().use { reader ->
            val text = StringBuilder()
            val buffer = CharArray(4096)
            while (true) {
                val count = reader.read(buffer)
                if (count < 0) break
                check(text.length + count <= 1024 * 1024)
                text.append(buffer, 0, count)
            }
            text.toString()
        }
        val items = JSONArray(payload)
        return (0 until items.length()).mapNotNull { index ->
            val release = items.getJSONObject(index)
            val tag = release.optString("tag_name")
            if (release.optBoolean("draft") || !tag.startsWith("android-v")) return@mapNotNull null
            val assets = release.optJSONArray("assets") ?: return@mapNotNull null
            if ((0 until assets.length()).none {
                val asset = assets.getJSONObject(it)
                asset.optString("state") == "uploaded" && asset.optString("name").endsWith(".apk", true)
            }) return@mapNotNull null
            androidVersion(tag.removePrefix("android-v"))
        }.maxOrNull() ?: error("Rilis Android belum ditemukan")
    } finally {
        connection.disconnect()
    }
}

@Composable
internal fun UpdateSettings() {
    val context = LocalContext.current
    val installed = remember { context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty() }
    val current = remember(installed) { androidVersion(installed) }
    var retry by remember { mutableIntStateOf(0) }
    var available by remember { mutableStateOf<AndroidVersion?>(null) }
    var status by remember { mutableStateOf("") }
    var checking by remember { mutableStateOf(false) }
    var showingNotes by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(retry, MuseVpn.blocked) {
        available = null
        if (!MuseVpn.allowed()) {
            status = "Sambungkan VPN untuk memeriksa pembaruan."
            return@LaunchedEffect
        }
        checking = true
        status = "Memeriksa pembaruan…"
        try {
            val latest = withContext(Dispatchers.IO) { latestAndroid() }
            available = latest.takeIf { current != null && it > current }
            status = when {
                available != null -> "Versi ${latest.name} tersedia."
                current != null -> "Aplikasi sudah versi terbaru."
                else -> "Rilis Android terbaru: ${latest.name}."
            }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            status = "Gagal memeriksa pembaruan. Coba lagi."
        } finally {
            checking = false
        }
    }

    Text("Versi $installed")
    TextButton({ showingNotes = true }) { Text("Catatan versi") }
    if (showingNotes) {
        val notes = remember(installed) {
            context.assets.open("CHANGELOG.md").bufferedReader().use { androidReleaseNotes(it.lineSequence(), installed) }
        }
        AlertDialog({ showingNotes = false }, title = { Text("Catatan versi $installed") }, text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (notes.isEmpty()) Text("Catatan untuk versi ini belum tersedia.")
                else notes.forEach { Text("• $it") }
            }
        }, confirmButton = { TextButton({ showingNotes = false }) { Text("Tutup") } })
    }
    if (status.isNotEmpty()) Text(status)
    val update = available
    if (update != null) {
        OutlinedButton({
            try {
                val url = Uri.parse("${releasePage}android-v${update.name}")
                context.startActivity(Intent(Intent.ACTION_VIEW, url))
            } catch (_: ActivityNotFoundException) {
                status = "Browser tidak tersedia untuk membuka GitHub."
            }
        }) { Text("Unduh pembaruan") }
    } else {
        OutlinedButton({ retry++ }, enabled = !checking && !MuseVpn.blocked) { Text("Periksa pembaruan") }
    }
}

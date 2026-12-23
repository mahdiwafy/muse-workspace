package id.ncholis.muse

import android.content.SharedPreferences
import org.json.JSONArray
import java.util.UUID

data class Entry(val skill: Boolean, val name: String = "", val body: String = "",
                 val description: String = "", val id: String = UUID.randomUUID().toString()) {
    fun insert(draft: String): String = when {
        skill -> body + "\n\n---\n\n" + draft
        draft.isBlank() -> body
        else -> draft + "\n" + body
    }
}

fun SharedPreferences.entries(): List<Entry> = all.mapNotNull { (key, value) ->
    if (!key.startsWith("entry-") || value !is String) return@mapNotNull null
    val a = JSONArray(value)
    Entry(a.getBoolean(0), a.getString(1), a.getString(2), a.getString(3), key.removePrefix("entry-"))
}.sortedBy { it.name.lowercase() }

fun SharedPreferences.saveEntry(entry: Entry) {
    val data = JSONArray().put(entry.skill).put(entry.name).put(entry.body).put(entry.description)
    edit().putString("entry-" + entry.id, data.toString()).apply()
}

private val markdownHeading = Regex("^#{1,6}[ \\t]+(.+)$")
private val promptFile = Regex("\\.(md|txt)$", RegexOption.IGNORE_CASE)
private val closingHeading = Regex("[ \\t]+#+[ \\t]*$")

internal fun parsePromptMarkdown(markdown: String, fileName: String?): Entry {
    require(fileName == null || promptFile.containsMatchIn(fileName)) { "Pilih berkas .md atau .txt." }
    val body = markdown.removePrefix("\uFEFF")
    require(body.isNotBlank()) { "Berkas prompt kosong." }
    val firstLine = body.trimStart().lineSequence().first()
    val heading = markdownHeading.matchEntire(firstLine)?.groupValues?.get(1)
        ?.replace(closingHeading, "")?.trim().orEmpty()
    val fileTitle = fileName?.replace(promptFile, "")?.trim().orEmpty()
    val title = heading.ifBlank { fileTitle.ifBlank { "Prompt baru" } }
    val name = title.take(40).dropLastWhile { it.isHighSurrogate() }.trimEnd()
    return Entry(false, name, body)
}

// Sesuai format desktop, hanya baca kolom teks tingkat atas dan isi Markdown.
fun parseSkill(markdown: String): Entry {
    val lines = markdown.removePrefix("\uFEFF").lines()
    val end = lines.drop(1).indexOf("---") + 1
    require(lines.first() == "---" && end > 1) { "Bagian awal berkas skill harus diapit dua baris ---." }
    fun field(key: String): String {
        val i = (1 until end).firstOrNull { lines[it].startsWith("$key:") } ?: return ""
        val raw = lines[i].substringAfter(':').trim()
        if (raw in listOf(">", ">-", ">+", "|", "|-", "|+")) {
            return lines.subList(i + 1, end).takeWhile { it.isBlank() || it.first().isWhitespace() }
                .joinToString(if (raw.startsWith(">")) " " else "\n") { it.trim() }.trim()
        }
        if (raw.startsWith('"') && raw.endsWith('"')) return JSONArray("[$raw]").getString(0)
        return raw.removeSurrounding("'").replace("''", "'")
    }
    val name = field("name")
    require(name.isNotBlank()) { "Berkas skill perlu kolom name." }
    return Entry(true, name, lines.drop(end + 1).joinToString("\n").trim(), field("description"))
}

fun contextDraft(messages: List<Message>): String {
    if (messages.isEmpty()) return ""
    val intro = "Lanjutkan percakapan ini dari akun lain:\n\n"
    val body = messages.takeLast(12).joinToString("\n\n") {
        (if (it.user) "Saya: " else "Muse: ") + it.text
    }
    val skip = (body.codePointCount(0, body.length) - (8000 - intro.length)).coerceAtLeast(0)
    return intro + body.substring(body.offsetByCodePoints(0, skip))
}

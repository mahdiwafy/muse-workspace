package id.ncholis.muse

import android.content.SharedPreferences
import android.webkit.CookieManager
import android.webkit.WebStorage
import androidx.webkit.ProfileStore
import org.json.JSONArray

internal fun SharedPreferences.recordQuota(id: String, value: String) {
    if (id !in getStringSet("ids", emptySet()).orEmpty()) return
    val editor = edit()
    if (value == "Kuota belum terbaca") {
        editor.putBoolean("stale-$id", true)
    } else {
        editor.putString("quota-$id", value).putLong("time-$id", System.currentTimeMillis())
            .remove("stale-$id")
    }
    editor.apply()
}

internal data class GroupChange(val key: String, val name: String, val remaining: List<String>)

internal fun SharedPreferences.affectedGroups(id: String) = all.mapNotNull { (key, value) ->
    if (!key.startsWith("group-") || value !is String) return@mapNotNull null
    val data = JSONArray(value)
    val members = (1 until data.length()).map { data.getString(it) }
    if (id in members) GroupChange(key, data.getString(0), members - id) else null
}

internal fun SharedPreferences.removeAccount(id: String, drafts: Drafts) {
    val ids = getStringSet("ids", emptySet()).orEmpty()
    if (id !in ids) return
    val editor = edit().putStringSet("ids", ids - id).remove(id)
    if (getString("last", null) == id) editor.remove("last")
    for (field in listOf("tags", "pin", "quota", "extra", "reset", "time", "stale", "unread", "avatar")) editor.remove("$field-$id")
    for (group in affectedGroups(id)) {
        if (group.remaining.size < 2) editor.remove(group.key)
            .remove("roles-${group.key}").remove("mode-${group.key}")
        else {
            val key = "roles-${group.key}"
            val roles = org.json.JSONObject(getString(key, null) ?: "{}")
            roles.remove(id)
            editor.putString(key, roles.toString()).putString(group.key, JSONArray(listOf(group.name) + group.remaining).toString())
        }
    }
    if (id == "default") {
        CookieManager.getInstance().removeAllCookies(null)
        WebStorage.getInstance().deleteAllData()
    } else {
        editor.putStringSet("removed-profiles", getStringSet("removed-profiles", emptySet()).orEmpty() + id)
    }
    editor.apply()
    drafts.forget(id)
    cleanRemovedProfiles()
}

// WebView dapat menolak penghapusan profil yang masih dimuat hingga proses dimulai ulang.
internal fun SharedPreferences.cleanRemovedProfiles() {
    val pending = getStringSet("removed-profiles", emptySet()).orEmpty()
    if (pending.isEmpty() || !profilesAvailable()) return
    val store = ProfileStore.getInstance()
    val keep = pending.filterTo(mutableSetOf()) { id ->
        if (id == "default" || id in getStringSet("ids", emptySet()).orEmpty()) return@filterTo false
        try {
            !store.deleteProfile(id) && id in store.allProfileNames
        } catch (_: IllegalStateException) {
            store.getProfile(id)?.let {
                it.cookieManager.removeAllCookies(null)
                it.webStorage.deleteAllData()
            }
            true
        }
    }
    if (pending != keep) edit().putStringSet("removed-profiles", keep).apply()
}

package id.ncholis.muse

import java.io.*
import java.security.SecureRandom
import javax.crypto.*
import javax.crypto.spec.*

data class SavedAccount(val name: String, val tags: String, val pinned: Boolean)
data class SavedGroup(val name: String, val members: List<String>)
data class Archive(val accounts: List<SavedAccount>, val groups: List<SavedGroup>, val entries: List<Entry>) {
    fun summary() = "${accounts.size} akun, ${groups.size} grup, ${entries.count { it.skill }} skill, ${entries.count { !it.skill }} prompt"

    // Grup hanya dikaitkan ke profil baru. Nama yang sama belum tentu pemilik yang sama.
    fun additions(names: List<String>, groupNames: List<String>, existing: List<Entry>): Archive {
        val used = names.map { it.lowercase() }.toMutableSet()
        val added = accounts.filter { used.add(it.name.lowercase()) }
        val available = added.map { it.name }.toSet()
        val seenGroups = groupNames.map { it.lowercase() }.toMutableSet()
        val seenEntries = existing.map { it.skill to it.name.lowercase() }.toMutableSet()
        return Archive(added, groups.filter { available.containsAll(it.members) && seenGroups.add(it.name.lowercase()) },
            entries.filter { seenEntries.add(it.skill to it.name.lowercase()) })
    }
}

private val header = "MUSE-ANDROID-1".toByteArray()
const val MAX_ARCHIVE = 8 * 1024 * 1024

private fun cipher(mode: Int, password: CharArray, salt: ByteArray, nonce: ByteArray): Cipher {
    val spec = PBEKeySpec(password, salt, 600000, 256)
    val key = try {
        SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).encoded
    } finally { spec.clearPassword() }
    return Cipher.getInstance("AES/GCM/NoPadding").apply {
        init(mode, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        updateAAD(header)
        key.fill(0)
    }
}

fun Archive.seal(password: CharArray): ByteArray {
    require(password.size >= 10)
    val bytes = ByteArrayOutputStream()
    DataOutputStream(bytes).use { out ->
        fun text(value: String) {
            val data = value.toByteArray()
            require(bytes.size() + data.size < MAX_ARCHIVE - 128)
            out.writeInt(data.size)
            out.write(data)
        }
        require(listOf(accounts.size, groups.size, entries.size).all { it <= 10000 })
        out.writeInt(accounts.size)
        accounts.forEach { text(it.name); text(it.tags); out.writeBoolean(it.pinned) }
        out.writeInt(groups.size)
        groups.forEach { group ->
            text(group.name)
            out.writeInt(group.members.size)
            group.members.forEach { text(it) }
        }
        out.writeInt(entries.size)
        entries.forEach { out.writeBoolean(it.skill); text(it.name); text(it.body); text(it.description) }
    }
    val random = SecureRandom()
    val salt = ByteArray(16).also(random::nextBytes)
    val nonce = ByteArray(12).also(random::nextBytes)
    return header + salt + nonce + cipher(Cipher.ENCRYPT_MODE, password, salt, nonce).doFinal(bytes.toByteArray())
}

fun openArchive(input: InputStream, password: CharArray): Archive {
    val stream = DataInputStream(input)
    fun take(n: Int) = ByteArray(n).also(stream::readFully)
    require(take(header.size).contentEquals(header))
    val salt = take(16)
    val nonce = take(12)
    val encrypted = ByteArrayOutputStream()
    val buffer = ByteArray(8192)
    while (true) {
        val n = stream.read(buffer)
        if (n < 0) break
        require(n > 0 && encrypted.size() + n <= MAX_ARCHIVE)
        encrypted.write(buffer, 0, n)
    }
    val plain = cipher(Cipher.DECRYPT_MODE, password, salt, nonce).doFinal(encrypted.toByteArray())
    val source = DataInputStream(plain.inputStream())
    fun count() = source.readInt().also { require(it in 0..10000) }
    fun text(): String {
        val length = source.readInt()
        require(length in 0..source.available())
        return ByteArray(length).also(source::readFully).decodeToString(throwOnInvalidSequence = true)
    }
    fun name() = text().also { require(it.isNotBlank()) }
    val accounts = List(count()) { SavedAccount(name(), text(), source.readBoolean()) }
    val names = accounts.map { it.name }.toSet()
    require(names.size == accounts.size)
    val groups = List(count()) {
        val title = name()
        val members = List(count().also { require(it in 2..50) }) { name() }
        require(members.distinct().size == members.size && names.containsAll(members))
        SavedGroup(title, members)
    }
    val entries = List(count()) { Entry(source.readBoolean(), name(), text(), text()) }
    require(source.available() == 0)
    return Archive(accounts, groups, entries)
}

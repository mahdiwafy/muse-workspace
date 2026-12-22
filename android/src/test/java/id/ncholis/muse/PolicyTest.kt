package id.ncholis.muse

import org.junit.Assert.*
import org.junit.Test

class PolicyTest {
    @Test fun catatanVersiHanyaMemuatVersiAndroidYangDipasang() {
        val changelog = """
            ## [0.4.0] - 2026-12-21
            - Catatan Windows.
            ## Android 0.1.0-beta06 - Belum dirilis
            - Impor `.md`.
            - Catatan versi.
            ## Android 0.1.0-beta05 - 2026-12-21
            - Pembaruan APK.
        """.trimIndent()
        assertEquals(listOf("Impor .md.", "Catatan versi."), androidReleaseNotes(changelog.lineSequence(), "0.1.0-beta06"))
        assertTrue(androidReleaseNotes(changelog.lineSequence(), "0.1.0-beta0").isEmpty())
    }

    @Test fun unduhanMediaHanyaDariMuseDanCdn() {
        assertNotNull(mediaUrl("https://muse.ai/media/image.png"))
        assertNotNull(mediaUrl("https://scontent.fbcdn.net/video.mp4?file=1"))
        assertNull(mediaUrl("http://muse.ai/media/image.png"))
        assertNull(mediaUrl("https://muse.ai.example.com/image.png"))
        assertNull(mediaUrl("https://muse.ai@192.168.0.1/video.mp4"))
        assertNull(mediaUrl("https://muse.ai:8443/media/image.png"))
    }

    @Test fun urutanVersiAndroid() {
        val sorted = listOf("0.1.0", "0.1.0-beta10", "0.2.0-beta01", "0.1.0-beta09")
            .mapNotNull(::androidVersion).sorted().map { it.name }
        assertEquals(listOf("0.1.0-beta09", "0.1.0-beta10", "0.1.0", "0.2.0-beta01"), sorted)
        assertNull(androidVersion("v0.4.0"))
        assertNull(androidVersion("0.1.0-beta05/test"))
    }

    @Test fun imporMarkdownSebagaiPrompt() {
        val markdown = "# Ringkas dokumen ##\r\n\r\n- Pertahankan istilah aslinya."
        val prompt = parsePromptMarkdown("\uFEFF$markdown", "produk.md")
        assertFalse(prompt.skill)
        assertEquals("Ringkas dokumen", prompt.name)
        assertEquals(markdown, prompt.body)
        assertEquals("Daftar ide", parsePromptMarkdown("Tulis lima ide.", "Daftar ide.MD").name)
        assertTrue(runCatching { parsePromptMarkdown("  \n", "kosong.md") }.isFailure)
        assertTrue(runCatching { parsePromptMarkdown("Isi", "dokumen.pdf") }.isFailure)
    }

    @Test fun sepuluhKotakKuota() {
        for (n in 0..100) {
            val parts = List(10) { quotaPart(n, it) }
            assertEquals(n.toFloat(), parts.sum() * 10f, .001f)
            assertTrue(parts.all { it in 0f..1f })
        }
        assertEquals(.2f, quotaPart(82, 8), .001f)
    }

    @Test fun hapusDrafSatuAkun() {
        val drafts = Drafts()
        drafts.write("A", "1", "Satu")
        drafts.write("B", "1", "Dua")
        drafts.pending = "A" to "Konteks"
        drafts.forget("A")
        assertEquals("", drafts.read("A", "1"))
        assertNull(drafts.pending)
        assertEquals("Dua", drafts.read("B", "1"))
    }
    @Test fun smartGroupFlow() = kotlinx.coroutines.runBlocking {
        val calls = mutableListOf<Pair<String, String>>()
        val team = listOf("A", "B", "C")
        assertTrue(runGroup(Mode.TeamLeader, team, "Tanya", role = { if (it == "B") "Peneliti" else "" }) { id, prompt ->
            calls.add(id to prompt)
            "Hasil $id"
        })
        assertEquals(team + "A", calls.map { it.first })
        assertTrue(calls[1].second.contains("Peneliti") && calls[1].second.contains("> Hasil A"))
        assertTrue(calls.last().second.contains("Hasil C"))
        calls.clear()
        assertFalse(runGroup(Mode.TeamLeader, team, "Tanya") { id, prompt -> calls.add(id to prompt); null })
        assertEquals(1, calls.size)
        assertFalse(runGroup(Mode.Network, team, "Tanya") { _, _ -> error("Kirim otomatis") })
        assertFalse(runGroup(Mode.Hybrid, team, "Tanya") { _, _ -> error("Tanpa kutipan") })
        assertTrue(runGroup(Mode.Hybrid, team, "Tanya", "satu\ndua") { _, prompt ->
            assertTrue(prompt.contains("> satu\n> dua"))
            "OK"
        })
        Unit
    }

    @Test fun grupDenganTigaAkun() = kotlinx.coroutines.runBlocking {
        val members = listOf("A", "B", "C")
        for (mode in listOf(Mode.Serentak, Mode.Estafet, Mode.Tinjau)) {
            val calls = mutableListOf<Pair<String, String>>()
            assertTrue(runGroup(mode, members, "Tanya") { id, prompt ->
                calls.add(id to prompt)
                "Hasil $id"
            })
            assertEquals(if (mode == Mode.Tinjau) members + "A" else members, calls.map { it.first })
            when (mode) {
                Mode.Serentak -> assertTrue(calls.all { it.second == "Tanya" })
                Mode.Estafet -> assertTrue(calls.last().second.contains("Hasil B"))
                Mode.Tinjau -> assertTrue(members.all { calls.last().second.contains("Hasil $it") })
                else -> error("Mode di luar pengujian")
            }
        }
    }

    @Test fun grupGagalTidakMeneruskanJawaban() = kotlinx.coroutines.runBlocking {
        for (mode in listOf(Mode.Serentak, Mode.Estafet, Mode.Tinjau)) {
            val calls = mutableListOf<Int>()
            assertFalse(runGroup(mode, listOf(1, 2, 3), "Tanya") { id, _ ->
                calls.add(id)
                if (id == 2) null else "Jawaban"
            })
            assertEquals(if (mode == Mode.Estafet) listOf(1, 2) else listOf(1, 2, 3), calls)
        }
    }

    @Test fun drafTerpisahAntarAkunDanObrolan() {
        val drafts = Drafts()
        drafts.write("A", "1", "Draf")
        assertEquals("", drafts.read("B", "1"))
        assertEquals("", drafts.read("A", "2"))
        assertEquals("Draf", drafts.read("A", "1"))
    }

    @Test fun eksporTidakMemotongDaftar() {
        val rows = List(190) { "Muse" to "Contoh $it" }
        val result = markdown(rows)
        assertEquals(rows.size, result.lineSequence().count { it == "## Muse" })
        assertTrue(result.contains("Riwayat dapat terpotong"))
        assertTrue(result.trimEnd().endsWith("Contoh 189"))
    }
    @Test fun cadanganAndroid() {
        val first = SavedAccount("A", "tim", true)
        val second = SavedAccount("B", "", false)
        val entry = Entry(false, "Contoh", "Teks".repeat(20000))
        val data = Archive(listOf(first, second), listOf(SavedGroup("Grup", listOf("A", "B"))),
            listOf(entry, Entry(true, "Skill", "Isi", "Deskripsi")))
        val key = java.util.UUID.randomUUID().toString().toCharArray()
        val sealed = data.seal(key)
        val restored = openArchive(sealed.inputStream(), key)
        assertEquals(data.accounts, restored.accounts)
        assertEquals(data.groups, restored.groups)
        assertEquals(data.entries.map { it.body }, restored.entries.map { it.body })
        val merged = restored.additions(listOf("a"), emptyList(), listOf(entry))
        assertEquals(listOf(second), merged.accounts)
        assertTrue(merged.groups.isEmpty())
        assertEquals("Skill", merged.entries.single().name)
        assertTrue(runCatching { openArchive(sealed.inputStream(), key.reversedArray()) }.isFailure)
        sealed[sealed.lastIndex] = (sealed.last().toInt() xor 1).toByte()
        assertTrue(runCatching { openArchive(sealed.inputStream(), key) }.isFailure)
        assertTrue(runCatching { openArchive(byteArrayOf(0).inputStream(), key) }.isFailure)
    }
    @Test fun tautanProduk() {
        assertTrue(validProduct("https://lynk.id/nrcois/produk-1"))
        for (url in listOf("http://lynk.id/nrcois/a", "https://lynk.id.example/nrcois/a",
            "https://lynk.id/nrcois/../lain", "https://lynk.id@contoh.com/nrcois/a",
            "https://lynk.id/lain/a", "javascript:void(0)")) assertFalse(validProduct(url))
    }

    @Test fun konteksGrup() {
        assertEquals("Tanya", groupPrompt("Tanya", emptyList(), false))
        val review = groupPrompt("Tanya", listOf("A\nB", "C"), true)
        assertTrue(review.contains("Tinjau"))
        assertTrue(review.endsWith("> A\n> B\n\n> C"))
        assertTrue(groupPrompt("Tanya", listOf("A"), false).contains("Lanjutkan"))
    }
    @Test fun bacaSkill() {
        val skill = parseSkill("\uFEFF---\r\nname: 'uji'\r\ndescription: >\n  satu\n  dua\n---\nTeks")
        assertEquals("uji", skill.name)
        assertEquals("satu dua", skill.description)
        assertEquals("Teks\n\n---\n\nPesan", skill.insert("Pesan"))
        assertEquals("Awal\nAkhir", Entry(false, "uji", "Akhir").insert("Awal"))
        assertTrue(runCatching { parseSkill("---\ndescription: x\n---\ny") }.isFailure)
        assertTrue(runCatching { parseSkill("name: salah") }.isFailure)
    }

    @Test fun batasiKonteks() {
        val chat = (1..13).map { Message(it % 2 == 1, "pesan-$it.", it.toString()) }
        val preview = contextDraft(chat)
        assertFalse(preview.contains("pesan-1."))
        assertTrue(preview.contains("Muse: pesan-2."))
        assertTrue(preview.endsWith("Saya: pesan-13."))
        val long = contextDraft(listOf(Message(true, "😀".repeat(9000), "a")))
        assertEquals(8000, long.codePointCount(0, long.length))
        assertEquals("", contextDraft(emptyList()))
    }
    @Test fun pisahkanDraf() {
        val drafts = Drafts()
        drafts.write("a", "utama", "satu")
        drafts.write("b", "utama", "dua")
        drafts.write("a", "lain", "tiga")
        assertEquals("satu", drafts.read("a", "utama"))
        assertEquals("dua", drafts.read("b", "utama"))
        drafts.write("a", "utama", "")
        assertEquals("", drafts.read("a", "utama"))
        assertEquals("tiga", drafts.read("a", "lain"))
    }
    @Test fun pilihAkun() {
        val a = Account("a", "A", "", false, "Sisa 0%", 20, "", 0)
        val b = a.copy(id = "b", quota = "Sisa 5%", extra = -1)
        val c = a.copy(id = "c", quota = "Perlu masuk")
        assertEquals(b, bestAccount(listOf(a, b, c)))
        assertEquals(a, bestAccount(listOf(a, c)))
        assertNull(bestAccount(listOf(c, a.copy(extra = 100))))
    }
    @Test fun batasHalaman() {
        assertTrue(allowed("https://muse.ai/chat", true))
        assertTrue(allowed("https://auth.meta.com/login"))
        assertFalse(allowed("https://auth.meta.com/login", true))
        assertFalse(allowed("https://sub.muse.ai/", true))
        listOf(null, "http://muse.ai/", "https://muse.ai.example/", "https://evilmuse.ai",
            "https://user@muse.ai", "https://muse.ai:8080", "javascript:void(0)").forEach {
            assertFalse(allowed(it))
        }
    }

    @Test fun sisaKuota() {
        assertEquals("Sisa 75%", remaining(25))
        assertEquals("Sisa 0%", remaining(100))
        assertEquals("Kuota belum terbaca", remaining(-1))
    }
}

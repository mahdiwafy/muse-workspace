<p align="center"><img src=".github/assets/logo.svg" width="68" alt=""></p>
<h1 align="center">Muse Workspace</h1>
<p align="center">Pindah akun tanpa login ulang. Pantau semua Muse di satu papan dan bagi tugas dalam satu tim.</p>

<p align="center">
  <a href="https://github.com/ncholis/muse-workspace/releases/download/v0.7.0/muse-workspace_0.7.0_x64-setup.exe"><img src="https://img.shields.io/badge/Windows-0.7.0%20%C2%B7%20EXE-2563EB?style=for-the-badge" alt="Unduh Windows 0.7.0 EXE"></a>
  <a href="https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta11/MuseWorkspace-beta.apk"><img src="https://img.shields.io/badge/Android-Beta%2011%20%C2%B7%20APK-087F5B?style=for-the-badge" alt="Unduh Android Beta 11 APK"></a>
</p>
<p align="center"><strong>Indonesia</strong> · <a href="./README.en.md">English</a></p>

<p align="center">
  <a href=".github/assets/muse-workspace.png"><img src=".github/assets/muse-workspace.png" width="100%" alt="Papan enam akun Muse di laptop dengan sisa kuota, balasan terakhir, dan tombol persetujuan, serta daftar akun di browser HP"></a>
  <br>
  <sub>Tema terang di laptop dan tema Nila di browser HP. Semua akun dan percakapan adalah contoh.</sub>
</p>

<p align="center"><a href="#yang-baru-di-070">Yang baru</a> &nbsp; · &nbsp; <a href="#perbandingan-fitur">Perbandingan fitur</a> &nbsp; · &nbsp; <a href="#smart-group">Smart Group</a> &nbsp; · &nbsp; <a href="#instalasi-windows">Instalasi Windows</a> &nbsp; · &nbsp; <a href="#android-mandiri">Android mandiri</a> &nbsp; · &nbsp; <a href="#akses-dari-hp">Akses dari HP</a> &nbsp; · &nbsp; <a href="#backup-dan-privasi">Backup dan privasi</a> &nbsp; · &nbsp; <a href="#solusi-cepat">Solusi cepat</a></p>

## Mulai di perangkatmu

Pilih **Windows** untuk memakai beberapa AI dalam satu grup atau mengatur VPN per akun. Pilih **Android** untuk memakai Muse saat laptop mati.

| Unduhan | Versi | Persyaratan |
| --- | --- | --- |
| [Installer Windows (.exe)](https://github.com/ncholis/muse-workspace/releases/download/v0.7.0/muse-workspace_0.7.0_x64-setup.exe) | [0.7.0](https://github.com/ncholis/muse-workspace/releases/tag/v0.7.0) | Windows 10 atau 11 x64, WebView2 |
| [Aplikasi Android (.apk)](https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta11/MuseWorkspace-beta.apk) | [0.1.0-beta11](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta11) | Android 9 ke atas, Android System WebView |

**Ingin memakai sesi laptop di HP?** Gunakan [browser HP lewat Tailscale](#akses-dari-hp) dan biarkan laptop menyala. APK menyimpan sesi sendiri. Akun, prompt, dan skill tidak otomatis tersinkron antarperangkat.

1. Ikuti [instalasi Windows](#instalasi-windows) atau [panduan APK](#android-mandiri).
2. Masuk ke [akun pertama](#akun-pertama) dan perbarui kuota.
3. Buka chat atau tambahkan akun kedua untuk mencoba [Smart Group](#smart-group).

## Yang baru di 0.7.0

<table>
  <tr>
    <td width="50%" valign="top">
      <img src=".github/assets/chat-tim.png" alt="Kartu akun dengan tombol Izinkan dan Tolak di samping chat tim">
      <h3>Papan akun dan chat tim</h3>
      <p>Setiap Muse punya kartu berwarna. Cincin di avatar menunjukkan sisa kuota, balasan terakhir langsung terbaca, dan izin bisa dijawab dari kartunya. Di layar lebar, chat tim tampil di sampingnya.</p>
    </td>
    <td width="50%" valign="top">
      <img src=".github/assets/tema.png" alt="Daftar akun dalam tema Terang, Gelap, Nila, dan Meja">
      <h3>Empat tema</h3>
      <p>Terang, Gelap, Nila, dan Meja tersedia di Windows dan Android. Perpindahan menu, kartu, dan pesan bergerak halus. Di Windows, animasi bisa dimatikan di Pengaturan.</p>
    </td>
  </tr>
</table>

- **Chat antar-Muse.** Tulis sekali di [Smart Group](#smart-group), lalu Muse ketua meneruskan pesan ke kontak yang dipilih. Grup bisa berisi 2–50 anggota.
- **Hubungkan sekali tekan.** Anggota tersambung ke ketua tanpa membuka jendela Muse satu per satu.
- **Persetujuan otomatis.** Tersedia di Pengaturan dan mati sejak awal.
- **Jendela kecil.** Pantau satu akun sambil membuka aplikasi lain. Di Windows, Anda juga bisa mengetik di sana.
- **Impor `.txt`.** Skills dan Prompt cepat menerima `.md` maupun `.txt`.
- **Chat Android lebih stabil.** Aplikasi tidak lagi berhenti saat chat dibuka kembali.

### Riwayat rilis

| Rilis | Tanggal | Sorotan |
| --- | --- | --- |
| [Windows 0.7.0](https://github.com/ncholis/muse-workspace/releases/tag/v0.7.0) | 23 Des 2026 | Tampilan baru, persetujuan di kartu akun, chat antar-Muse, jendela kecil |
| [Android 0.1.0-beta11](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta11) | 23 Des 2026 | Nama kontak di chat grup tidak lagi terpotong |
| [Android 0.1.0-beta10](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta10) | 23 Des 2026 | Tampilan yang sama, **Hubungkan**, perbaikan chat yang berhenti |
| Windows 0.6.0 · Android beta09 | 21 Des 2026 | Lencana balasan baru, notifikasi yang membuka akun terkait, dan status persetujuan |

Daftar lengkap ada di [CHANGELOG.md](CHANGELOG.md).

## Perbandingan fitur

### Akun dan percakapan

| Fitur | Windows | APK Android |
| --- | --- | --- |
| Beberapa akun dengan sesi terpisah | Ya | Perlu WebView yang mendukung beberapa profil |
| Cari akun, filter, tag, dan sematan | Ya | Pencarian dan filter muncul saat ada beberapa akun |
| Sisa kuota dan pemilihan akun terbaik | Ya | Ya |
| Balasan terakhir dan status menulis di daftar akun | Ya | Ya |
| Tombol persetujuan Muse di daftar akun | Ya | Ya |
| Jendela kecil untuk satu akun | Selalu di atas, bisa mengetik | Hanya untuk melihat |
| Hentikan balasan yang sedang ditulis | Ya | Ya |
| Berpindah akun saat chat | Pilih akun di panel kiri | Ketuk nama akun di atas chat |
| Mode teks dan halaman asli Muse | Ya | Ya |
| Lanjut di akun lain dengan konteks | Ya | Ya, tinjau draf sebelum mengirim |
| Foto dan dokumen | Lewat halaman Muse di laptop | Ketuk **+** di kolom pesan, lalu periksa di halaman Muse |
| Ekspor teks ke Markdown | Chat dan grup | Hingga 80 pesan chat yang dimuat atau hasil grup selama ruang terbuka |

<details>
<summary><strong>Grup, skill, dan tugas</strong></summary>

| Fitur | Windows | APK Android |
| --- | --- | --- |
| [Smart Group](#smart-group) · obrolan antar-Muse | Di laptop. Ketua ditambah kontak Muse Network | Ketua ditambah kontak Muse Network |
| Jumlah anggota grup | 2–50 | 2–50 |
| Hubungkan anggota dengan ketua sekali tekan | Ya | Ya |
| Gelembung chat dengan nama dan jam | Ya | Ya |
| Gambar dan berkas di chat grup | Maksimal 4 berkas, total 15 MB | Maksimal 4 berkas, total 15 MB |
| Persetujuan otomatis | Opsional, mati sejak awal | Opsional, mati sejak awal |
| Chat grup di samping papan akun | Di layar lebar | — |
| Pilih kontak penerima | Ya | Ya |
| Mode Serentak, Tinjau, Estafet, Team Leader, dan Hybrid | Hanya untuk grup berisi AI lain saja, atau saat dibuka dari HP | — |
| Diskusi lanjutan otomatis | Hanya pada grup dengan mode | — |
| Claude Code, Codex, dan API kompatibel OpenAI di grup | Pada grup dengan mode | — |
| Prompt cepat dan impor skill `.md` atau `.txt` | Ya | Ya |
| Impor `.md` atau `.txt` ke Prompt cepat | Ya, maksimal 256 KB | Ya, maksimal 256 KB |
| Pindai folder untuk mengimpor banyak skill | Ya | — Impor satu berkas per kali |
| Katalog produk Premium | Ya | Ya |
| Lihat jadwal tugas Muse | Ya | Ya |
| Notifikasi | Notifikasi Windows | Saat sesi chat atau putaran grup aktif |

</details>

<details>
<summary><strong>VPN dan penyimpanan</strong></summary>

| Fitur | Windows | APK Android |
| --- | --- | --- |
| WireGuard khusus Muse | Ya | Eksperimental, satu jalur untuk semua akun |
| Proxy dan pilihan VPN per akun | Ya | Belum ada |
| Pemeriksaan negara tujuan VPN | Ya | Belum ada |
| Cadangan terenkripsi | Akun, sesi login, skill, dan prompt | Nama akun, tag, sematan, grup, skill, dan prompt |
| Pemulihan sesi login dari cadangan | Ya | — Masuk kembali setelah pemulihan |

</details>

Format cadangan Windows dan Android berbeda. Lihat [panduan cadangan Windows](#backup-dan-privasi) atau [panduan cadangan Android](#cadangan-dan-ekspor-di-android) sebelum pindah perangkat.

## Smart Group

Grup bekerja seperti grup WhatsApp untuk Muse. Ketik sekali, pilih kontak, lalu baca balasan sebagai gelembung chat.

```mermaid
sequenceDiagram
    actor U as Kamu
    participant K as Muse ketua
    participant T as Muse kontak
    U->>K: Tulis pesan di grup
    K->>T: Teruskan lewat Muse Network
    T-->>K: Balas
    K-->>U: Gelembung chat dari transkrip resmi
```

### Cara pakai

1. Buka **Grup → Buat grup**, pilih anggota, dan tentukan ketua.
2. Buka grupnya. Di Windows, **Atur tim** menunjukkan anggota yang sudah atau belum terhubung dengan ketua. Ketuk **Hubungkan**; persetujuan di anggota dan konfirmasi di ketua ditekan otomatis. Bila nama kontaknya tidak terpasang otomatis, pilih dari daftar. Di Android, ketuk **Hubungkan** di chat grup.
3. Tulis pesan dan kirim. Kotak pesan menyebut siapa penerimanya.

Yang perlu diketahui:

- Muse tidak menyediakan kolom ketik antar-Muse. Aplikasi menitipkan pesanmu ke Muse ketua, yang meneruskannya. Tiap kiriman memakai kuota akun ketua, dan balasan memakai kuota pemilik kontak.
- Daftar penerima berasal dari kontak Muse Network milik ketua, bukan dari daftar anggota grup lokal. Nama kontak bisa berbeda dari nama akun di aplikasi.
- Gelembung **Diteruskan Muse…** berarti pesan sudah diserahkan ke ketua dan belum tampil di transkrip.
- Kolom chat menampilkan avatar peserta, gambar, dan berkas. Ketuk lampiran untuk mengunduhnya, atau lampirkan hingga 4 berkas (total 15 MB) saat mengirim.
- Kartu persetujuan dan saran balasan Muse tiap anggota juga tampil di kolom chat. Tombolnya hanya ditekan bila Anda mengetuknya, kecuali persetujuan otomatis dinyalakan.
- Bila Muse meminta persetujuan berbagi, tinjau lewat kartunya di kolom chat, atau lewat **Buka di Muse** (Windows) atau **Buka Muse** (Android). Persetujuan hanya ditekan otomatis bila Anda menyalakannya di **Pengaturan**.
- Obrolan Network di Windows hanya tersedia langsung di laptop.

> [!IMPORTANT]
> Isi pesan grup dibaca oleh Muse milik orang lain. Kirim hanya yang boleh mereka ketahui.

## Instalasi Windows

Siapkan **Windows 10 atau 11**, koneksi internet, dan **Microsoft Edge WebView2 Runtime**. Pilih salah satu cara berikut.

### Lewat installer

Jika ingin memasang tanpa kompilasi, buka [rilis terbaru](https://github.com/ncholis/muse-workspace/releases/latest).

1. Unduh berkas `.exe` di bagian **Assets**, lalu jalankan.
2. Installer belum ditandatangani, jadi Windows bisa menampilkan peringatan SmartScreen. Cocokkan dulu checksum SHA-256 di catatan rilis dengan hasil `Get-FileHash`.
3. Buka **muse-workspace** dari menu Start.

Perubahan tiap versi ada di [CHANGELOG.md](CHANGELOG.md). Rilis belum tentu memuat perubahan terbaru di `main`. Untuk itu, gunakan cara dari kode sumber.

> [!IMPORTANT]
> Versi `mulai.cmd` menyimpan data di folder `.data` dalam proyek. Versi installer memakai `%LOCALAPPDATA%\io.github.ncholis.muse-workspace`. Jika berganti versi, [buat backup](#backup-dan-privasi) terlebih dahulu agar akun dapat dipulihkan.

<details>
<summary><strong>Untuk pengembang · Bangun dari kode sumber</strong></summary>

### Dari kode sumber

Gunakan cara ini untuk mendapatkan perbaikan terbaru di `main`. Siapkan sekitar **5 GB** ruang kosong. Buka PowerShell dan pasang alat yang belum tersedia.

```powershell
winget install --id Git.Git --exact
winget install --id Rustlang.Rustup --exact
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --exact
```

**Tutup lalu buka kembali PowerShell** agar perintah baru dikenali. Jalankan dari folder tempat Anda ingin menyimpan proyek.

```powershell
git clone https://github.com/ncholis/muse-workspace.git
Set-Location muse-workspace
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
cargo build --locked -p muse-workspace --features desktop
.\mulai.cmd
```

Build pertama bisa memakan beberapa menit. Untuk pemakaian berikutnya, cukup klik dua kali **`mulai.cmd`**. Program berjalan di tray tanpa jendela terminal.

</details>

## Akun pertama

1. Saat pertama dijalankan, aplikasi membuka browser. Jika belum terbuka, klik kanan ikon di dekat jam Windows, lalu pilih **Buka muse-workspace**.
2. Tekan **Tambah**, beri nama akun, lalu pilih **Tambah dan login**.
3. Masuk ke Muse di jendela laptop. Tunggu pemberitahuan **berhasil login** sebelum menutup jendela itu.
4. Pilih akun di daftar. Jika daftar obrolan sampingan masih kosong, versi terbaru membuka **New side chat** secara otomatis. Anda sendiri yang mengirim pesan pertama.

Di browser yang sudah terhubung, buka [localhost:7878](http://localhost:7878). Gunakan menu **⋯** pada akun untuk mengganti nama, menyematkan akun, login ulang, atau mengekspor obrolan.

## Android mandiri

[Unduh APK Android 0.1.0-beta11](https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta11/MuseWorkspace-beta.apk) · [Catatan rilis dan SHA-256](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta11)

Versi beta untuk Android 9 atau lebih baru ini terhubung langsung ke Muse tanpa laptop atau Tailscale. Daftar akun, kuota, dan chat teks menggunakan Kotlin dan Jetpack Compose. Login dan halaman Muse berjalan di Android System WebView. Gunakan versi WebView terbaru. Login penyedia tertentu bisa menolak browser tertanam.

Buka **Pengaturan** untuk memeriksa pembaruan APK. Jika ada versi baru, **Unduh pembaruan** membuka halaman rilis GitHub. Pilih **Catatan versi** untuk membaca perubahan APK yang terpasang, termasuk saat offline.

Untuk memperbarui dari alfa, pasang APK beta di atas aplikasi yang ada. Beta memakai sertifikat uji yang sama dengan alfa dari pembuat yang sama. Jika Android menolak karena tanda tangan berbeda, jangan hapus versi lama sebelum menyimpan data yang dibutuhkan. Build dari komputer lain biasanya memakai sertifikat berbeda.

Untuk membuat APK uji dari root repositori di Windows, siapkan JDK 17 atau 21, Android SDK Platform 35, Build Tools 35.0.0, dan arahkan `ANDROID_HOME` ke SDK.

```powershell
.\android\gradlew.bat -p android assembleBeta testBetaUnitTest
```

1. Pasang `android/build/outputs/apk/beta/MuseWorkspace-beta.apk` di HP uji.
2. Pilih **Tambah**, beri nama lokal, lalu masuk di halaman Muse. Pilih obrolan yang diinginkan.
3. Ketuk baris akun untuk membuka tampilan asli Muse. Tab **Chat** membuka akun terakhir. Jika ada beberapa akun, ketuk nama di atas chat untuk berpindah tanpa menyalin pesan. Untuk membawa konteks, gunakan **⋮ → Lanjut di akun lain**.
4. Ketuk angka persen di kartu akun untuk melihat detail kuota. Pilih **⋮ → Perbarui kuota** untuk satu akun atau tekan tombol pembaruan di atas daftar untuk semua akun. Pencarian dan filter muncul jika ada beberapa akun. Penambahan akun kedua memerlukan dukungan profil terpisah di WebView.
5. Pilih **Obrolan baru** dari menu **⋮** untuk memulai percakapan. Untuk mode teks, ketuk **Chat teks** di atas halaman Muse. Untuk kembali, pilih **⋮ → Lihat halaman Muse**. Mode teks membaca hingga 80 pesan terakhir yang dimuat.

**Membaca sisa kuota.** Cincin penuh di avatar berarti 100% kuota paket tersisa. Angka **0%** berarti kuota habis, **—** berarti data belum tersedia, dan **∞** berarti tanpa batas. Muse memberikan persentase pemakaian. Jumlah token persis tidak ditampilkan. Jika pembaruan gagal, **Kuota terakhir** menandai data lama dan **Akun terbaik** melewati akun itu. Ketuk **Tampilkan semua** untuk menghapus filter dan pencarian.

**Menghapus akun dari HP.** Pilih **⋮ → Hapus akun**, periksa grup yang terdampak, lalu pilih **Hapus dari HP**. Tindakan ini menghapus profil lokal, sesi login dan draf akun tersebut. Grup yang tersisa kurang dari dua anggota ikut dihapus. Akun dan percakapan di layanan Muse tetap ada.

Untuk melampirkan foto atau dokumen, ketuk **+** di samping kolom pesan, lalu **Pilih berkas**. Pilih berkas di Android, lalu periksa lampiran dan teks di halaman Muse sebelum mengirim. Muse dapat mulai mengunggah berkas saat dipilih.

Draf mode teks tersimpan sementara di memori. Draf bisa hilang ketika proses aplikasi berhenti atau riwayat yang dimuat berubah. Jika pengiriman belum pasti, cek halaman Muse sebelum mengirim ulang.

### VPN khusus Muse di Android

1. Siapkan berkas WireGuard `.conf` khusus HP dari penyedia tepercaya. Gunakan satu peer, Endpoint, DNS dan rute penuh IPv4. Jika memakai alamat atau DNS IPv6, sertakan rute penuh IPv6. Berkas dengan daftar aplikasi khusus tidak didukung.
2. Ketuk **Akun → Atur VPN → Pilih berkas WireGuard**. Tinjau konfirmasi, lalu setujui permintaan Android. VPN lain di HP bisa terputus. Hanya aplikasi Muse Workspace yang masuk ke jalur ini. Browser eksternal tidak ikut.
3. Tunggu **VPN aktif**. Aplikasi memeriksa jaringan VPN, resolusi nama Muse dan respons WireGuard. Jika gagal atau koneksi terputus, akses akun, grup dan tugas dijeda. Pilih ulang berkas untuk menyambungkan kembali. Untuk keluar, ketuk **Putuskan dan jeda Muse**, lalu **Gunakan jaringan biasa** dan konfirmasi.

Konfigurasi hanya dipakai di memori dan tidak disertakan dalam cadangan. Setelah proses berhenti, pilih kembali berkas sebelum melanjutkan. Koneksi WireGuard berhasil diuji pada satu HP. Mode ini masih eksperimental. Semua akun memakai satu jalur. Proxy, pilihan jalur per akun dan verifikasi negara seperti di Windows belum tersedia di Android.

### Skills dan prompt di Android

- **Skills → Premium** menampilkan katalog produk. Ketuk **Lihat & beli** untuk melihat harga dan melanjutkan di Lynk lewat browser. APK menyertakan salinan katalog dan memeriksa pembaruan saat tab dibuka, maksimal sekali tiap enam jam setelah berhasil.
- Di tab **Skills**, buat instruksi atau pilih **Prompt cepat** untuk menyimpan pesan yang sering dipakai. Ketuk nama untuk mengedit. Koleksi dipakai bersama oleh akun di HP ini.
- **Impor .md atau .txt** di tab Skills membaca satu dokumen UTF-8 hingga 1 MB dengan kolom `name` di antara baris `---`. Periksa instruksi sebelum menyimpan. Berkas lain di folder yang sama tidak ikut dibaca.
- Di mode teks, ketuk pintasan di atas kolom pesan atau ketik `/` diikuti nama. Skill diletakkan sebelum draf dan prompt ditambahkan setelahnya. Periksa teks sebelum menekan **Kirim**.
- Pilih **⋮ → Lanjut di akun lain** untuk meninjau hingga 12 pesan teks terakhir dengan batas 8.000 karakter. Hapus informasi yang tidak ingin dibawa, pilih akun yang sudah masuk, lalu ketuk **Buka akun**. Pilih obrolan tujuan dan tekan **Sisipkan** untuk menambahkannya ke draf. Lampiran tidak ikut dipindahkan.

Sesi dan prompt Windows tidak disalin. Untuk keluar, gunakan menu Muse. Menghapus data aplikasi Android menghapus sesi, nama akun, skill dan prompt lokal di HP. Login, pembacaan kuota, impor skill, dan pengiriman prompt di obrolan baru sudah diuji di Android 16. Pemindahan konteks antara dua akun aktif masih perlu diuji.

### Cadangan dan ekspor di Android

1. Masuk ke **Setelan → Cadangkan**, pilih lokasi berkas, lalu tetapkan kata sandi minimal 10 karakter. Simpan kata sandi secara terpisah karena aplikasi tidak dapat meresetnya.
2. Cadangan Android terenkripsi berisi nama akun, tag, sematan, grup, skill dan prompt. Sesi login, draf, riwayat dan lampiran tidak ikut. Format ini khusus Android dengan batas sekitar 8 MB. Cadangan Windows memakai format lain.
3. Di HP tujuan, pilih **Pulihkan**, buka berkas, masukkan kata sandi, dan periksa jumlah data yang akan ditambahkan. Ketuk **Tambahkan**. Nama yang sudah ada dilewati. Grup hanya dipulihkan jika semua anggotanya merupakan profil baru. Masuk kembali ke setiap akun baru.

Untuk menyalin teks, pilih **⋮ → Ekspor** di chat atau **Ekspor** di ruang grup. Berkas Markdown tidak dienkripsi. Chat memuat hingga 80 pesan terakhir yang tersedia dan grup hanya menyertakan hasil selama ruang itu terbuka. Periksa jumlah pesan sebelum mengandalkan hasil ekspor.

### Grup, tugas dan notifikasi Android

- **[Smart Group](#smart-group)** membuka ruang chat Muse Network. Perbarui kuota di tab Akun, buat grup dengan 2–50 akun, lalu jadikan akun yang sudah terhubung sebagai ketua. Balasan diperbarui selama ruang grup terbuka.
- **Tugas** membaca jadwal yang ada di Muse per akun. Gunakan **Perbarui** untuk membaca ulang atau **Buka Muse** untuk mengelola tugas di halaman akun.
- Di **Setelan**, aktifkan **Notifikasi** dan izinkan lewat Android. Pemberitahuan tidak memuat isi pesan. Pemberitahuan bergantung pada sesi chat atau putaran grup yang aktif. Aplikasi tidak menjalankan layanan pemantauan setelah proses ditutup.

## Akses dari HP

Langkah ini khusus untuk membuka sesi laptop melalui browser HP. Jika Anda memakai [APK Android](#android-mandiri), lewati bagian ini.

1. Pasang [Tailscale](https://tailscale.com/download) di laptop dan HP. Masuk dengan akun yang sama dan aktifkan koneksi di kedua perangkat.
2. Di [pengaturan DNS Tailscale](https://login.tailscale.com/admin/dns), aktifkan **MagicDNS** dan **HTTPS Certificates**. Nama laptop akan tercatat di log sertifikat publik. Ganti dulu namanya jika mengandung informasi pribadi.
3. Di PowerShell laptop, jalankan `tailscale serve --bg 7878`.
4. Di browser laptop, buka **Pengaturan → Hubungkan perangkat**. Pindai kode QR dari HP dalam 10 menit dan buka tautannya.
5. Ketuk **Akun** di menu bawah untuk memilih akun. Ketuk **Chat** untuk kembali ke percakapan.

> [!WARNING]
> Gunakan **Tailscale Serve**. **Funnel** membuka akses ke internet publik. Perangkat yang terhubung bisa mengendalikan Muse dan menyetujui tindakan. Jika perangkat hilang, pilih **Cabut akses** di laptop.

Pemilihan lampiran dan login layanan lain tetap dilakukan di laptop. Akses HP lewat Tailscale sudah diuji pada perangkat sungguhan.

## Host server Linux (branch custom-ringan)

Satu host di server rumah, semua perangkat jadi klien lewat browser: login akun
dilakukan sekali di server, tidak login ulang per perangkat. Binary
`muse-workspace-server` menjalankan Chromium headless per akun (profil di folder
data, maks 2 profil aktif) dan melayani web UI yang sama di loopback.

```bash
cargo build --release --locked -p muse-workspace --features server --bin muse-workspace-server
MW_DATA_DIR=~/.local/share/muse-workspace-server MW_PORT=8092 \
  ./target/release/muse-workspace-server
tailscale serve --bg --https=443 http://127.0.0.1:8092
```

- Bind hanya `127.0.0.1`; akses dari perangkat lain lewat Tailscale Serve
  (HTTPS tailnet), jangan expose ke LAN/internet publik.
- Perangkat pertama yang pairing menjadi **admin**; kode pairing pertama ada di
  `<data>/pairing-code.txt` (0600). Perangkat lain dihubungkan dari
  **Pengaturan → Hubungkan perangkat**; centang admin hanya bila perlu.
  Backup, restore, pairing, VPN, dan login akun hanya untuk admin.
- Restore: taruh berkas `.mwb` sebagai `<data>/restore.mwb` (0600), lalu
  **Pengaturan → Pulihkan file di server** menampilkan pratinjau hitungan
  akun/sesi/skill/prompt sebelum commit; berkas terhapus setelah restore
  berhasil. Buat backup baru dengan kata sandi baru sesudahnya.
- Kunci segel data ada di `<data>/seal.key` (0600); jaga folder data seperti
  folder `.data` di Windows.
- Contoh unit systemd user dengan batas memori/CPU ada di
  `deploy/muse-workspace-server.service`.

## Backup dan privasi

- **Simpan sesi.** Di laptop, pilih **Pengaturan → Buat backup**. Gunakan kata sandi minimal 12 karakter. Simpan kata sandi dan berkas `.mwb` secara terpisah.
- **Pindah laptop.** Pilih **Pengaturan → Pulihkan**. Backup mencakup akun, sesi, skills, dan prompt. Grup, konfigurasi AI lain, serta pengaturan VPN perlu disiapkan kembali.
- **Lindungi data.** Jangan bagikan folder `.data`, kode penghubung, atau berkas konfigurasi VPN. Saat memakai AI lain di grup, teks yang dikirim ke anggota tersebut diproses oleh layanan yang dipilih.
- **Atur jaringan.** VPN global diatur di **Pengaturan → Atur VPN** dengan file WireGuard atau proxy. Lewat **⋯ → Atur VPN** pada akun, satu akun bisa memakai VPN sendiri atau dibuka tanpa VPN. Jika jalur gagal atau negara tujuan tidak sesuai, aplikasi menutup jendela Muse yang memakai jalur itu. Koneksi WebView2 ke Microsoft dan layanan AI lain di grup tetap di luar VPN ini. VPN sudah diuji dengan berbagai penyedia WireGuard, dan pembuatan video di Muse berhasil melaluinya. Ketersediaan fitur tetap ditentukan Muse dan bisa berbeda tiap akun; periksa ketentuan layanannya.

## Memperbarui aplikasi

Untuk versi kode sumber, klik kanan ikon di dekat jam Windows dan pilih **Keluar**. Buka PowerShell di folder proyek.

```powershell
git pull --ff-only
cargo build --locked -p muse-workspace --features desktop
.\mulai.cmd
```

Muat ulang tab browser setelah aplikasi berjalan. Untuk versi installer, buat backup, keluar dari aplikasi, lalu pasang installer yang lebih baru jika tersedia.

## Solusi cepat

| Gejala | Langkah pertama |
| --- | --- |
| Browser meminta kode atau tidak terhubung | Pastikan aplikasi berjalan. Pilih **Buka muse-workspace** dari ikon di dekat jam. |
| Halaman Muse tidak terbaca | Tekan **Tampilkan di sini**. Jika masih gagal, pilih **⋯ → Buka di laptop** dan periksa halaman Muse. |
| Akun baru masih menampilkan **New side chat** | Periksa versi yang dipakai. Pada versi lama, tekan tombol tersebut di laptop, lalu coba tampilkan lagi. |
| Akun hilang setelah berganti cara instalasi | Buka versi sebelumnya, buat backup, lalu pulihkan di versi baru. |
| Build gagal dengan `os error 32` | Pilih **Keluar** dari ikon aplikasi sebelum mengulang build. |
| `gcc` atau `dlltool` tidak ditemukan | Pastikan WinLibs sudah terpasang. Buka PowerShell baru dan periksa `gcc --version`. |

Kuota dan obrolan dibaca dari halaman Muse. Perubahan pada situs dapat memengaruhi keduanya. Jika masalah berlanjut, [laporkan kendala](https://github.com/ncholis/muse-workspace/issues/new/choose) tanpa menyertakan data akun atau isi obrolan.

---

[Keamanan](SECURITY.md) · [Kontribusi](CONTRIBUTING.md) · [Lisensi MIT](LICENSE)

Muse Workspace adalah proyek independen dan tidak berafiliasi dengan Meta. Gunakan setiap akun sesuai ketentuan layanan Muse.

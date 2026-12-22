<p align="center"><img src=".github/assets/logo.svg" width="68" alt=""></p>
<h1 align="center">Muse Workspace</h1>
<p align="center">Pindah akun tanpa login ulang. Pantau kuota dan bagi tugas dalam satu tim.</p>

<p align="center">
  <a href="https://github.com/ncholis/muse-workspace/releases/download/v0.6.0/muse-workspace_0.6.0_x64-setup.exe"><img src="https://img.shields.io/badge/Windows-0.6.0%20%C2%B7%20EXE-2563EB?style=for-the-badge" alt="Unduh Windows 0.6.0 EXE"></a>
  <a href="https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta09/MuseWorkspace-beta.apk"><img src="https://img.shields.io/badge/Android-Beta%2009%20%C2%B7%20APK-087F5B?style=for-the-badge" alt="Unduh Android Beta 09 APK"></a>
</p>
<p align="center"><strong>Indonesia</strong> · <a href="./README.en.md">English</a></p>

<p align="center">
  <a href=".github/assets/muse-workspace.png"><img src=".github/assets/muse-workspace.png" width="100%" alt="Mode teks di laptop dan daftar akun di HP yang diurutkan berdasarkan sisa kuota"></a>
  <br>
  <sub>Tema terang di laptop dan tema gelap di HP. Semua akun dan percakapan dalam gambar adalah contoh.</sub>
</p>

<p align="center"><a href="#perbandingan-fitur">Perbandingan fitur</a> &nbsp; · &nbsp; <a href="#smart-group">Smart Group</a> &nbsp; · &nbsp; <a href="#instalasi-windows">Instalasi Windows</a> &nbsp; · &nbsp; <a href="#android-mandiri">Android mandiri</a> &nbsp; · &nbsp; <a href="#akses-dari-hp">Akses dari HP</a> &nbsp; · &nbsp; <a href="#backup-dan-privasi">Backup dan privasi</a> &nbsp; · &nbsp; <a href="#solusi-cepat">Solusi cepat</a></p>

## Mulai di perangkatmu

Pilih **Windows** untuk memakai beberapa AI dalam satu grup atau mengatur VPN per akun. Pilih **Android** untuk memakai Muse saat laptop mati.

| Unduhan | Versi | Persyaratan |
| --- | --- | --- |
| [Installer Windows (.exe)](https://github.com/ncholis/muse-workspace/releases/download/v0.6.0/muse-workspace_0.6.0_x64-setup.exe) | [0.6.0](https://github.com/ncholis/muse-workspace/releases/tag/v0.6.0) | Windows 10 atau 11 x64, WebView2 |
| [Aplikasi Android (.apk)](https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta09/MuseWorkspace-beta.apk) | [0.1.0-beta09](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta09) | Android 9 ke atas, Android System WebView |

**Ingin memakai sesi laptop di HP?** Gunakan [browser HP lewat Tailscale](#akses-dari-hp) dan biarkan laptop menyala. APK menyimpan sesi sendiri. Akun, prompt, dan skill tidak otomatis tersinkron antarperangkat.

1. Ikuti [instalasi Windows](#instalasi-windows) atau [panduan APK](#android-mandiri).
2. Masuk ke [akun pertama](#akun-pertama) dan perbarui kuota.
3. Buka chat atau tambahkan akun kedua untuk mencoba [Smart Group](#smart-group).

## Perbandingan fitur

> [!NOTE]
> Tabel ini mengikuti kode di `main`. Rilis Windows 0.6.0 dan Android beta09 belum menyertakan peta Smart Group terbaru.

### Akun dan percakapan

| Fitur | Windows | APK Android |
| --- | --- | --- |
| Beberapa akun dengan sesi terpisah | Ya | Perlu WebView yang mendukung beberapa profil |
| Cari akun, filter, tag, dan sematan | Ya | Pencarian dan filter muncul saat ada beberapa akun |
| Sisa kuota dan pemilihan akun terbaik | Ya | Ya |
| Berpindah akun saat chat | Pilih akun di panel kiri | Ketuk nama akun di atas chat |
| Mode teks dan halaman asli Muse | Ya | Ya |
| Lanjut di akun lain dengan konteks | Ya | Ya, tinjau draf sebelum mengirim |
| Foto dan dokumen | Lewat halaman Muse di laptop | Ketuk **+** di kolom pesan, lalu periksa di halaman Muse |
| Ekspor teks ke Markdown | Chat dan grup | Hingga 80 pesan chat yang dimuat atau hasil grup selama ruang terbuka |

### Grup, skill, dan tugas

| Fitur | Windows | APK Android |
| --- | --- | --- |
| [Smart Group](#smart-group) · ketua dan peran | 2–6 anggota, bisa dicampur dengan AI lain | 2–3 akun Muse |
| Serentak, Tinjau, dan Estafet | Ya | Ya |
| Team Leader | Ketua membagi tugas dan menyusun hasil akhir | Sama dengan Windows |
| Muse Network | Pilih akun dan kontak di laptop, tinjau draf di Muse | Pilih akun dan kontak di HP, tinjau draf di Muse |
| Hybrid | Kutipan manual untuk seluruh grup, termasuk AI lain | Kutipan manual untuk seluruh anggota Muse |
| Progres dan hasil akhir | Status anggota, percakapan, dan tombol hasil akhir | Kartu anggota, percakapan, dan tombol hasil akhir |
| Tampilan anggota grup | Kisi dengan hingga dua halaman Muse aktif | Kartu vertikal dengan halaman Muse per anggota |
| Diskusi lanjutan otomatis | Satu hingga tiga putaran | Belum ada |
| Claude Code, Codex, dan API kompatibel OpenAI di grup | Ya | Belum ada |
| Prompt cepat dan impor `SKILL.md` | Ya | Ya |
| Impor `.md` ke Prompt cepat | Ya, maksimal 256 KB | Ya, maksimal 256 KB |
| Pindai folder untuk mengimpor banyak skill | Ya | — Impor satu berkas per kali |
| Katalog produk Premium | Ya | Ya |
| Lihat jadwal tugas Muse | Ya | Ya |
| Notifikasi | Notifikasi Windows | Saat sesi chat atau putaran grup aktif |

### VPN dan penyimpanan

| Fitur | Windows | APK Android |
| --- | --- | --- |
| WireGuard khusus Muse | Ya | Eksperimental, satu jalur untuk semua akun |
| Proxy dan pilihan VPN per akun | Ya | Belum ada |
| Pemeriksaan negara tujuan VPN | Ya | Belum ada |
| Cadangan terenkripsi | Akun, sesi login, skill, dan prompt | Nama akun, tag, sematan, grup, skill, dan prompt |
| Pemulihan sesi login dari cadangan | Ya | — Masuk kembali setelah pemulihan |

Format cadangan Windows dan Android berbeda. Lihat [panduan cadangan Windows](#backup-dan-privasi) atau [panduan cadangan Android](#cadangan-dan-ekspor-di-android) sebelum pindah perangkat.

## Smart Group

### Workspace atau Muse Network?

```mermaid
flowchart TD
    G["Smart Group"] --> W["Workspace"]
    G --> N["Muse Network"]
    W --> M["Pilih mode dan bagi peran"]
    M --> R["Baca jawaban dan ekspor hasil"]
    N --> A["Pilih akun Muse"]
    A --> C{"Kontak terlihat?"}
    C -->|Belum| I["Cek koneksi atau tinjau undangan di Muse"]
    I --> C
    C -->|Ya| D["Pilih kartu, tulis dan salin draf"]
    D --> S["Tinjau izin dan kirim di Muse"]
    S -.->|Kutip manual jika perlu| H["Hybrid · bagikan ke seluruh grup"]
    H --> R
    classDef tab fill:#163963,color:#ffffff,stroke:#6399d4
    classDef peer fill:#075c52,color:#ffffff,stroke:#39ad97
    class W tab
    class N,A,C,D,S,I peer
```

**Cara membaca peta** — Garis menghubungkan akun lokal dengan kontak yang terakhir terbaca di Muse. Nama kontak saja tidak cukup untuk memastikan identitas akun lokal lain. Di Windows, klik **Cek koneksi** di setiap kartu. Di Android, ketuk kartu, pilih **Buka di Muse**, lalu kembali ke grup. Gunakan **Kelola** untuk meninjau undangan atau izin. Peta kosong bisa berarti daftar kontak belum terbaca.

**Coba pertama kali** — Buka **Workspace**, pilih **Serentak**, lalu minta dua ide judul. Baca jawaban di **Percakapan**. Untuk menghubungi satu kontak, buka **Muse Network**. Kedua tab menyimpan draf terpisah. Untuk mengirim draf yang sudah disalin, pilih **Conversation → Ask Muse about this** di Muse. Titik bergerak menggambarkan koneksi dan tidak menandakan pengiriman data.

### Pilih cara kerja

Buka **Grup → Buat grup** atau atur grup yang sudah ada. Pilih anggota dan ketua, lalu isi peran jika perlu. Misalnya, jadikan satu akun sebagai editor, satu sebagai peneliti, dan satu sebagai penulis. Di Android, ketuk **Jadikan ketua** untuk memindahkan anggota ke urutan pertama. Pilih mode di ruang grup. Di Android, ketuk **Ganti mode**.

| Tujuan | Mode | Cara kerja |
| --- | --- | --- |
| Bandingkan ide | **Serentak** | Semua anggota menjawab secara mandiri. |
| Perbaiki draf | **Estafet** | Setiap anggota melanjutkan jawaban sebelumnya. |
| Cari pendapat kedua | **Tinjau** | Semua menjawab, lalu anggota pertama meninjau hasilnya. |
| Bagi pekerjaan | **Team Leader** | Ketua membagi tugas, anggota bekerja serentak, lalu ketua merangkum jika semua tugas berhasil. Jika rencana gagal, tugas tidak diteruskan. |
| Hubungi kontak | **Muse Network** | Klik kartu kontak, tulis tugas, lalu pilih **Salin draf → Buka di Muse**. Tempel dan periksa draf di Muse. Menambah anggota tidak otomatis membuat koneksi atau menyetujui izin. |
| Gunakan masukan kontak | **Hybrid** | Tempel kutipan hingga 12.000 karakter untuk seluruh grup. Ketua merangkum jawaban. |

> [!IMPORTANT]
> Di Windows, kutipan Hybrid masuk ke riwayat grup dan bisa diteruskan ke layanan AI lain. Bagikan hanya informasi yang boleh dibaca seluruh tim.

Pantau status anggota dan buka **Percakapan** untuk membaca urutan kerja. Pilih **Hasil akhir** setelah rangkuman berhasil dibuat. Setiap kiriman memakai kuota layanan terkait. Untuk tiga anggota, **Team Leader** memakai empat kiriman jika semua tahap berhasil. Di Android, ekspor hasil sebelum meninggalkan grup. Cadangan Android menyimpan nama dan anggota grup, sedangkan peran dan mode perlu diatur ulang setelah pemulihan ke perangkat baru.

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
cargo build --locked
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

[Unduh APK Android 0.1.0-beta09](https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta09/MuseWorkspace-beta.apk) · [Catatan rilis dan SHA-256](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta09)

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
4. Ketuk deretan kotak di sebelah nama untuk melihat detail kuota. Pilih **⋮ → Perbarui kuota** untuk satu akun atau tekan tombol pembaruan di atas daftar untuk semua akun. Pencarian dan filter muncul jika ada beberapa akun. Penambahan akun kedua memerlukan dukungan profil terpisah di WebView.
5. Pilih **Obrolan baru** dari menu **⋮** untuk memulai percakapan. Untuk mode teks, ketuk **Chat teks** di atas halaman Muse. Untuk kembali, pilih **⋮ → Lihat halaman Muse**. Mode teks membaca hingga 80 pesan terakhir yang dimuat.

**Membaca sisa kuota.** Sepuluh kotak mewakili 100% kuota paket. Angka **0%** berarti kuota habis, **—** berarti data belum tersedia, dan **∞** berarti tanpa batas. Muse memberikan persentase pemakaian. Jumlah token persis tidak ditampilkan. Jika pembaruan gagal, **Kuota terakhir** menandai data lama dan **Akun terbaik** melewati akun itu. Ketuk **Tampilkan semua** untuk menghapus filter dan pencarian.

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
- **Impor SKILL.md** membaca satu dokumen UTF-8 hingga 1 MB dengan kolom `name` di antara baris `---`. Periksa instruksi sebelum menyimpan. Berkas lain di folder yang sama tidak ikut dibaca.
- Di mode teks, ketuk pintasan di atas kolom pesan atau ketik `/` diikuti nama. Skill diletakkan sebelum draf dan prompt ditambahkan setelahnya. Periksa teks sebelum menekan **Kirim**.
- Pilih **⋮ → Lanjut di akun lain** untuk meninjau hingga 12 pesan teks terakhir dengan batas 8.000 karakter. Hapus informasi yang tidak ingin dibawa, pilih akun yang sudah masuk, lalu ketuk **Buka akun**. Pilih obrolan tujuan dan tekan **Sisipkan** untuk menambahkannya ke draf. Lampiran tidak ikut dipindahkan.

Sesi dan prompt Windows tidak disalin. Untuk keluar, gunakan menu Muse. Menghapus data aplikasi Android menghapus sesi, nama akun, skill dan prompt lokal di HP. Login, pembacaan kuota, impor skill, dan pengiriman prompt di obrolan baru sudah diuji di Android 16. Pemindahan konteks antara dua akun aktif masih perlu diuji.

### Cadangan dan ekspor di Android

1. Masuk ke **Setelan → Cadangkan**, pilih lokasi berkas, lalu tetapkan kata sandi minimal 10 karakter. Simpan kata sandi secara terpisah karena aplikasi tidak dapat meresetnya.
2. Cadangan Android terenkripsi berisi nama akun, tag, sematan, grup, skill dan prompt. Sesi login, draf, riwayat dan lampiran tidak ikut. Format ini khusus Android dengan batas sekitar 8 MB. Cadangan Windows memakai format lain.
3. Di HP tujuan, pilih **Pulihkan**, buka berkas, masukkan kata sandi, dan periksa jumlah data yang akan ditambahkan. Ketuk **Tambahkan**. Nama yang sudah ada dilewati. Grup hanya dipulihkan jika semua anggotanya merupakan profil baru. Masuk kembali ke setiap akun baru.

Untuk menyalin teks, pilih **⋮ → Ekspor** di chat atau **Ekspor** di ruang grup. Berkas Markdown tidak dienkripsi. Chat memuat hingga 80 pesan terakhir yang tersedia dan grup hanya menyertakan hasil selama ruang itu terbuka. Periksa jumlah pesan sebelum mengandalkan hasil ekspor.

### Grup, tugas dan notifikasi Android

- **[Smart Group](#smart-group)** memakai dua atau tiga akun Muse yang sudah terhubung. Perbarui kuota di tab Akun sebelum memilih anggota. Setiap kiriman otomatis membuka obrolan sampingan baru. Tetap di ruang grup selama putaran berlangsung. Kartu anggota menampilkan status dan jawaban terakhir. Setelah putaran selesai, ketuk **Buka Muse** di kartu untuk melihat halaman anggota, atau pilih **Percakapan** untuk melihat riwayat gabungan. Hasil lokal hanya tampil selama ruang itu terbuka. Menghentikan putaran tidak menarik pesan yang sudah terkirim.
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

## Backup dan privasi

- **Simpan sesi.** Di laptop, pilih **Pengaturan → Buat backup**. Gunakan kata sandi minimal 12 karakter. Simpan kata sandi dan berkas `.mwb` secara terpisah.
- **Pindah laptop.** Pilih **Pengaturan → Pulihkan**. Backup mencakup akun, sesi, skills, dan prompt. Grup, konfigurasi AI lain, serta pengaturan VPN perlu disiapkan kembali.
- **Lindungi data.** Jangan bagikan folder `.data`, kode penghubung, atau berkas konfigurasi VPN. Saat memakai AI lain di grup, teks yang dikirim ke anggota tersebut diproses oleh layanan yang dipilih.
- **Atur jaringan.** VPN global diatur di **Pengaturan → Atur VPN** dengan file WireGuard atau proxy. Lewat **⋯ → Atur VPN** pada akun, satu akun bisa memakai VPN sendiri atau dibuka tanpa VPN. Jika jalur gagal atau negara tujuan tidak sesuai, aplikasi menutup jendela Muse yang memakai jalur itu. Koneksi WebView2 ke Microsoft dan layanan AI lain di grup tetap di luar VPN ini. VPN sudah diuji dengan berbagai penyedia WireGuard, dan pembuatan video di Muse berhasil melaluinya. Ketersediaan fitur tetap ditentukan Muse dan bisa berbeda tiap akun; periksa ketentuan layanannya.

## Memperbarui aplikasi

Untuk versi kode sumber, klik kanan ikon di dekat jam Windows dan pilih **Keluar**. Buka PowerShell di folder proyek.

```powershell
git pull --ff-only
cargo build --locked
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

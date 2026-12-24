# Catatan perubahan

Semua perubahan penting Muse Workspace dicatat di sini. Susunannya mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/), dan nomor versinya mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## Belum dirilis

- Host server Linux terpusat: `muse-workspace-server` (Chromium headless per akun lewat CDP, maks 2 profil aktif), peran admin per perangkat menggantikan batas "hanya di laptop", restore `.mwb` dari file di server dengan pratinjau hitungan, clipboard dua arah, wireproxy Linux terpin checksum. Build Windows kini memakai `--features desktop`.

## Android 0.1.0-beta12-custom - 2026-12-24

- Fork tidak resmi (custom-ringan): pesan Smart Group kini dikirim lewat obrolan sampingan persisten berjudul nama grup di akun ketua, bukan obrolan utama. Pengiriman ditolak bila tempatnya tidak terbukti obrolan sampingan.
- Polling lebih longgar dan berhenti saat aplikasi di latar belakang (jendela kecil tetap jalan), agar baterai dan CPU hemat.
- Paket aplikasi fork terpisah dari upstream dan ditandatangani kunci fork, sehingga bisa terpasang berdampingan; masuk akun perlu diulang. Pemeriksa pembaruan menunjuk rilis fork.

## [0.7.5] - 2026-12-23

- Perbaiki halaman **Grup** gagal membaca kontak ("Terjadi kesalahan (400)"): permintaan daftar kontak memakai `fresh=1`, yang ditolak parser query bool di backend. Backend kini menerima `fresh=1`/`0` selain `true`/`false` (klien lama tetap jalan) dan tampilan web memakai `fresh=true`.

## [0.7.4] - 2026-12-23

- Perbaiki menu dan halaman akun blank putih: panel kini selalu dibuat sebelum webview akun mana pun, sehingga halaman akun selalu berada di atas panel (urutan z-order child webview mengikuti urutan pembuatan; show/hide tidak mengubahnya). Kelas CSS `covered` yang terbalik juga diperbaiki: animasi masuk menu tidak lagi dijeda pada opacity 0 saat menu dibuka.

## [0.7.3] - 2026-12-23

- Pindah akun kini seketika: dua akun terakhir dipakai tetap hidup selama aplikasi jalan (tidak ditutup setelah 90 detik), akun kedua dimuat di latar beberapa detik setelah aplikasi mulai, dan perpindahan cukup menukar visibilitas halaman yang sudah hidup tanpa menunggu halaman siap. Pemberesan obrolan berjalan di latar setelah tampil; routing grup dan VPN per akun tidak berubah.

## Android 0.1.0-beta11 - 2026-12-23

- Nama kontak di atas chat grup tidak lagi terpotong oleh tombol **Hubungkan** dan **Kontak**.

## [0.7.0] - 2026-12-23

- Impor **Skills** dan **Prompt cepat** kini menerima `.txt` selain `.md`, di Windows dan Android.
- Smart Group menjadi ruang chat antar-Muse lewat Muse Network. Ketik sekali, pilih kontak, lalu baca balasan sebagai gelembung chat bernama dan berjam.
- Windows: menu **Akun** kini membuka papan berisi satu panel per akun. Perpindahan menu, pesan terkirim, dan panel bergerak halus.
- Android: perpindahan tab, daftar akun, batang kuota, tekan tombol, dan pesan baru bergerak halus.
- **Jendela kecil** untuk satu akun: di Windows selalu di atas dan bisa dipakai mengetik; di Android hanya untuk melihat.
- Windows: di layar lebar, chat tim tampil di samping papan akun.
- Windows: panel akun menampilkan balasan terakhir, status menulis, dan tombol persetujuan Muse.
- Windows: panel anggota grup bisa disaring, dibesarkan (**Perbesar**), atau dibuka sebagai jendela kecil (**Mini**); delapan anggota ke atas tampil lima kolom.
- Android: layar Akun menampilkan deretan wajah, kartu permintaan izin dengan tombolnya, dan status menulis.
- Android: **Tampilan Muse** grup punya daftar **Semua** berisi status dan balasan terakhir tiap anggota; pengaturan baru **Jendela kecil saat keluar dari chat**.
- Tombol **Hentikan** untuk balasan Muse yang sedang ditulis, dan **Tugas** dikelompokkan per hari.
- Label jalur per akun menyala bila lewat VPN; panel grup di samping papan bisa dilebarkan; pengaturan **Animasi** untuk menyalakan gerak walau efek animasi Windows mati.
- Tampilan baru di Windows dan Android: setiap Muse punya kamar berwarna, cincin di wajahnya menunjukkan sisa kuota, dan balasan terakhir tampil sebagai balon ucapan. Menu, chat, grup, tugas, dan pengaturan ikut disusun ulang.
- Animasi baru: penanda menu meluncur, wajah berpindah dari kamar ke chat, dan Muse yang menunggu Anda mengetuk pelan. Animasi kini nyala sejak awal; **Ikuti Windows** dan **Mati** tetap ada di Pengaturan.
- Pengaturan punya pilihan warna tema **Nila** (gelap) dan **Meja** (terang) di Windows dan Android.
- Grup kini bisa berisi 2–50 anggota di Windows dan Android (sebelumnya 6 dan 3); 10 yang pertama tampil, sisanya disembunyikan. Sekali kirim lewat Muse Network bisa ke 49 penerima.
- Windows: panel **Atur tim** menunjukkan anggota yang sudah terhubung dengan ketua dan siapa penerima pesan. Sekali tekan **Hubungkan** membuat undangan, menyetujui di anggota, dan mengonfirmasi di ketua tanpa membuka jendela Muse.
- Android: tombol **Hubungkan** di chat grup menyambungkan anggota ke ketua dengan sekali tekan.
- Android: chat grup yang dibuka ulang langsung tampil, pesan terkirim muncul seketika, dan **Buka Muse** bisa memilih anggota.
- Pengaturan baru **Setujui semua persetujuan Muse secara otomatis** (Windows dan Android). Bawaannya mati dan meminta konfirmasi saat dinyalakan.
- Chat grup menampilkan avatar Muse tiap peserta. Daftar akun memakai avatar yang sama.
- Gambar dan berkas tampil di kolom chat grup, bisa diunduh, dan bisa dilampirkan saat mengirim (maksimal 4 berkas, total 15 MB).
- Kartu persetujuan dan saran balasan Muse tiap anggota tampil di kolom grup. Tombolnya hanya ditekan bila Anda mengetuknya.
- Windows: tombol **Tampilan Muse** di grup membuka panel halaman Muse tiap anggota; **Chat Network** kembali ke obrolan.
- Grup yang dibuka ulang langsung menampilkan percakapan, dan pesan terkirim tampil seketika. Kontak tanpa foto tidak lagi membuat pembacaan chat macet.
- Pesan dititipkan ke Muse milik ketua grup, yang meneruskannya ke kontak. Permintaan persetujuan tetap ditinjau sendiri di Muse.

## Android 0.1.0-beta10 - 2026-12-23

- Berisi perubahan Android dari daftar 0.7.0 di atas: tampilan baru, animasi, tema, jendela kecil, grup 2–50 anggota, **Hubungkan**, dan persetujuan.
- Impor **Skills** dan **Prompt cepat** kini menerima `.txt` selain `.md`.
- Memperbaiki aplikasi yang berhenti sendiri saat chat dibuka kembali.
- Jendela kecil menampilkan balasan terakhir, bukan hanya kolom ketik.

## [0.6.0] - 2026-12-21

- Daftar akun menampilkan jumlah balasan yang belum dibaca dan menyediakan filter **Belum dibaca**. Balasan baru yang terdeteksi pada sesi terbuka ditandai meskipun notifikasi dimatikan.
- Panel anggota grup menampilkan giliran, proses menjawab, persetujuan, dan balasan baru. Klik **Balasan baru** untuk membaca jawaban anggota.
- Notifikasi Windows membuka akun atau grup yang terkait.
- Gunakan **Perbarui katalog** untuk memuat produk Premium terbaru tanpa memasang versi aplikasi baru.

## Android 0.1.0-beta09 - 2026-12-21

- Status **Perlu persetujuan** dan tombol **Buka Muse** langsung diperbarui saat anggota grup memerlukan izin.

## Android 0.1.0-beta08 - 2026-12-21

- Lencana balasan baru tampil di daftar akun dan tab **Chat**. Aplikasi mendeteksi balasan di tiga sesi akun terakhir yang masih terbuka.
- Kartu grup menampilkan giliran, proses menjawab, persetujuan, dan balasan baru. Ketuk kartu untuk membaca jawaban, atau pilih **Buka Muse** untuk membuka halaman anggota.
- Ketuk notifikasi untuk membuka akun atau grup yang terkait.
- **Perbarui katalog** memuat produk Premium terbaru langsung dari aplikasi.

## [0.5.0] - 2026-12-21

- Grup menampilkan satu panel per anggota. Susunan baris dan kolom menyesuaikan jumlah anggota dan lebar layar.
- Hingga dua halaman asli Muse dapat tampil bersamaan saat obrolan grup anggota terbuka. Mode teks per anggota dan riwayat gabungan tetap tersedia.

## Android 0.1.0-beta07 - 2026-12-21

- Grup menampilkan kartu anggota dalam satu kolom dengan status dan ringkasan jawaban.
- Setelah putaran selesai, **Buka Muse** menampilkan halaman anggota dengan ruang lebih luas. Kembali ke grup mempertahankan draf dan posisi daftar selama grup terbuka.
- Pilih **Percakapan** untuk membaca riwayat gabungan.

## [0.4.0] - 2026-12-21

- Impor `.md` ke Prompt Cepat melalui koleksi atau katalog Premium. Satu file menjadi satu prompt, dengan pratinjau nama dan isi yang bisa diedit sebelum disimpan.
- File Markdown UTF-8 bisa berukuran hingga 256 KB. Pilih prompt yang tersimpan lewat `/` di chat.

## Android 0.1.0-beta06 - 2026-12-21

- Chat dibuka langsung di tampilan asli Muse. Chat teks dapat dibuka dari judul obrolan.
- Unduhan media menampilkan progres saat disiapkan dan disimpan. Pemilih simpan menyarankan folder Unduhan.
- Pengaturan VPN menyediakan panduan menyiapkan file WireGuard, menyambungkan ulang, dan kembali ke jaringan biasa.
- Chat menampilkan pengingat bahwa pembuatan video memerlukan VPN, baik VPN Muse Workspace maupun VPN dari aplikasi lain. Jika ditutup, pengingat tetap tersembunyi untuk semua akun.
- Pengaturan menampilkan catatan versi APK yang terpasang, termasuk saat offline.

## Android 0.1.0-beta05 - 2026-12-21

- Pengaturan memeriksa rilis APK di GitHub dan menawarkan tombol unduh saat ada versi baru. Pemasangan tetap dilakukan sendiri.

## Android 0.1.0-beta04 - 2026-12-21

- Impor `.md` ke Prompt Cepat melalui koleksi atau katalog Premium. Pratinjau dapat diedit sebelum disimpan, dan file Markdown UTF-8 bisa berukuran hingga 256 KB.

## Android 0.1.0-beta03 - 2026-12-20

- Daftar akun menampilkan sepuluh kotak kuota, termasuk saat data belum tersedia. Ketuk indikator untuk melihat rincian dan memperbarui satu akun.
- Filter aktif menampilkan jumlah hasil dan tombol untuk kembali ke semua akun.
- Menu akun dapat menghapus profil dari HP setelah konfirmasi. Dialog menampilkan grup yang terdampak.

## Android 0.1.0-beta02 - 2026-12-20

- Ketuk akun untuk membuka chat, ganti akun dari judul chat dan kembali ke daftar tanpa kehilangan filter.
- Impor WireGuard khusus Muse dengan konfirmasi Android dan jeda akses jika jalur gagal. Fitur ini masih eksperimental.
- Notifikasi hasil grup membedakan putaran lengkap dan jawaban yang belum tersedia.

## Android 0.1.0-beta01 - 2026-12-20

- Kartu Premium mengikuti warna dan ilustrasi api di web selama 14 hari pertama.
- Cadangan Android terenkripsi, pratinjau pemulihan dan ekspor teks ke Markdown.
- Skrip Muse dimuat saat diperlukan dan dipakai bersama antarsesi. Pemeriksaan chat lebih jarang saat tidak aktif.
- Build beta menonaktifkan debugging dan mempertahankan sertifikat uji alfa untuk migrasi.

## [0.3.0] - 2026-12-19

### Ditambahkan

- **Jelajahi.** Tab **Skills** menampilkan prompt dan skill berbayar. Daftarnya diambil dari `produk.json` di GitHub saat aplikasi dibuka, dan pembeliannya berlangsung di Lynk. Produk baru ditandai api selama 14 hari, dan menu **Skills** ikut menyala sampai produknya dilihat.
- **Saran update.** Aplikasi memeriksa rilis terbaru di GitHub dan menampilkan tautan unduhan bila versinya tertinggal. Pengunduhan dan pemasangan tetap dilakukan sendiri.

### Diubah

- Isi prompt cepat dan pesan tidak lagi dibatasi jumlah karakternya. Satu kiriman tetap paling besar sekitar 2 MB.

## [0.2.0] - 2026-12-19

### Ditambahkan

- **VPN khusus per akun.** Tiap akun bisa ikut VPN global, memakai file WireGuard atau proxy sendiri, atau dibuka tanpa VPN. Pengaturannya ada di **⋯ → Atur VPN** dan hanya bisa dibuka dari laptop. VPN khusus tetap berlaku walaupun VPN global mati.
- **Daftar tanpa VPN dulu.** Pilihan ini ada di dialog **Tambah akun** selama VPN global menyala.
- **Tombol Pakai VPN di layar waiting list Muse.** Akun pindah ke VPN tanpa dihapus dan tanpa login ulang. Bila VPN belum siap, akun tetap di waiting list.
- **Redeem kode per akun.** Kode disalin dan halaman Muse akun itu dibuka; penerimaannya tetap dilakukan sendiri.

### Diubah

- VPN yang lama sekarang disebut **VPN global**. Pengaturan yang sudah tersimpan tetap dipakai.
- Mengganti jalur VPN cukup memuat ulang halaman di jendela yang sama, dan akun lain tidak terganggu. Jendela yang dibuka saat belum ada VPN sama sekali masih ditutup dulu.

### Diperbaiki

- Layar login yang macet setelah **Continue** dimuat ulang sekali secara otomatis bila sesinya sudah sah.
- Jendela Muse tetap tersambung ke jalur yang benar setelah wireproxy dinyalakan ulang.
- Tombol **Diskusikan** di grup tetap terlihat, redup sampai ada jawaban.
- Program tidak lagi membuka jendela konsol.

### Keamanan

- Saat jalur berganti, semua sambungan lama diputus. Bila VPN mati, sambungan ditolak dan tidak kembali ke internet biasa.
- Isi VPN khusus disegel dengan akun Windows dan tidak pernah dikirim ke web. Pengaturan yang rusak menutup jalur akun itu.
- Perpindahan halaman yang ditolak dicatat nama host-nya saja, tanpa alamat lengkap yang bisa memuat token.

## [0.1.0] - 2026-12-16

Rilis pertama untuk Windows 10 dan 11.

### Ditambahkan

- Banyak akun Muse dengan sesi terpisah, pemantauan kuota, dan lanjut obrolan di akun lain.
- Halaman Muse asli di web, ditambah mode teks untuk internet lambat.
- Obrolan grup dengan sebutan `@` dan **Diskusikan** selama 1 sampai 3 putaran.
- Skills, prompt cepat, tugas terjadwal, ekspor obrolan, notifikasi Windows, dan backup terenkripsi.
- VPN khusus jendela Muse lewat WireGuard atau proxy.

[0.7.0]: https://github.com/ncholis/muse-workspace/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/ncholis/muse-workspace/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/ncholis/muse-workspace/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/ncholis/muse-workspace/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/ncholis/muse-workspace/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/ncholis/muse-workspace/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/ncholis/muse-workspace/releases/tag/v0.1.0

use crate::{
    net::{Exit, NetError, Routes},
    view::View,
};
use muse_core::{
    alert::Alert,
    backup::SavedCookie,
    model::{Quota, Task},
};
use serde::Serialize;
use std::future::Future;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineError {
    /// Sesi Muse habis atau belum pernah login.
    NeedsLogin,
    /// Halaman Muse tidak lagi sesuai dengan skrip pembaca.
    PageChanged,
    Timeout,
    /// Terlalu banyak siaran sekaligus.
    Busy,
    /// Akun sedang menjawab untuk grup.
    InGroup,
    /// Obrolan sampingan milik grup tidak lagi terbuka di akun ini.
    GroupClosed,
    /// Halaman berpindah ke obrolan lain selagi jawaban grup ditunggu.
    Moved,
    /// Obrolan sampingan grup tidak terbukti terbuka (halaman masih/terduga obrolan utama),
    /// jadi pesan grup sengaja tidak dikirim agar tidak salah tempat.
    MainChat,
    /// Pesan terkirim dari halaman, tetapi Muse tidak mulai menjawab.
    NoReaction,
    /// Jalur VPN tidak siap, jadi Muse sengaja tidak dibuka.
    Network(NetError),
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Chat {
    pub working: bool,
    pub pending_approval: bool,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub id: String,
    pub role: String,
    pub text: String,
}

/// Penanda obrolan sampingan grup yang tersimpan, untuk dibuka lagi.
#[derive(Debug, Clone, Default)]
pub struct GroupSideChat {
    pub anchor: Option<Message>,
    /// Judul terakhir yang terverifikasi; kosong pada entri lama.
    pub title: String,
    /// Penanda ini terbukti berasal dari obrolan sampingan, bukan obrolan utama.
    pub verified_side: bool,
}

pub struct ActivityAlert {
    pub account: String,
    pub group: Option<String>,
    pub event: Alert,
    pub seen: bool,
}

type Reply<T> = Result<T, EngineError>;

/// Pemegang sesi Muse. Dipisah sebagai trait agar API dapat diuji tanpa jendela.
pub trait Engine: Send + Sync + 'static {
    type View: View;

    /// Menyiarkan halaman akun. Penonton baru menggantikan yang lama.
    /// Dengan `group`, yang disiarkan obrolan grup itu, dan hanya bila masih terbuka.
    fn view(
        &self,
        id: &str,
        group: Option<&str>,
        local: bool,
    ) -> impl Future<Output = Reply<Self::View>> + Send;
    /// Menampilkan jendela akun asli di laptop (mode lokal, tanpa screencast).
    fn show_window(&self, id: &str, group: Option<&str>) -> impl Future<Output = Reply<()>> + Send;
    /// Menutup jendela tersembunyi yang menganggur lama.
    fn reap_idle(&self) -> impl Future<Output = ()> + Send;
    /// Panel lokal memberi tahu tata letak jendela utama (tab/dialog/mode teks/lipatan).
    fn set_layout(&self, covered: bool, folded: bool);
    /// Akun yang menunggu persetujuan pemilik selagi menjawab `group`.
    fn approvals(&self, group: &str) -> Vec<String>;
    fn quota(&self, id: &str) -> impl Future<Output = Reply<Quota>> + Send;
    fn read(&self, id: &str) -> impl Future<Output = Reply<Chat>> + Send;
    fn send(&self, id: &str, text: &str) -> impl Future<Output = Reply<()>> + Send;
    /// Memakai jalur baru. Hanya jendela yang jalurnya berubah yang dimuat ulang, atau ditutup bila tidak bisa.
    fn set_network(&self, routes: Routes) -> impl Future<Output = ()> + Send;
    /// Akun tanpa VPN yang tombol Pakai VPN-nya baru ditekan di halaman waiting list.
    fn vpn_requests(&self) -> impl Future<Output = Vec<String>> + Send;
    /// Menguji VPN yang berlaku untuk satu akun, atau VPN global bila `None`.
    fn test_network(&self, id: Option<&str>) -> impl Future<Output = Reply<Exit>> + Send;
    fn install_vpn(&self) -> impl Future<Output = Reply<()>> + Send;
    fn vpn_installed(&self) -> bool;
    /// Menambahkan teks ke kotak pesan Muse tanpa mengirimnya.
    fn fill(&self, id: &str, text: &str) -> impl Future<Output = Reply<()>> + Send;
    /// Seluruh obrolan yang sedang terbuka, termasuk pesan lama.
    fn export(&self, id: &str) -> impl Future<Output = Reply<Vec<Message>>> + Send;
    fn tasks(&self, id: &str) -> impl Future<Output = Reply<Vec<Task>>> + Send;
    /// Bertanya di obrolan sampingan milik `group` dan menunggu jawabannya selesai.
    /// `fresh` dikirim bila obrolan itu harus dibuat baru, sehingga memuat riwayat grup.
    /// `saved` penanda obrolan lama dari data persisten; hasil kedua penanda terbaru untuk disimpan.
    fn ask(
        &self,
        id: &str,
        group: &str,
        title: &str,
        text: &str,
        fresh: &str,
        saved: Option<GroupSideChat>,
    ) -> impl Future<Output = Reply<(String, Option<Message>)>> + Send;
    /// Mengirim satu pesan ke obrolan sampingan grup yang sama dengan `ask`, tanpa menunggu
    /// jawabannya selesai. Hasilnya penanda pesan terkirim untuk disimpan, bila sempat terbaca.
    /// `files` lampiran `[{name, type, data}]` berisi base64, atau `null`/kosong.
    fn group_send(
        &self,
        id: &str,
        group: &str,
        title: &str,
        text: &str,
        fresh: &str,
        saved: Option<GroupSideChat>,
        files: &serde_json::Value,
    ) -> impl Future<Output = Reply<Option<Message>>> + Send;
    /// Kejadian baru pada akun yang jendelanya terbuka dan tidak sedang dilihat.
    fn alerts(&self) -> impl Future<Output = Vec<ActivityAlert>> + Send;
    /// Membuka akun di latar belakang agar dapat dipantau, sebanyak yang muat.
    fn warm_up(&self, ids: Vec<String>) -> impl Future<Output = ()> + Send;
    /// Notifikasi Windows; mengkliknya membuka web pada `hash`.
    fn notify(&self, title: &str, body: &str, hash: &str);
    fn new_chat(&self, id: &str) -> impl Future<Output = Reply<()>> + Send;
    /// Kembali ke obrolan utama.
    fn main_chat(&self, id: &str) -> impl Future<Output = Reply<()>> + Send;
    fn show_login(&self, id: &str) -> impl Future<Output = Reply<()>> + Send;
    /// Halaman Muse satu akun sebagai jendela kecil yang selalu di atas.
    fn show_pip(&self, id: &str) -> impl Future<Output = Reply<()>> + Send;
    /// Menekan tombol setuju di semua halaman Muse yang sedang terbuka.
    fn auto_approve(&self) -> impl Future<Output = ()> + Send;
    /// Keadaan halaman Muse yang sedang terbuka, tanpa membuka atau memindahkan apa pun.
    fn glance(&self) -> impl Future<Output = Vec<(String, serde_json::Value)>> + Send;
    fn peer_states(&self) -> impl Future<Output = Vec<(String, serde_json::Value)>> + Send;
    fn show_peers(
        &self,
        id: &str,
        contact: Option<&str>,
        share: bool,
        background: bool,
    ) -> impl Future<Output = Reply<()>> + Send;
    /// Membaca transkrip percakapan Muse Network dengan satu kontak.
    /// Bila `file` bukan null, yang diambil isi lampiran `{message, name}`.
    fn peer_chat(
        &self,
        id: &str,
        contact: &str,
        file: &serde_json::Value,
    ) -> impl Future<Output = Reply<serde_json::Value>> + Send;
    /// Foto avatar dari jendela yang sudah terbuka; tidak membuka akun baru.
    fn avatar(&self, id: &str) -> impl Future<Output = Option<String>> + Send;
    /// Membaca tombol yang ditawarkan Muse di obrolan utama, atau menekan satu bila `click` bukan null.
    /// Dengan `here`, tombol dibaca/ditekan di obrolan yang sedang terbuka (mis. obrolan
    /// sampingan grup) tanpa memindahkan halaman ke obrolan utama.
    fn actions(
        &self,
        id: &str,
        click: &serde_json::Value,
        here: bool,
    ) -> impl Future<Output = Reply<serde_json::Value>> + Send;
    /// Mengirim pesan beserta lampiran `[{name, type, data}]` berisi base64.
    fn send_files(
        &self,
        id: &str,
        text: &str,
        files: &serde_json::Value,
    ) -> impl Future<Output = Reply<()>> + Send;
    fn open_invite(&self, id: &str, url: tauri::Url) -> impl Future<Output = Reply<()>> + Send;
    /// Satu langkah sambung Muse Network di jendela tersembunyi: `{do: link | read | accept | pending | confirm}`.
    fn connect(
        &self,
        id: &str,
        step: &serde_json::Value,
    ) -> impl Future<Output = Reply<serde_json::Value>> + Send;
    fn remove(&self, id: &str) -> impl Future<Output = Reply<()>> + Send;
    fn cookies(&self, id: &str) -> impl Future<Output = Reply<Vec<SavedCookie>>> + Send;
    fn set_cookies(&self, id: &str, cookies: Vec<SavedCookie>) -> impl Future<Output = Reply<()>> + Send;
}

// --- Mulai ---

async function load() {
  state = await api('GET', '/state');
  if (!account()) current = state.accounts[0]?.id ?? null;
  screen('siap');
  renderSkills();
  renderSettings();
  renderAgents();
  renderVpn();
  renderGroups();
  renderPrompts();
  renderTasks();
  renderUpdate();
  select(current);
  showBoardTeam();
  refreshUnread();
  loadProducts();
  checkUpdate();
}

const refreshStale = guard(async () => {
  if (document.visibilityState !== 'visible' || document.body.dataset.screen !== 'siap' || busy.size) return;
  // Hanya akun yang jendelanya sudah terbuka (terlihat di glance) atau sedang dipilih:
  // memperbarui kuota tidak boleh membuka jendela akun lain.
  await refreshMany(state.accounts.filter((a) => a.logged_in && (glance[a.id] || a.id === current) &&
    Date.now() - (a.quota?.updated_at_ms ?? 0) > STALE_MS));
});

function deviceName() {
  const ua = navigator.userAgent;
  const os = /Android/.test(ua) ? 'Android' : /iPhone|iPad/.test(ua) ? 'iPhone' : /Windows/.test(ua) ? 'Windows' : 'Perangkat';
  const browser = /Edg/.test(ua) ? 'Edge' : /Firefox/.test(ua) ? 'Firefox' : /Chrome/.test(ua) ? 'Chrome' : 'Safari';
  return `${browser} di ${os}`;
}
const pair = (code) => api('POST', '/pair', { code, name: deviceName() });

async function start() {
  const hash = new URLSearchParams(location.hash.slice(1));
  // Kode sekali pakai tidak boleh tertinggal di riwayat browser.
  if (location.hash) history.replaceState(null, '', '/');
  const tab = hash.get('tab');
  go(['akun', 'chat', 'grup', 'tugas', 'skills', 'pengaturan'].includes(tab) ? tab : 'akun');
  try {
    try {
      await load();
    } catch (e) {
      if (e.code !== 'belum_terhubung' || !hash.get('code')) throw e;
      await pair(hash.get('code'));
      await load();
    }
    // Tautan dari notifikasi Windows.
    if (state.local && state.accounts.some((a) => a.id === hash.get('peers'))) openPeers(hash.get('peers'));
    if (state.accounts.some((a) => a.id === hash.get('akun'))) { select(hash.get('akun'), false); go('chat'); }
    if (state.groups.some((g) => g.id === hash.get('grup'))) { openGroup(hash.get('grup')); go('grup'); }
    refreshStale();
  } catch (e) {
    if (e.code === 'kode_salah') $('pair-error').textContent = message(e);
    screen(e.code === 'belum_terhubung' || e.code === 'kode_salah' ? 'kode' : 'putus');
  }
}

$('pair').onsubmit = async (e) => {
  e.preventDefault();
  $('pair-error').textContent = '';
  try {
    await pair($('code').value);
    $('code').value = '';
    await load();
    refreshStale();
  } catch (err) {
    $('pair-error').textContent = message(err);
  }
};
setMode(mode);
$('retry').onclick = start;
for (const b of document.querySelectorAll('nav button:not(#open-tasks)')) b.onclick = () => go(b.dataset.tab);
document.addEventListener('visibilitychange', () => { resumeLive(); pollGroup(); refreshStale(); if (!document.hidden && document.body.dataset.screen === 'siap') { loadProducts(); checkUpdate(); } });
window.addEventListener('focus', refreshUnread);
window.addEventListener('hashchange', () => { if (location.hash) start(); });
wide.addEventListener('change', () => go(document.body.dataset.tab));
setInterval(refreshStale, 60000);
setInterval(() => { if (!document.hidden) refreshUnread(); }, 30000);
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js');
start();

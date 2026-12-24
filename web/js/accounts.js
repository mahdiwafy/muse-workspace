// --- Akun ---

const account = () => state.accounts.find((a) => a.id === current);

/** Sisa yang dapat dipakai: paket dulu, lalu kuota tambahan. */
function fuel(q) {
  if (!q || q.plan_used_percent === null) return null;
  if (q.plan_used_percent >= 100 && q.extra_used_percent !== null && q.extra_used_percent < 100) {
    return { left: 100 - q.extra_used_percent, extra: true };
  }
  return { left: 100 - q.plan_used_percent, extra: false };
}
function ago(ms) {
  const minutes = Math.round((Date.now() - ms) / 60000);
  if (minutes < 1) return 'baru saja';
  if (minutes < 60) return `${minutes} menit lalu`;
  if (minutes < 1440) return `${Math.round(minutes / 60)} jam lalu`;
  return `${Math.round(minutes / 1440)} hari lalu`;
}

let sortQuota = false;
let unreadAccounts = {};
let checkingUnread = false;

async function refreshUnread() {
  if (checkingUnread || document.hidden || document.body.dataset.screen !== 'siap') return;
  checkingUnread = true;
  try {
    const next = await api('GET', '/unread');
    const id = current;
    const displayed = mode === 'asli' ? $('canvas').width && !$('live-status').textContent : shown;
    if (next[id] && chatVisible() && document.hasFocus() && displayed) {
      await api('POST', `/accounts/${id}/read`, { revision: next[id].revision });
      delete next[id];
    }
    if (JSON.stringify(unreadAccounts) !== JSON.stringify(next)) {
      unreadAccounts = next;
      renderAccounts();
    }
  } catch {
    // Dicoba lagi pada pemeriksaan berikutnya.
  } finally {
    checkingUnread = false;
  }
}

function avatar(a) {
  const initials = a.alias.trim().split(/\s+/).slice(0, 2).map((part) => Array.from(part)[0]).join('').toUpperCase();
  // Akun memakai warna menurut urutannya agar kamar yang berdekatan tidak sewarna.
  const order = state.accounts.findIndex((x) => x.id === a.id);
  const color = order >= 0 ? order % 7 : Array.from(a.id).reduce((n, c) => (n * 31 + c.codePointAt(0)) % 7, 0);
  return h('span', { className: 'avatar tone-' + color, ariaHidden: 'true' },
    a.avatar ? h('img', { src: a.avatar, alt: '' }) : initials, h('i', { className: a.logged_in ? 'online' : 'away' }));
}

/** Wajah dengan cincin sisa kuota. */
function face(a, f, tag = 'span', props = {}) {
  const level = !f ? '' : f.left <= 0 ? ' empty' : f.left <= 20 ? ' low' : '';
  const el = h(tag, { className: 'face' + level, ...props }, avatar(a));
  el.style.setProperty('--left', (f?.left ?? 0) + '%');
  return el;
}

function networkName(a) {
  const own = state.account_networks[a?.id];
  if (a?.direct || !(own || state.network.enabled)) return 'Tanpa VPN';
  return own ? `VPN ${own.country} khusus`.replace('  ', ' ') : `VPN ${state.network.country}`.trim();
}

function networkChip(a) {
  const name = networkName(a);
  return h('span', { className: name === 'Tanpa VPN' ? 'net' : 'net on' }, h('i'), name);
}

function accountRow(a) {
  const q = a.logged_in ? a.quota : null;
  const f = fuel(q);
  const pending = busy.has(a.id) || waitingLogin.has(a.id);
  const status = busy.has(a.id) ? 'Memperbarui…' : waitingLogin.has(a.id) ? 'Menunggu login…'
    : !a.logged_in ? 'Perlu login' : '';
  const level = !f ? '' : f.left <= 0 ? 'empty' : f.left <= 20 ? 'low' : 'full';
  const count = unreadAccounts[a.id]?.count;
  const portrait = h('span', { className: 'account-face' }, face(a, f), count ? h('span', {
    className: 'unread-count', textContent: count > 99 ? '99+' : count,
    ariaLabel: `${count} balasan belum dibaca`,
  }) : null);
  const heading = h('span', { className: 'identity' }, portrait,
    h('span', {}, h('strong', {}, h('span', { textContent: a.alias }), a.pinned ? icon('pin') : null),
      status ? h('span', { className: 'status', textContent: status }) : h('span', { className: 'status' }, networkChip(a))));
  const value = f ? f.left + '%' : '—';
  const quota = h('span', { className: 'quota ' + level },
    h('span', { className: 'sr', textContent: f ? (f.extra ? 'Sisa tambahan' : 'Sisa kuota') : 'Kuota belum terbaca' }),
    h('b', { textContent: value }));
  const info = [q?.reset_text, q?.extra_value && 'Tambahan · ' + q.extra_value,
    a.tags.map((t) => '#' + t).join(' '), q && 'Diperbarui ' + ago(q.updated_at_ms)].filter(Boolean);
  const main = h('button', { className: 'choose', onclick: () => {
    select(a.id, false);
    go('chat');
  } }, heading, quota,
    h('span', { className: 'details' }, ...info.map((textContent) => h('span', { textContent }))));
  if (!a.logged_in) quota.remove();
  const more = h('button', { className: 'bare more', ariaLabel: 'Atur akun ' + a.alias, onclick: () => editAccount(a) }, icon('more'));
  const row = h('li', { className: 'account' }, main, more);
  if (a.id === current) row.setAttribute('aria-current', 'true');
  if (pending) row.setAttribute('aria-busy', 'true');
  if (info.length) main.title = info.join('\n');
  return row;
}

const stopReply = (id) => api('POST', `/accounts/${id}/actions/click`, { stop: true, here: true });

/** Isi halaman Muse yang sedang terbuka, per akun. */
let glance = {};
let glanceTimer;
async function loadGlance() {
  clearTimeout(glanceTimer);
  if (document.body.dataset.tab !== 'akun' || document.visibilityState !== 'visible') return;
  try {
    const next = await api('GET', '/glance');
    if (JSON.stringify(next) !== JSON.stringify(glance)) { glance = next; renderBoard(); }
  } catch {}
  glanceTimer = setTimeout(loadGlance, 30000);
}
document.addEventListener('visibilitychange', loadGlance);

/** Satu panel per akun di papan: keadaan, sisa kuota, dan tombol yang paling dibutuhkan. */
function station(a, index) {
  const f = a.logged_in ? fuel(a.quota) : null;
  const count = unreadAccounts[a.id]?.count;
  const seen = a.logged_in ? glance[a.id] : null;
  const request = seen?.approvals?.[0];
  const [tone, label] = request ? ['ask', 'Menunggu Anda'] : seen?.working ? ['working', 'Sedang menulis']
    : busy.has(a.id) ? ['ready', 'Memperbarui…'] : waitingLogin.has(a.id) ? ['login', 'Menunggu login…']
    : !a.logged_in ? ['login', 'Perlu login'] : count ? ['unread', `${count} balasan baru`]
    : f && f.left <= 0 ? ['rest', 'Kuota habis'] : ['ready', 'Siap'];
  const open = () => { select(a.id, false); go('chat'); };
  const portrait = face(a, f, 'button', { type: 'button', ariaLabel: `Buka Muse ${a.alias}`, onclick: open });
  const room = portrait.firstChild.className.match(/tone-\d/)[0];
  const says = request?.title || seen?.last;
  const writing = seen?.working && !request;
  const bubble = writing ? h('div', { className: 'bubble' }, dots())
    : says ? h('div', { className: 'bubble' + (index >= 0 && spoken[a.id] !== undefined && spoken[a.id] !== says ? ' fresh' : '') }, h('p', { textContent: says, title: says })) : null;
  if (says) spoken[a.id] = says;
  const card = h('li', { className: `station ${tone} ${room}` },
    h('div', { className: 'room' }, networkChip(a),
      h('button', { className: 'bare', ariaLabel: 'Atur akun ' + a.alias, onclick: () => editAccount(a) }, icon('more')), portrait, bubble),
    h('div', { className: 'station-info' },
      h('div', { className: 'station-who' }, h('h3', { textContent: a.alias, title: a.alias }),
        h('span', { className: 'station-left', textContent: f ? f.left + '%' : '', title: f?.extra ? 'Sisa kuota tambahan' : 'Sisa kuota' }),
        h('span', { className: 'station-state', textContent: label }), f ? h('span', { className: 'meta', textContent: f.extra ? 'kuota tambahan' : 'sisa kuota' }) : null),
      h('div', { className: 'station-actions' },
        ...(request ? request.buttons.map((text, i) => h('button', {
          className: i ? '' : 'answer', textContent: text,
          onclick: guard(async () => {
            await api('POST', `/accounts/${a.id}/actions/click`, { title: request.title, label: text, here: true });
            delete glance[a.id];
            renderBoard();
          }),
        })) : writing ? [h('button', { textContent: 'Hentikan', onclick: guard(() => stopReply(a.id)) })]
          : [h('button', { className: tone === 'login' || tone === 'unread' ? 'primary' : '', textContent: tone === 'login' ? 'Masuk' : 'Buka Muse', onclick: open })]),
        state.local && a.logged_in ? h('button', {
          className: 'bare', ariaLabel: `Jendela kecil ${a.alias}`, title: 'Jendela kecil', onclick: guard(() => api('POST', `/accounts/${a.id}/pip`)),
        }, icon('pip')) : null)));
  card.style.setProperty('--i', Math.min(index, 8));
  return card;
}
const dots = () => h('span', { className: 'dots', role: 'img', ariaLabel: 'Sedang menulis' }, ...[0, 1, 2].map((n) => {
  const dot = h('i');
  dot.style.setProperty('--n', n);
  return dot;
}));
/** Ucapan terakhir tiap Muse, agar balon hanya bergerak saat isinya berganti. */
const spoken = {};
const stations = new Map();

function renderBoard() {
  const all = state.accounts;
  const names = (list) => list.length === 1 ? list[0].alias : `${list.length} Muse`;
  const waiting = all.filter((a) => a.logged_in && glance[a.id]?.approvals?.length);
  const working = all.filter((a) => a.logged_in && glance[a.id]?.working);
  const unread = all.filter((a) => unreadAccounts[a.id]?.count);
  const login = all.filter((a) => !a.logged_in);
  $('board-title').textContent = waiting.length ? `${names(waiting)} menunggu Anda` : unread.length ? `${names(unread)} sudah membalas`
    : working.length ? `${names(working)} sedang menulis` : login.length ? `${names(login)} perlu login`
    : all.length ? `${all.length} Muse siap dipakai` : 'Tambahkan Muse pertama Anda';
  const top = best();
  $('board-sub').textContent = !all.length ? 'Masuk ke Muse di jendela yang terbuka di laptop.' : top ? `Kuota terbanyak ada di ${top.alias}, ${fuel(top.quota).left}%.` : '';
  $('board-best').hidden = !top || all.length < 2;
  $('board-refresh').disabled = !all.length || busy.size > 0;
  $('board-refresh').classList.toggle('spinning', busy.size > 0);
  // Kartu yang isinya sama tidak dibuat ulang, supaya fokus dan geraknya tidak terputus.
  const next = all.map((a, i) => {
    const key = JSON.stringify([a, i, unreadAccounts[a.id]?.count, glance[a.id], busy.has(a.id), waitingLogin.has(a.id), networkName(a), state.local]);
    const old = stations.get(a.id);
    if (old?.key === key) return old.el;
    const el = station(a, i);
    stations.set(a.id, { key, el });
    return el;
  });
  const box = $('stations');
  next.forEach((el, i) => {
    const there = box.children[i];
    if (there === el) return;
    if (there && !next.includes(there)) there.replaceWith(el); else box.insertBefore(el, there ?? null);
  });
  while (box.children.length > next.length) box.lastChild.remove();
}
$('board-best').onclick = () => $('best').click();
$('board-refresh').onclick = () => $('refresh-all').click();
$('board-add').onclick = () => $('add-account').click();

function renderAccounts() {
  renderBoard();
  const tags = [...new Set(state.accounts.flatMap((a) => a.tags))].sort();
  if (!tags.includes(tagFilter)) tagFilter = null;
  $('tags').replaceChildren(...tags.map((t) => h('button', {
    textContent: t, ariaPressed: String(t === tagFilter), onclick: () => { tagFilter = t === tagFilter ? null : t; renderAccounts(); },
  })));
  const statusFilter = $('filter').value;
  const term = $('account-search').value.trim().toLocaleLowerCase('id');
  const list = state.accounts
    .filter((a) => !tagFilter || a.tags.includes(tagFilter))
    .filter((a) => statusFilter === 'all' || (statusFilter === 'unread'
      ? unreadAccounts[a.id]?.count : Boolean(a.logged_in) === (statusFilter === 'ready')))
    .filter((a) => [a.alias, ...a.tags].some((s) => s.toLocaleLowerCase('id').includes(term)))
    .sort((a, b) => {
      const remaining = (item) => item.logged_in ? fuel(item.quota)?.left ?? -1 : -1;
      const order = sortQuota ? remaining(b) - remaining(a) : b.pinned - a.pinned;
      return order || a.alias.localeCompare(b.alias, 'id');
    });
  $('account-count').textContent = state.accounts.length;
  $('network-label').textContent = state.network.enabled ? networkName() : 'VPN mati';
  $('network').classList.toggle('enabled', state.network.enabled);
  $('network').title = state.local ? 'Pengaturan VPN' : 'Pengaturan perangkat';
  const empty = state.accounts.length ? 'Tidak ada akun yang cocok.' : 'Belum ada akun. Pilih Tambah akun untuk masuk ke Muse.';
  $('accounts').replaceChildren(...(list.length ? list.map((a) => accountRow(a))
    : [h('li', { className: 'blank', textContent: empty })]));
  $('refresh-all').disabled = !state.accounts.length || busy.size > 0;
  $('refresh-all').classList.toggle('spinning', busy.size > 0);
  $('best').disabled = !best();
}

$('account-search').oninput = renderAccounts;
$('filter').onchange = renderAccounts;
$('sort-quota').onclick = () => {
  sortQuota = !sortQuota;
  $('sort-quota').ariaPressed = String(sortQuota);
  $('sort-quota').title = sortQuota ? 'Kembali ke urutan nama' : 'Urutkan dari kuota tertinggi';
  renderAccounts();
};
$('network').onclick = () => {
  go('pengaturan');
  if (state.local) $('edit-vpn').scrollIntoView({ block: 'center' });
};
$('first-account').onclick = () => $('add-account').click();
/** Akun login dengan sisa paket terbanyak; kuota tambahan dipakai bila semua paket habis. */
function best() {
  const ready = state.accounts.filter((a) => a.logged_in).map((a) => ({ a, f: fuel(a.quota) })).filter(({ f }) => f?.left > 0);
  ready.sort((x, y) => x.f.extra - y.f.extra || y.f.left - x.f.left);
  return ready[0]?.a;
}
$('best').onclick = () => {
  const a = best();
  select(a.id, false);
  go('chat');
  toast(`${a.alias} punya sisa kuota terbaik.`);
};

function put(a) {
  state.accounts = state.accounts.map((x) => (x.id === a.id ? a : x));
  renderAccounts();
  renderChatHead();
}

async function refresh(id) {
  if (busy.has(id)) return;
  busy.add(id);
  renderAccounts();
  try {
    put(await api('POST', `/accounts/${id}/refresh`));
  } catch (e) {
    const a = state.accounts.find((x) => x.id === id);
    if (a && e.code === 'perlu_login') a.logged_in = false;
    throw e;
  } finally {
    busy.delete(id);
    renderAccounts();
    renderChatHead();
  }
}

/** Satu per satu, karena laptop hanya membuka tiga akun sekaligus. */
async function refreshMany(accounts) {
  const failed = [];
  for (const a of accounts) {
    try { await refresh(a.id); } catch (e) {
      if (e.code === 'putus' || e.code === 'belum_terhubung') throw e;
      failed.push(a.alias);
    }
  }
  return failed;
}

async function login(id) {
  await api('POST', `/accounts/${id}/login`);
  toast(state.server ? 'Halaman login dibuka di server. Buka tampilan asli akun ini untuk login.' : 'Jendela Muse terbuka di laptop.');
  if (waitingLogin.has(id) || state.accounts.find((a) => a.id === id)?.logged_in) return;
  waitingLogin.add(id);
  renderAccounts();
  // Berhenti setelah sekitar 10 menit.
  for (let i = 0; i < 120 && state.accounts.some((a) => a.id === id); i++) {
    await new Promise((r) => setTimeout(r, 5000));
    try {
      const a = await api('POST', `/accounts/${id}/refresh`);
      waitingLogin.delete(id);
      put(a);
      if (id === current) {
        setNotice(null);
        pollSoon();
      }
      resumeGroupView(id);
      toast(`${a.alias} berhasil login.`);
      return;
    } catch (e) {
      if (e.code !== 'perlu_login' && e.code !== 'waktu_habis' && e.code !== 'halaman_berubah') break;
    }
  }
  waitingLogin.delete(id);
  renderAccounts();
}

$('add-account').onclick = () => {
  const alias = field('Nama akun', { required: true, maxLength: 60, placeholder: 'Misalnya Kerja' });
  const direct = h('input', { type: 'checkbox', checked: state.network.enabled });
  ask({
    title: 'Tambah akun', ok: 'Tambah dan login',
    body: [...alias.nodes, h('p', { className: 'meta', textContent: 'Login dilakukan di jendela Muse di laptop. Kata sandi Muse tidak pernah diketik di sini.' }),
      ...(state.network.enabled ? [h('label', { className: 'check' }, direct, ' Daftar tanpa VPN dulu'),
        h('p', { className: 'meta', textContent: 'Muse akan melihat alamat internet laptop Anda yang sebenarnya. Setelah masuk waiting list, tekan Pakai VPN di jendela Muse.' })] : [])],
    submit: async () => {
      const a = await api('POST', '/accounts', { alias: alias.input.value, direct: direct.checked });
      state.accounts.push(a);
      $('account-search').value = '';
      tagFilter = null;
      $('filter').value = 'all';
      select(a.id, false);
      guard(login)(a.id);
    },
  });
};

function openMuseInvite(a) {
  const link = field('Tautan undangan Muse Network', { type: 'password', required: true, autocomplete: 'off', placeholder: 'https://muse.ai/peer/accept#…' });
  $('dialog').addEventListener('close', () => { link.input.value = ''; }, { once: true });
  ask({
    title: 'Undangan untuk ' + a.alias, ok: 'Tinjau di Muse',
    body: [...link.nodes, h('p', { textContent: 'Halaman akun ini akan beralih ke undangan. Periksa pengirim dan izin di Muse sebelum menyetujui.' })],
    submit: async () => {
      const text = link.input.value.trim();
      if (!/^https:\/\/muse\.ai\/peer\/accept#[\w.-]{1,4096}$/.test(text)) fail('Gunakan tautan undangan resmi Muse Network.');
      await api('POST', `/accounts/${a.id}/network/invite`, { text });
      link.input.value = '';
    },
  });
}

function editAccount(a) {
  const alias = field('Nama akun', { required: true, maxLength: 60, value: a.alias });
  const tags = field('Tag, pisahkan dengan koma', { value: a.tags.join(', ') });
  const close = (action) => () => { $('dialog').close(); guard(action)(); };
  ask({
    title: a.alias, ok: 'Simpan',
    body: [...alias.nodes, ...tags.nodes, h('div', { className: 'row' },
      h('button', { type: 'button', textContent: 'Perbarui kuota', onclick: close(() => refresh(a.id)) }),
      h('button', { type: 'button', textContent: a.logged_in ? 'Buka akun' : 'Login akun', onclick: close(() => login(a.id)) }),
      (state.local || state.admin) ? h('button', { type: 'button', textContent: 'Buka undangan Muse', onclick: close(() => openMuseInvite(a)) }) : null,
      h('button', { type: 'button', textContent: 'Redeem kode', onclick: close(() => redeem(a)) }),
      h('button', { type: 'button', textContent: 'Ekspor obrolan', onclick: close(() => exportAccount(a)) }),
      (state.local || state.admin) ? h('button', { type: 'button', textContent: 'Atur VPN', onclick: () => { $('dialog').close(); editAccountVpn(a); } }) : '',
      state.network.enabled || state.account_networks[a.id] ? h('button', { type: 'button', textContent: a.direct ? 'Pakai VPN' : 'Tanpa VPN', onclick: close(() => setDirect(a, !a.direct)) }) : '',
      h('button', { type: 'button', textContent: a.pinned ? 'Lepas pin' : 'Pin di atas', onclick: close(async () => put(await api('PATCH', `/accounts/${a.id}`, { pinned: !a.pinned }))) }),
      h('button', { type: 'button', className: 'danger', textContent: 'Hapus', onclick: () => { $('dialog').close(); removeAccount(a); } }))],
    submit: async () => put(await api('PATCH', `/accounts/${a.id}`, {
      alias: alias.input.value, tags: [...new Set(tags.input.value.split(',').map((t) => t.trim()).filter(Boolean))],
    })),
  });
}

/** Hanya menyalin kode dan membuka halaman asli. Menerima kodenya tetap diklik sendiri. */
function redeem(a) {
  const code = field('Kode redeem', { required: true, maxLength: 200, autocomplete: 'off' });
  ask({
    title: `Redeem di ${a.alias}`, ok: 'Buka Muse',
    body: [h('p', { textContent: 'Kode disalin, lalu halaman Muse akun ini dibuka. Tempel kodenya di menu redeem Muse dan terima sendiri.' }), ...code.nodes],
    submit: async () => {
      const text = code.input.value.trim();
      const copied = await navigator.clipboard?.writeText(text).then(() => true, () => false);
      select(a.id, false);
      setMode('asli');
      go('chat');
      toast(copied ? 'Kode tersalin. Tempel di menu redeem Muse.' : `Salin kode ini: ${text}`);
    },
  });
}

/** Melewatkan VPN berarti Muse melihat alamat internet biasa, jadi selalu dikonfirmasi. */
function setDirect(a, direct) {
  const save = async () => { put(await api('PATCH', `/accounts/${a.id}`, { direct })); pollSoon(); };
  if (!direct) {
    // Akun yang belum pernah terbaca biasanya masih di waiting list, jadi Muse langsung dibuka ulang lewat VPN.
    return save().then(() => (a.logged_in && a.quota ? null : login(a.id)));
  }
  ask({
    title: `Buka ${a.alias} tanpa VPN?`, ok: 'Tanpa VPN', danger: true,
    body: [h('p', { textContent: 'Muse akan melihat alamat internet laptop Anda yang sebenarnya untuk akun ini.' })], submit: save,
  });
}

function removeAccount(a) {
  ask({
    title: `Hapus ${a.alias}?`, ok: 'Hapus akun', danger: true,
    body: [h('p', { textContent: 'Sesi login akun ini dihapus dari laptop. Akun Muse dan obrolannya tidak ikut terhapus.' })],
    submit: async () => {
      await api('DELETE', `/accounts/${a.id}`);
      state.accounts = state.accounts.filter((x) => x.id !== a.id);
      for (const g of state.groups) g.members = g.members.filter((m) => m !== a.id);
      renderGroups();
      if (current === a.id) select(state.accounts[0]?.id ?? null);
      renderAccounts();
      renderTasks();
    },
  });
}

$('refresh-all').onclick = guard(async () => {
  const failed = await refreshMany([...state.accounts]);
  toast(failed.length ? `Gagal diperbarui: ${failed.join(', ')}.` : 'Semua kuota sudah diperbarui.');
});

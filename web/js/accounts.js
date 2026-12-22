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
  const color = Array.from(a.id).reduce((n, c) => (n * 31 + c.codePointAt(0)) % 7, 0);
  return h('span', { className: 'avatar tone-' + color, ariaHidden: 'true' },
    initials, h('i', { className: a.logged_in ? 'online' : 'away' }));
}

function networkName(a) {
  const own = state.account_networks[a?.id];
  if (a?.direct || !(own || state.network.enabled)) return 'Tanpa VPN';
  return own ? `VPN ${own.country} khusus`.replace('  ', ' ') : `VPN ${state.network.country}`.trim();
}

function accountRow(a) {
  const q = a.logged_in ? a.quota : null;
  const f = fuel(q);
  const pending = busy.has(a.id) || waitingLogin.has(a.id);
  const status = busy.has(a.id) ? 'Memperbarui…' : waitingLogin.has(a.id) ? 'Menunggu login…'
    : !a.logged_in ? 'Perlu login' : networkName(a);
  const level = !f ? '' : f.left <= 0 ? 'empty' : f.left <= 20 ? 'low' : 'full';
  const count = unreadAccounts[a.id]?.count;
  const face = h('span', { className: 'account-face' }, avatar(a), count ? h('span', {
    className: 'unread-count', textContent: count > 99 ? '99+' : count,
    ariaLabel: `${count} balasan belum dibaca`,
  }) : null);
  const heading = h('span', { className: 'identity' }, face,
    h('span', {}, h('strong', {}, h('span', { textContent: a.alias }), a.pinned ? icon('pin') : null),
      h('span', { className: 'status', textContent: f?.extra && !pending ? status + ' · Tambahan' : status })));
  const value = f ? f.left + '%' : '—';
  const bar = h('span', { className: 'gauge ' + level }, h('i'));
  bar.style.setProperty('--left', (f?.left ?? 0) + '%');
  const quota = h('span', { className: 'quota ' + level },
    h('span', { className: 'sr', textContent: f ? (f.extra ? 'Sisa tambahan' : 'Sisa kuota') : 'Kuota belum terbaca' }),
    h('b', { textContent: value }), bar);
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

function renderAccounts() {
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
  toast('Jendela Muse terbuka di laptop.');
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
      toast(`${a.alias} berhasil login. Jendela di laptop boleh ditutup.`);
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
      h('button', { type: 'button', textContent: a.logged_in ? 'Buka di laptop' : 'Login di laptop', onclick: close(() => login(a.id)) }),
      state.local ? h('button', { type: 'button', textContent: 'Buka undangan Muse', onclick: close(() => openMuseInvite(a)) }) : null,
      h('button', { type: 'button', textContent: 'Redeem kode', onclick: close(() => redeem(a)) }),
      h('button', { type: 'button', textContent: 'Ekspor obrolan', onclick: close(() => exportAccount(a)) }),
      state.local ? h('button', { type: 'button', textContent: 'Atur VPN', onclick: () => { $('dialog').close(); editAccountVpn(a); } }) : '',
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

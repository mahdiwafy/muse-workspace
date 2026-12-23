// --- Grup ---

const MODES = {
  leader: ['Team Leader', 'Ketua membagi tugas, lalu menyusun hasil akhir dari pekerjaan anggota.'],
  network: ['Muse Network', 'Obrolan antar-Muse lewat Muse Network.'],
  hybrid: ['Hybrid', 'Bagikan masukan Muse Network ke seluruh grup dan riwayatnya. Anggota pertama merangkum hasil.'],
  parallel: ['Serentak', 'Semua anggota menjawab sendiri-sendiri.'],
  review: ['Tinjau', 'Semua menjawab, lalu anggota pertama menyimpulkan.'],
  relay: ['Estafet', 'Bergiliran, masing-masing memperbaiki jawaban sebelumnya.'],
};
let groupId = null;
let groupTimer;
let groupShown = '';
let groupRun = 0;
let groupTranscript = false;
let networkTab = false;
/** Pemilik memilih melihat panel anggota, bukan chat Muse Network. */
let groupViews = false;
/** Ruang chat Muse Network: kontak ketua, transkrip per kontak, dan kiriman yang belum muncul. */
const newPeerChat = () => ({ names: [], teamOpen: null, connecting: '', invite: null, logs: new Map(), avatars: {}, actions: new Map(), files: [], turn: 0, pending: null, asked: false, key: '', error: '' });
let peerChat = newPeerChat();
/** Transkrip tiap grup disimpan, agar membukanya lagi langsung tampil. */
const peerChats = new Map();
/** Ketua: akun Muse pertama di grup. Chat Network hanya tersedia langsung di laptop. */
const chatLeader = (g) => (state.local ? g?.members.map((id) => state.accounts.find((a) => a.id === id)).find(Boolean) : undefined);
let groupTileKey = '';
let groupHistory = [];
let groupApprovals = [];
const autoOpenedMembers = new Set();
const groupTiles = new Map();
const groupRepliesRead = new Map();
// Samakan dengan MAX_VIEWS di muse.rs agar jendela ketiga tersedia untuk pekerjaan grup.
const GROUP_LIVE_LIMIT = 2;
const group = () => state.groups.find((g) => g.id === groupId);
const alias = (id) => state.accounts.find((a) => a.id === id)?.alias ?? state.agents.find((a) => a.id === id)?.name ?? 'Dihapus';
/** Akun Muse dan AI lain. */
const candidates = () => [...state.accounts.map((a) => ({ id: a.id, name: a.alias })), ...state.agents];
/** Anggota yang diminta menjawab pesan berikutnya. Kosong berarti semua. */
let groupTo = [];
const chosenMembers = (g) => g.members.filter((m) => !groupTo.length || groupTo.includes(m));
function museCalls(g) {
  const isMuse = (id) => state.accounts.some((a) => a.id === id);
  const chosen = chosenMembers(g);
  return chosen.filter(isMuse).length + (['review', 'leader', 'hybrid'].includes(g.mode) && chosen.length > 1 && isMuse(chosen[0]) ? 1 : 0);
}
function modeOptions(select, descriptions) {
  for (const [value, [label, hint]] of Object.entries(MODES)) {
    if (value === 'network') continue;
    const option = new Option(descriptions ? label + ' · ' + hint : label, value);
    select.add(option);
  }
}

$('smart-mode').onchange = guard(async () => {
  const g = group();
  const mode = $('smart-mode').value;
  $('smart-mode').disabled = true;
  try {
    await api('PATCH', '/groups/' + g.id, { name: g.name, members: g.members, mode });
    g.mode = mode;
    if (group() === g) {
      setGroupTo([]);
      pollGroup();
    }
  } finally {
    $('smart-mode').disabled = false;
    $('smart-mode').value = group()?.mode ?? 'parallel';
  }
});
function setGroupTo(ids) {
  groupTo = ids;
  renderGroups();
}

function renderGroups() {
  const g = group();
  if (!g) { groupId = null; networkTab = false; }
  if (networkTab || ['network', 'hybrid'].includes(g?.mode)) groupTo = [];
  groupTo = groupTo.filter((id) => g?.members.includes(id));
  $('group-to').replaceChildren(...(groupTo.length ? ['Untuk:', ...groupTo.map((id) => h('button', {
    type: 'button', textContent: `${alias(id)} ✕`, ariaLabel: `Batal memilih ${alias(id)}`,
    onclick: () => { setGroupTo(groupTo.filter((x) => x !== id)); $('group-text').focus(); },
  }))] : []));
  $('group-name').textContent = g ? g.name : 'Smart Group';
  $('smart-tools').hidden = !g;
  if (!$('smart-mode').options.length) modeOptions($('smart-mode'), false);
  networkTab = Boolean(chatLeader(g)) && !groupViews;
  $('group-source').hidden = !chatLeader(g);
  $('group-source').textContent = groupViews ? 'Chat Network' : 'Tampilan Muse';
  const network = networkTab;
  $('smart-mode').value = g?.mode ?? 'parallel';
  if (g?.mode === 'network' && !network) $('smart-mode').value = 'parallel';
  $('network-input').hidden = network || g?.mode !== 'hybrid';
  $('group-skill').hidden = network || !state.skills.length;
  $('group-attach').hidden = !network;
  renderPeerFiles();
  $('group-meta').textContent = !g ? '' : network ? 'Muse Network · lewat ' + chatLeader(g).alias : `${museCalls(g)} pesan Muse tiap kirim`;
  $('group-text').placeholder = network ? 'Tulis pesan untuk grup' : g?.mode === 'hybrid' ? 'Pesan untuk seluruh grup' : 'Tulis pesan, @ untuk memilih';
  renderMemberGrid(g);
  showGroupLayout();
  $('groups').hidden = Boolean(g);
  $('add-group').hidden = Boolean(g);
  $('group-prompts').hidden = !g || !state.prompts.length;
  for (const id of ['all-groups', 'edit-group', 'group-discuss', 'group-layout', 'group-composer']) $(id).hidden = !g;
  $('group-composer').classList.toggle('attachable', network);
  $('smart-tools').hidden = !g || network;
  $('group-layout').hidden = !g || network;
  $('group-discuss').hidden = !g || network;
  $('smart-progress').textContent = g ? MODES[g.mode][1] : '';
  if (network) renderPeerBar(g);
  if (!g) {
    $('group-meta').textContent = state.groups.length ? state.groups.length + ' grup · Pilih tim untuk melanjutkan' : 'Satukan akun Muse dan AI lain dalam satu tim.';
    $('groups').replaceChildren(...(state.groups.length ? state.groups.map(groupCard) : [
      h('li', { className: 'team-empty' }, icon('group'), h('b', { textContent: 'Bentuk tim pertamamu' }),
        h('p', { textContent: 'Pilih 2–50 anggota, tentukan ketua, lalu bagi peran. Coba Serentak untuk membandingkan ide atau Team Leader untuk membagi tugas.' })),
    ]));
  }
}

function groupCard(team) {
  const [label, description] = MODES[chatLeader(team) ? 'network' : team.mode];
  const names = team.members.map(alias);
  const faces = team.members.slice(0, 5).map((id) => {
    const el = avatar(state.accounts.find((x) => x.id === id) ?? { id, alias: alias(id) });
    el.querySelector('i').remove();
    return el;
  });
  const room = faces[0]?.className.match(/tone-\d/)?.[0] ?? 'tone-2';
  const extra = names.length - faces.length;
  return h('li', {}, h('button', { type: 'button', onclick: () => openGroup(team.id) },
    h('span', { className: 'team-faces ' + room }, ...faces, extra > 0 ? h('span', { className: 'more-faces', textContent: '+' + extra }) : null),
    h('b', { textContent: team.name }),
    h('span', { className: 'team-names', textContent: `${names[0]} memimpin ${names.slice(1, 4).join(', ')}${names.length > 4 ? ` dan ${names.length - 4} lagi` : ''}` }),
    h('span', { className: 'meta', textContent: `${label}. ${description}` })));
}

/** Nama kontak di Muse tidak sama dengan alias akun, jadi pasangannya dipilih pemilik sekali lalu diingat. */
function teamMemory(g) {
  try {
    return { links: {}, send: {}, ...JSON.parse(localStorage.getItem('tim:v1:' + g.id)) };
  } catch {
    return { links: {}, send: {} };
  }
}
function saveTeam(g, change) {
  const team = teamMemory(g);
  change(team);
  localStorage.setItem('tim:v1:' + g.id, JSON.stringify(team));
  renderPeerBar(g);
}
/** Kontak di luar anggota grup tidak ikut menerima begitu ada anggota yang sudah dipasangkan. */
function receivers(g) {
  const team = teamMemory(g);
  const linked = g.members.map((id) => team.links[id]).filter((name) => peerChat.names.includes(name));
  return peerChat.names.filter((name) => team.send[name] ?? (!linked.length || linked.includes(name)));
}

function connectSteps(g, leader, member) {
  const step = (title, hint, label, action) => h('li', {}, h('div', {}, h('b', { textContent: title }),
    h('p', { className: 'meta', textContent: hint })), h('button', { type: 'button', textContent: label, onclick: guard(action) }));
  return h('ol', { className: 'team-steps' },
    step(`Salin tautan dari ${leader.alias}`, 'Jendela Muse terbuka. Pilih Copy link. Tautan hanya berlaku sekali.', 'Ambil tautan',
      () => api('POST', `/accounts/${leader.id}/network/peers`, { share: true })),
    step(`Buka tautan di ${member.alias}`, 'Tempel tautannya, lalu periksa pengirimnya di Muse.', 'Tempel tautan',
      () => openMuseInvite(member)),
    step('Setujui, lalu periksa', 'Persetujuan Anda tekan sendiri di Muse. Setelah itu pilih nama kontaknya di atas.', 'Periksa koneksi',
      async () => {
        await api('POST', `/accounts/${leader.id}/network/peers`, { background: true });
        toast('Daftar kontak sedang dibaca ulang.');
        pollGroup();
      }));
}

/** Satu panggilan sambung. Bila gagal, panel menampilkan langkah manual. */
async function connectStep(g, leader, member, body, busy) {
  const chat = peerChat;
  Object.assign(chat, { connecting: member.id, invite: { busy } });
  renderPeerBar(g);
  try {
    const found = await api('POST', `/accounts/${member.id}/network/connect`, { from: leader.id, ...body });
    chat.invite = found;
    return found;
  } catch (e) {
    chat.invite = { manual: true };
    throw e;
  } finally {
    if (chat === peerChat) { renderPeerBar(g); pollGroup(); }
  }
}

/** Sekali tekan: tautan, persetujuan anggota, lalu konfirmasi ketua, tanpa jendela Muse.
 * Menekan Hubungkan adalah persetujuan pemilik untuk kedua akunnya sendiri. Undangan yang sudah
 * menunggu sebelumnya bisa milik orang lain, jadi tetap dikonfirmasi lewat tombol. */
async function startConnect(g, leader, member) {
  const chat = peerChat;
  const found = await connectStep(g, leader, member, {}, 'Menghubungkan… sekitar satu menit.');
  if (found.connected) return alreadyConnected(g, chat, member);
  if (!found.name) return;
  const next = await connectStep(g, leader, member, { accept: found.name }, 'Menyetujui…');
  if (next.confirm) return confirmConnect(g, leader, member, next.confirm);
  toast(`Disetujui. Buka Muse ${leader.alias} untuk menekan Confirm.`);
}

/** Nama dari konfirmasi adalah nama kontak anggota ini, jadi langsung dipasangkan. */
async function confirmConnect(g, leader, member, name) {
  const chat = peerChat;
  await connectStep(g, leader, member, { confirm: name }, 'Mengonfirmasi…');
  Object.assign(chat, { connecting: '', invite: null, asked: false, names: [] });
  if (chat !== peerChat) return;
  saveTeam(g, (t) => { t.links[member.id] = name; });
  toast(`${member.alias} terhubung.`);
}

/** Kontak dipasangkan sendiri hanya bila tinggal satu yang belum punya pasangan. */
function alreadyConnected(g, chat, member) {
  Object.assign(chat, { connecting: '', invite: null });
  const { links } = teamMemory(g);
  const free = chat.names.filter((name) => !g.members.some((id) => links[id] === name));
  if (free.length === 1) saveTeam(g, (t) => { t.links[member.id] = free[0]; });
  toast(free.length === 1 ? `${member.alias} sudah terhubung.` : `${member.alias} sudah terhubung. Pilih nama kontaknya dari daftar.`);
}

function connectPanel(g, leader, member) {
  const invite = peerChat.invite;
  if (!invite) return null;
  if (invite.manual) return h('div', { className: 'team-manual' },
    h('p', { className: 'meta', role: 'status', textContent: 'Cara otomatis belum berhasil. Ikuti langkah manual ini.' }), connectSteps(g, leader, member));
  if (invite.busy) return h('p', { className: 'team-invite meta', role: 'status', textContent: invite.busy });
  if (invite.confirm) return h('div', { className: 'team-invite' },
    h('b', { textContent: `${invite.confirm} sudah menerima undangan` }),
    h('p', { className: 'meta', textContent: `Muse meminta ${leader.alias} mengonfirmasi agar keduanya terhubung.` }),
    h('div', { className: 'peer-buttons' },
      h('button', { type: 'button', textContent: 'Konfirmasi', onclick: guard(() => confirmConnect(g, leader, member, invite.confirm)) })));
  return null;
}

function teamRow(g, leader, member) {
  const team = teamMemory(g);
  const name = peerChat.names.includes(team.links[member.id]) ? team.links[member.id] : '';
  const taken = new Set(g.members.filter((id) => id !== member.id).map((id) => team.links[id]));
  const free = peerChat.names.filter((n) => !taken.has(n));
  const open = peerChat.connecting === member.id;
  const pick = h('select', { ariaLabel: `Nama kontak ${member.alias} di ${leader.alias}`, hidden: !free.length,
    onchange: (e) => saveTeam(g, (t) => {
      delete t.send[e.target.value];
      if (e.target.value) t.links[member.id] = e.target.value;
      else delete t.links[member.id];
    }) }, h('option', { value: '', textContent: 'Pilih nama kontaknya…' }), ...free.map((n) => h('option', { value: n, textContent: n })));
  pick.value = name;
  const status = name ? `Terhubung sebagai ${name}`
    : !peerChat.asked && !peerChat.names.length ? 'Memeriksa koneksi…'
    : free.length ? 'Kontak yang mana akun ini? Pilih, atau hubungkan baru.' : `Belum terhubung dengan ${leader.alias}`;
  const send = name ? h('label', { className: 'check' }, h('input', { type: 'checkbox', checked: receivers(g).includes(name),
    onchange: (e) => saveTeam(g, (t) => { t.send[name] = e.target.checked; }) }), 'Terima pesan') : null;
  const connect = name ? null : h('button', { type: 'button', textContent: open ? 'Tutup' : 'Hubungkan', ariaExpanded: String(open),
    disabled: Boolean(peerChat.invite?.busy), onclick: guard(() => {
      if (!open) return startConnect(g, leader, member);
      Object.assign(peerChat, { connecting: '', invite: null });
      renderPeerBar(g);
    }) });
  return h('li', { className: name ? 'team-row linked' : 'team-row' },
    avatar(member),
    h('div', { className: 'team-who' }, h('b', { textContent: member.alias }), h('span', { className: 'meta', textContent: status })),
    h('div', { className: 'team-do' }, name ? null : pick, send, connect),
    open && !name ? connectPanel(g, leader, member) : null);
}

function renderPeerBar(g) {
  const leader = chatLeader(g);
  const team = teamMemory(g);
  const members = g.members.filter((id) => id !== leader.id).map((id) => state.accounts.find((a) => a.id === id)).filter(Boolean);
  const linked = members.filter((m) => peerChat.names.includes(team.links[m.id]));
  const to = receivers(g);
  const who = to.map((name) => members.find((m) => team.links[m.id] === name)?.alias ?? name);
  const open = peerChat.teamOpen ?? (peerChat.asked || peerChat.names.length > 0 ? linked.length < members.length : false);
  $('group-text').placeholder = who.length ? `Pesan untuk ${who.join(', ')}` : 'Tulis pesan untuk grup';

  const summary = h('div', { className: 'team-summary' },
    h('span', { className: 'peer-self' }, avatar(leader), h('strong', { textContent: leader.alias })),
    h('span', { className: 'peer-line', ariaHidden: 'true' }),
    h('span', { className: 'team-to' }, ...to.map(peerFace),
      h('span', { textContent: who.length ? who.join(', ') : peerChat.asked || peerChat.names.length ? 'Belum ada penerima' : 'Membaca kontak…' })),
    h('button', { type: 'button', textContent: open ? 'Lihat chat' : `Atur tim · ${linked.length}/${members.length}`, ariaExpanded: String(open),
      onclick: () => { peerChat.teamOpen = !open; renderPeerBar(g); } }));
  // Selagi mengatur tim, panel memakai ruang chat agar langkahnya tidak terpotong.
  $('connection-map').classList.toggle('open', open);
  if (!open) return $('connection-map').replaceChildren(summary);

  const others = peerChat.names.filter((n) => !members.some((m) => team.links[m.id] === n));
  const chips = others.map((name) => h('button', { type: 'button', className: 'peer-chip', ariaPressed: String(to.includes(name)),
    onclick: () => saveTeam(g, (t) => { t.send[name] = !to.includes(name); }) }, peerFace(name), name));
  $('connection-map').replaceChildren(summary, h('div', { className: 'team-panel' },
    h('p', { className: 'meta', textContent: `Pesan grup dikirim lewat ${leader.alias}. Tekan Hubungkan di tiap anggota; persetujuan di kedua akun ditekan otomatis.` }),
    h('ul', { className: 'team-list' }, ...members.map((m) => teamRow(g, leader, m))),
    chips.length ? h('div', { className: 'peer-chips', role: 'group', ariaLabel: 'Kontak lain di luar anggota grup' },
      h('span', { className: 'meta', textContent: 'Kontak lain:' }), ...chips) : null,
    h('div', { className: 'team-more' },
      h('button', { type: 'button', textContent: 'Buka di Muse ↗', hidden: !peerChat.names.length,
        onclick: guard(() => api('POST', `/accounts/${leader.id}/network/peers`, { contact: to[0] ?? peerChat.names[0] })) }),
      h('button', { type: 'button', textContent: 'Izin dan aktivitas', onclick: () => openPeers(leader.id, g.members) }))));
}

function peerFace(name) {
  const face = avatar({ id: name, alias: name, avatar: peerChat.avatars[name] });
  face.querySelector('i').remove();
  return face;
}

/** Lampiran diambil penuh hanya saat diminta, lalu disimpan lewat unduhan browser. */
function peerFile(m, file) {
  const save = h('button', { type: 'button', className: 'peer-file', title: 'Unduh ' + file.name, ariaLabel: 'Unduh ' + file.name,
    onclick: guard(async () => {
      const leader = chatLeader(group());
      save.disabled = true;
      try {
        const got = await api('POST', `/accounts/${leader.id}/network/file`, { contact: m.contact, message: m.id, name: file.name });
        h('a', { href: got.data, download: got.name }).click();
      } finally {
        save.disabled = false;
      }
    }) },
  file.thumb ? h('img', { src: file.thumb, alt: file.name, onload: () => {
    // Gambar menambah tinggi setelah tampil; tetap di bawah bila pemilik sedang di bawah.
    const box = $('group-messages');
    if (box.scrollHeight - box.scrollTop - box.clientHeight < 400) box.scrollTop = box.scrollHeight;
  } }) : null,
  h('span', {}, icon('download'), file.name));
  return save;
}

/** Kartu persetujuan dan saran balasan dari obrolan utama tiap anggota. */
function peerActions() {
  return [...peerChat.actions].flatMap(([id, found]) => {
    const account = state.accounts.find((a) => a.id === id);
    if (!account) return [];
    const press = (title, label) => h('button', { type: 'button', textContent: label, onclick: guard(async (e) => {
      const chat = peerChat;
      e.target.disabled = true;
      try {
        await api('POST', `/accounts/${id}/actions/click`, { title, label, here: true });
      } finally {
        chat.actions.delete(id);
        if (chat === peerChat) { pollGroup(); renderPeerMessages(); }
      }
    }) });
    const card = (heading, detail, buttons) => h('div', { className: 'peer-row' }, avatar(account),
      h('div', { className: 'peer-msg action' }, h('b', { textContent: account.alias }),
        h('div', { className: 'peer-text', textContent: heading }),
        detail ? h('p', { className: 'meta', textContent: detail }) : null,
        h('div', { className: 'peer-buttons' }, ...buttons)));
    return [
      ...found.approvals.map((a) => card(a.title, a.detail, a.buttons.map((label) => press(a.title, label)))),
      ...(found.replies.length ? [card('Saran balasan di Muse', '', found.replies.map((label) => press('', label)))] : []),
    ];
  });
}

/** Satu anggota per giliran, agar halaman Muse tidak terus berpindah. */
async function loadPeerActions(g, chat) {
  const members = g.members.filter((id) => state.accounts.some((a) => a.id === id));
  if (chat.turn++ % 3 || !members.length) return;
  const id = members[((chat.turn - 1) / 3) % members.length];
  // Halaman anggota yang sedang meninjau undangan tidak boleh dipindahkan.
  if (id === chat.connecting) return;
  try {
    chat.actions.set(id, await api('POST', `/accounts/${id}/actions`, { here: true, group_id: g.id }));
  } catch {
    chat.actions.delete(id);
  }
}

/** Pesan sendiri yang sama ke beberapa kontak tampil sekali saja. */
function mergePeerLogs(logs) {
  const all = [...logs].flatMap(([contact, list]) => list.map((m) => ({ ...m, contact })))
    .sort((a, b) => a.time.localeCompare(b.time));
  const same = (a, b) => a.text === b.text && (a.files ?? []).map((f) => f.name).join() === (b.files ?? []).map((f) => f.name).join();
  return all.filter((m, i) => !m.mine || !all.slice(0, i).some((o) => o.mine && same(o, m)
    && Math.abs(Date.parse(m.time) - Date.parse(o.time)) < 60000));
}

function renderPeerMessages() {
  const leader = chatLeader(group());
  const messages = mergePeerLogs(peerChat.logs);
  if (peerChat.pending && messages.some((m) => m.mine && Date.parse(m.time) > peerChat.pending.since)) peerChat.pending = null;
  const key = JSON.stringify([messages.map((m) => [m.id, m.text, (m.files ?? []).map((f) => f.name)]), [...peerChat.actions],
    Object.keys(peerChat.avatars), leader?.avatar?.length, peerChat.pending, peerChat.error, peerChat.names.length]);
  if (key === peerChat.key) return;
  peerChat.key = key;
  const box = $('group-messages');
  const atEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 80;
  const clock = (time) => (time ? new Date(time).toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' }) : '');
  const own = () => (leader?.avatar ? avatar(leader) : peerChat.avatars[''] ? avatar({ ...leader, avatar: peerChat.avatars[''] }) : avatar(leader));
  const bubble = (m) => h('div', { className: m.mine ? 'peer-row mine' : 'peer-row' },
    m.mine ? own() : peerFace(m.from),
    h('div', { className: m.mine ? 'peer-msg mine' : 'peer-msg' },
      m.mine ? null : h('b', { textContent: m.from }),
      m.text ? h('div', { className: 'peer-text', textContent: m.text }) : null,
      ...(m.files ?? []).map((file) => peerFile(m, file)),
      h('time', { textContent: clock(m.time) })));
  const rows = messages.map(bubble);
  if (peerChat.pending) rows.push(h('div', { className: 'peer-msg mine wait' }, h('div', { className: 'peer-text', textContent: peerChat.pending.text }),
    h('time', { textContent: 'Diteruskan Muse…' })));
  rows.push(...peerActions());
  if (peerChat.error) rows.push(h('p', { className: 'blank', role: 'status', textContent: peerChat.error }));
  box.replaceChildren(...(rows.length ? rows : [h('p', { className: 'blank',
    textContent: peerChat.names.length ? 'Belum ada percakapan. Kirim pesan pertama.' : 'Kontak Muse Network akan tampil di sini.' })]));
  if (atEnd) box.scrollTop = box.scrollHeight;
}

function renderPeerFiles() {
  const files = networkTab ? peerChat.files : [];
  $('group-files').hidden = !files.length;
  $('group-files').replaceChildren(...files.map((file) => h('button', { type: 'button', textContent: `${file.name} ✕`,
    ariaLabel: 'Batalkan ' + file.name,
    onclick: () => { peerChat.files = peerChat.files.filter((f) => f !== file); renderPeerFiles(); } })));
}

$('group-attach').onclick = () => $('group-file').click();
$('group-file').onchange = guard(async () => {
  const chat = peerChat;
  const chosen = [...$('group-file').files];
  $('group-file').value = '';
  const total = [...chat.files, ...chosen].reduce((n, f) => n + f.size, 0);
  if (chat.files.length + chosen.length > 4 || total > 15 * 1024 * 1024) fail(ERRORS.berkas_tidak_sah);
  const read = (file) => new Promise((done, broken) => {
    const reader = new FileReader();
    reader.onload = () => done({ name: file.name, size: file.size, type: file.type, data: reader.result.split(',')[1] ?? '' });
    reader.onerror = () => broken(new Error('Berkas tidak bisa dibaca.'));
    reader.readAsDataURL(file);
  });
  chat.files.push(...await Promise.all(chosen.filter((f) => f.size).map(read)));
  renderPeerFiles();
});

async function loadPeerChat(g, run) {
  const chat = peerChat;
  const leader = chatLeader(g);
  const stale = () => run !== groupRun || chat !== peerChat;
  const known = (await api('GET', '/network/peers' + (chat.names.length ? '' : '?fresh=true')))[leader.id]?.names ?? [];
  if (stale()) return;
  if (known.length && known.join() !== chat.names.join()) {
    chat.names = known;
    renderPeerBar(g);
  }
  if (!chat.names.length) {
    if (!chat.asked) {
      await api('POST', `/accounts/${leader.id}/network/peers`, { background: true });
      chat.asked = true;
      chat.error = '';
      if (!stale()) renderPeerBar(g);
    }
    return renderPeerMessages();
  }
  for (const contact of chat.names) {
    let found;
    try {
      found = await api('POST', `/accounts/${leader.id}/network/chat`, { contact });
    } catch (e) {
      // Satu kontak yang gagal tidak boleh menahan kontak lain.
      if (stale()) return;
      chat.error = `${contact}: ${message(e)}`;
      renderPeerMessages();
      continue;
    }
    const { messages, avatars } = found;
    if (stale()) return;
    chat.logs.set(contact, messages);
    const fresh = Object.keys(avatars ?? {}).some((name) => !chat.avatars[name]);
    Object.assign(chat.avatars, avatars);
    if (fresh) renderPeerBar(g);
    if (chat.error.startsWith(contact + ':')) chat.error = '';
    renderPeerMessages();
  }
  await loadPeerActions(g, chat);
  // Host menyalin avatar saat halaman akun dibaca; ambil agar daftar akun ikut berubah.
  if (g.members.some((id) => state.accounts.some((x) => x.id === id && !x.avatar))) {
    const fresh = (await api('GET', '/state')).accounts;
    if (fresh.some((x) => x.avatar !== state.accounts.find((y) => y.id === x.id)?.avatar)) {
      state.accounts = fresh;
      renderAccounts();
      if (!stale()) renderPeerBar(g);
    }
  }
  if (!stale()) renderPeerMessages();
}

function showGroupLayout() {
  const g = group();
  $('connection-map').hidden = !g || !networkTab;
  $('group-members').hidden = !g || networkTab || groupTranscript;
  $('group-messages').hidden = !g || (!networkTab && !groupTranscript);
  $('group-layout').textContent = groupTranscript ? 'Panel anggota' : 'Percakapan';
  applyTiles();
}
$('group-layout').onclick = () => {
  groupTranscript = !groupTranscript;
  if (groupTranscript) closeGroupViews();
  showGroupLayout();
  const box = $('group-messages');
  if (groupTranscript) box.scrollTop = box.scrollHeight;
};

function renderMemberGrid(g) {
  const members = (networkTab ? [] : g?.members ?? []).map((id) => {
    const account = state.accounts.find((a) => a.id === id);
    const agent = state.agents.find((a) => a.id === id);
    const type = account ? 'Akun Muse' : AGENT_KINDS[agent?.kind] ?? 'Akun dihapus';
    const lead = id === g.members[0];
    const kind = [lead && 'Ketua', g.roles?.[id] || type].filter(Boolean).join(' · ');
    return { id, account, name: alias(id), kind };
  });
  const key = JSON.stringify([g?.id, members.map(({ id, name, kind }) => [id, name, kind])]);
  if (key === groupTileKey) return;
  groupTileKey = key;
  closeGroupViews();
  groupTiles.clear();
  const tiles = members.map(({ id, account, name, kind }) => {
    const face = avatar(account ?? { id, alias: name });
    face.setAttribute('aria-hidden', 'true');
    if (!account) face.querySelector('i').remove();
    const heading = h('h3', { textContent: name, title: name });
    const progress = h('span', { className: 'group-progress meta', role: 'status' });
    const history = h('div', { className: 'group-tile-text', tabIndex: 0, ariaLabel: `Percakapan ${name}`, hidden: Boolean(account) && !state.local });
    const noticeText = h('p', {});
    const noticeAction = h('button', { type: 'button' });
    const note = h('div', { className: 'notice group-tile-note', role: 'status', hidden: true }, noticeText, noticeAction);
    const hint = h('p', { role: 'status', textContent: state.local ? 'Mode teks. Buka Muse untuk melihat halaman aslinya.' : 'Halaman Muse terbuka saat akun mulai menjawab.' });
    const placeholder = h('div', { className: 'group-muse-placeholder' }, icon('screen'), hint,
      h('button', { type: 'button', textContent: 'Buka Muse', onclick: () => openGroupMember(id) }));
    const area = h('div', { className: 'group-tile-view', hidden: !account || state.local }, placeholder);
    const toggle = account ? h('button', {
      type: 'button', textContent: state.local ? 'Buka Muse' : 'Mode teks', ariaLabel: `${state.local ? 'Buka Muse' : 'Mode teks'} ${name}`, onclick: () => {
        const tile = groupTiles.get(id);
        if (tile.textMode) {
          closeGroupMember(tile);
          openGroupMember(id);
        } else closeGroupMember(tile, true);
        readGroupReply(tile);
      },
    }) : null;
    const element = h('article', { className: 'group-tile', ariaLabel: name },
      h('header', {}, h('div', { className: 'group-tile-member' }, face,
        h('div', {}, heading, h('p', { className: 'meta', textContent: kind }), progress)), toggle,
        account && state.local ? h('button', { type: 'button', textContent: 'Mini', ariaLabel: `Jendela kecil ${name}`, onclick: guard(() => api('POST', `/accounts/${id}/pip`)) }) : null,
        h('button', { type: 'button', textContent: 'Perbesar', ariaLabel: `Perbesar ${name}`, onclick: () => enlarge(id) })),
      note, history, area);
    const notice = (text, label, action) => {
      note.hidden = !text;
      noticeText.textContent = text ?? '';
      noticeAction.hidden = !action;
      if (action) Object.assign(noticeAction, { textContent: label, onclick: guard(action) });
    };
    const tile = { id, name, history, area, placeholder, hint, toggle, notice, progress, viewer: null, waitingLogin: false, textMode: Boolean(account) && state.local };
    progress.onclick = () => {
      closeGroupMember(tile, Boolean(tile.toggle));
      readGroupReply(tile);
      history.focus();
    };
    groupTiles.set(id, tile);
    return element;
  });
  $('group-members').replaceChildren(...tiles);
  allMembers = false;
  $('group-filter').value = 'all';
  $('group-members').classList.remove('focus');
  applyTiles();
  updateMemberTranscripts();
}

/** Hanya 10 panel yang tampil kecuali diminta semua; saringan berlaku di atasnya. */
let allMembers = false;
function applyTiles() {
  const box = $('group-members');
  const want = $('group-filter').value;
  const tiles = [...groupTiles.entries()];
  tiles.forEach(([id, tile], i) => {
    const element = tile.area.closest('article');
    const match = want === 'all' || (want === 'waiting' ? groupApprovals.includes(id) : element.classList.contains('working'));
    element.hidden = !match || (want === 'all' && !allMembers && i >= 10);
  });
  if (!tiles.some(([, tile]) => tile.area.closest('article').classList.contains('big'))) box.classList.remove('focus');
  const extra = tiles.length - 10;
  $('group-more').textContent = allMembers ? 'Tampilkan 10 saja' : `+${extra} anggota lain`;
  $('group-more').hidden = box.hidden || extra <= 0 || want !== 'all';
  $('group-filter').hidden = box.hidden || tiles.length < 2;
}
$('group-more').onclick = () => {
  allMembers = !allMembers;
  if (!allMembers) for (const tile of [...groupTiles.values()].slice(10)) closeGroupMember(tile);
  applyTiles();
};
$('group-filter').onchange = applyTiles;

/** Satu panel dibesarkan, anggota lain mengecil di sampingnya. Ketuk lagi untuk kembali. */
function enlarge(id) {
  const element = groupTiles.get(id).area.closest('article');
  const on = !element.classList.contains('big');
  for (const tile of groupTiles.values()) tile.area.closest('article').classList.remove('big');
  element.classList.toggle('big', on);
  $('group-members').classList.toggle('focus', on);
  if (on) openGroupMember(id);
}

function updateMemberTranscripts() {
  const asked = groupHistory.findLastIndex((m) => !m.account_id);
  const latest = groupHistory.slice(asked + 1);
  for (const tile of groupTiles.values()) {
    const { history } = tile;
    const atEnd = history.scrollHeight - history.scrollTop - history.clientHeight < 72;
    const rows = groupHistory.filter((m) => m.account_id ? m.account_id === tile.id : !m.to.length || m.to.includes(tile.id));
    history.replaceChildren(...(rows.length ? rows.map((m) => groupBubble(m, groupApprovals))
      : [h('p', { className: 'blank', textContent: 'Belum ada pesan untuk anggota ini.' })]));
    if (atEnd) history.scrollTop = history.scrollHeight;
    const turns = latest.filter((m) => m.account_id === tile.id);
    tile.progress.closest('article').classList.toggle('working', turns.some((m) => m.status === 'answering'));
    const current = turns.findLast((m) => m.status === 'answering') ?? turns.at(-1);
    tile.reply = turns.findLast((m) => m.status === 'done')?.id;
    const fresh = tile.reply && groupRepliesRead.get(`${groupId}/${tile.id}`) !== tile.reply;
    tile.progress.replaceChildren();
    if (groupApprovals.includes(tile.id)) tile.progress.textContent = 'Perlu persetujuan';
    else if (current?.status === 'answering') tile.progress.textContent = 'Sedang menjawab';
    else if (current?.status === 'waiting') tile.progress.textContent = 'Menunggu giliran';
    else if (current?.status === 'failed') tile.progress.textContent = 'Jawaban belum tersedia';
    else if (tile.reply && !fresh) tile.progress.textContent = 'Sudah dibaca';
    if (fresh) tile.progress.append(h('button', { type: 'button', textContent: 'Balasan baru' }));
  }
  applyTiles();
}

function readGroupReply(tile) {
  if (!tile.reply) return;
  groupRepliesRead.set(`${groupId}/${tile.id}`, tile.reply);
  updateMemberTranscripts();
}

function openGroupMember(id, automatic = false) {
  const tile = groupTiles.get(id);
  const g = group();
  if (!tile?.toggle || tile.viewer || !g || !groupVisible() || (automatic && tile.textMode)) return;
  closeGroupMember(tile);
  if ([...groupTiles.values()].filter((item) => item.viewer).length >= GROUP_LIVE_LIMIT) {
    tile.hint.textContent = 'Dua tampilan Muse sedang aktif. Alihkan salah satunya ke Mode teks.';
    return;
  }
  groupTranscript = false;
  tile.textMode = false;
  showGroupLayout();
  const canvas = h('canvas', { role: 'img', ariaLabel: `Halaman Muse ${tile.name}` });
  const keys = h('textarea', {
    className: 'group-tile-keys', ariaLabel: `Ketik ke Muse ${tile.name}`,
    autocapitalize: 'sentences', autocomplete: 'off', spellcheck: false,
  });
  const status = h('p', { className: 'group-tile-status blank', role: 'status' });
  const type = h('button', { type: 'button', className: 'group-tile-type', textContent: 'Ketik' });
  tile.area.replaceChildren(canvas, keys, status, type);
  tile.area.hidden = false;
  tile.history.hidden = true;
  tile.toggle.textContent = 'Mode teks';
  tile.toggle.ariaLabel = `Mode teks ${tile.name}`;
  tile.waitingLogin = false;
  tile.viewer = museViewer({ root: tile.area, canvas, keys, status, type, dprCap: 1 }, tile.notice, (_, code) => {
    closeGroupMember(tile);
    if (code === 'perlu_login') {
      tile.waitingLogin = true;
      tile.notice('Login harus diselesaikan di laptop.', 'Buka di laptop', () => resumeAfterLogin(id));
    } else if (code === 'obrolan_grup_tertutup') {
      tile.hint.textContent = 'Obrolan grup belum terbuka di Muse. Kirim pesan ke grup untuk membukanya.';
      tile.notice(null);
    } else {
      tile.notice(message({ code }), 'Coba lagi', () => openGroupMember(id));
    }
  });
  tile.viewer.open(id, g.id, () => groupVisible() && groupId === g.id && !groupTranscript);
  if (!automatic) readGroupReply(tile);
  if (!automatic && !wide.matches) tile.toggle.focus({ preventScroll: true });
}

function closeGroupMember(tile, textMode = tile.textMode) {
  tile.viewer?.dispose();
  tile.viewer = null;
  tile.waitingLogin = false;
  tile.textMode = textMode;
  tile.area.hidden = !tile.toggle || textMode;
  tile.area.replaceChildren(tile.placeholder);
  tile.history.hidden = Boolean(tile.toggle) && !textMode;
  if (tile.toggle) {
    tile.toggle.textContent = textMode ? 'Buka Muse' : 'Mode teks';
    tile.toggle.ariaLabel = `${tile.toggle.textContent} ${tile.name}`;
  }
  tile.notice(null);
}

function closeGroupViews() {
  for (const tile of groupTiles.values()) closeGroupMember(tile);
}

function resumeGroupView(id) {
  if (groupTiles.get(id)?.waitingLogin) openGroupMember(id);
}

function openFirstGroupViews(asked) {
  // Di laptop tile mulai mode teks; screencast hanya dibuka atas klik pemilik.
  if (state.local || networkTab || groupTranscript || asked < 0 || !wide.matches || !groupVisible()) return;
  const active = new Set(groupHistory.slice(asked + 1)
    .filter((m) => m.status === 'answering' || m.status === 'done').map((m) => m.account_id));
  for (const tile of groupTiles.values()) {
    if (!tile.toggle || tile.textMode || !active.has(tile.id) || autoOpenedMembers.has(tile.id) || tile.area.closest('article').hidden) continue;
    autoOpenedMembers.add(tile.id);
    openGroupMember(tile.id, true);
  }
}

function showBoardTeam() {
  const on = roomy.matches && document.body.dataset.tab === 'akun' && state.groups.length > 0;
  const was = document.body.classList.contains('with-team');
  document.body.classList.toggle('with-team', on);
  if (!on) {
    // Tata letak percakapan milik panel samping tidak terbawa ke menu Grup.
    if (was) { groupTranscript = false; showGroupLayout(); }
    return;
  }
  if (!group()) openGroup(state.groups[0].id);
  // Panel samping sempit: tampilkan percakapan, bukan panel anggota.
  groupTranscript = true;
  closeGroupViews();
  showGroupLayout();
}
roomy.addEventListener('change', () => go(document.body.dataset.tab));

function openGroup(id) {
  closeGroupViews();
  groupId = id;
  peerChat = peerChats.get(id) ?? newPeerChat();
  peerChats.set(id, peerChat);
  peerChat.key = '';
  groupViews = false;
  $('connection-map').replaceChildren();
  groupTranscript = boardTeam();
  groupHistory = [];
  groupApprovals = [];
  autoOpenedMembers.clear();
  $('group-discuss').disabled = true;
  groupShown = '';
  groupTo = [];
  $('group-text').value = '';
  $('network-input').value = '';
  $('smart-final').hidden = true;
  $('smart-progress').textContent = '';
  $('group-messages').replaceChildren(h('p', { className: 'blank', textContent: 'Membuka grup…' }));
  renderGroups();
  if (networkTab && peerChat.logs.size) renderPeerMessages();
  pollGroup();
}
$('group-source').onclick = () => {
  groupViews = !groupViews;
  closeGroupViews();
  groupShown = '';
  peerChat.key = '';
  $('group-messages').replaceChildren(h('p', { className: 'blank', textContent: 'Memuat…' }));
  renderGroups();
  if (networkTab) renderPeerMessages();
  pollGroup();
};
$('all-groups').onclick = () => { groupId = null; renderGroups(); pollGroup(); };

const AGENT_KINDS = { api: 'API', claude: 'Claude Code', codex: 'Codex' };
/** Foto profil. Akun Muse membuka halaman aslinya; AI lain hanya punya keterangan. */
function profile(id, name, waiting) {
  const a = state.accounts.find((x) => x.id === id);
  const agent = state.agents.find((x) => x.id === id);
  const face = avatar(a ?? { id, alias: name });
  if (!a) face.querySelector('i').remove();
  if (!a && !agent) return h('span', { className: 'who' }, face);
  if (waiting) face.append(h('em', { textContent: '!' }));
  const b = h('button', {
    type: 'button', className: 'who',
    title: a ? 'Buka halaman Muse' : 'Tentang AI ini',
    ariaLabel: `${a ? 'Buka halaman Muse' : 'Tentang'} ${name}${waiting ? ', menunggu persetujuan' : ''}`,
    onclick: () => (a ? openGroupMember(id) : toast(`${name} · ${AGENT_KINDS[agent.kind]} · ${agent.model || 'model bawaan'}. AI ini tidak punya halaman Muse.`)),
  }, face);
  b.dataset.id = id;
  return b;
}

function groupBubble(m, approvals) {
  const approve = approvals.includes(m.account_id);
  const waiting = m.status === 'waiting' || m.status === 'answering';
  const text = m.status === 'waiting' ? 'Menunggu giliran…' : m.status === 'answering' ? (approve ? 'Menunggu persetujuan di Muse.' : 'Sedang menjawab…')
    : m.status === 'failed' ? ERRORS[m.error] ?? detail(m.error) ?? 'Gagal menjawab.' : m.text;
  const kind = !m.account_id ? 'user' : waiting ? 'wait' : m.status === 'failed' ? 'failed' : m.summary ? 'summary' : '';
  return h('div', { className: `msg ${kind}`, textContent: text });
}

function groupMessage(m, approvals) {
  const approve = m.status === 'answering' && approvals.includes(m.account_id);
  const bubble = groupBubble(m, approvals);
  if (!m.account_id) {
    return h('div', { className: 'said' },
      m.to.length ? h('b', { className: 'to', textContent: `untuk ${m.to.map(alias).join(', ')}` }) : null, bubble);
  }
  return h('div', { className: 'said member' }, profile(m.account_id, m.name, approve),
    h('div', {}, h('b', { textContent: m.summary ? `${m.name} · kesimpulan` : m.name }), bubble));
}

function pollGroup() {
  clearTimeout(groupTimer);
  groupRun++;
  if (groupId && groupVisible()) loadGroup(groupRun);
}
async function loadGroup(run) {
  // Tab tersembunyi tidak dipolling; visibilitychange memulai lagi lewat pollGroup.
  if (document.hidden) return;
  let wait = 2000;
  try {
    if (networkTab) {
      // Tanpa kiriman menunggu, transkrip cukup diperiksa tiap 15 detik.
      wait = peerChat.pending ? 4000 : 15000;
      $('group-stop').hidden = true;
      $('group-send').hidden = false;
      $('smart-final').hidden = true;
      $('smart-meter').hidden = true;
      $('edit-group').disabled = false;
      await loadPeerChat(group(), run);
      if (run === groupRun) groupTimer = setTimeout(() => loadGroup(run), wait);
      return;
    }
    const { group: g, running, approvals } = await api('GET', `/groups/${groupId}`);
    if (run !== groupRun) return;
    const local = group();
    if (local && (local.mode !== g.mode || local.name !== g.name ||
        JSON.stringify([local.members, local.roles]) !== JSON.stringify([g.members, g.roles]))) {
      Object.assign(local, { mode: g.mode, name: g.name, members: g.members, roles: g.roles });
      renderGroups();
    }
    $('group-stop').hidden = !running;
    $('group-send').hidden = running;
    $('edit-group').disabled = running;
    $('smart-mode').disabled = running;
    const asked = g.messages.findLastIndex((m) => !m.account_id);
    const latest = g.messages.slice(asked + 1);
    const done = latest.filter((m) => m.status === 'done');
    const final = latest.findLast((m) => m.summary && m.status === 'done');
    $('smart-final').hidden = running || !final;
    $('smart-final').onclick = () => ask({ title: 'Hasil akhir · ' + final.name, ok: 'Tutup',
      body: [h('div', { className: 'msg summary', textContent: final.text })], submit: () => {} });
    const progress = running ? `${done.length}/${latest.length} selesai · ${approvals.length ? 'Menunggu izin' : latest.filter((m) => m.status === 'answering').map((m) => m.name).join(', ') || 'Menunggu giliran'}` : MODES[g.mode][1];
    $('smart-progress').textContent = progress;
    $('smart-meter').hidden = !running;
    $('smart-meter').max = latest.length || 1;
    $('smart-meter').value = done.length;
    $('group-discuss').disabled = running || !g.messages.slice(asked + 1).some((m) => m.status === 'done');
    const key = JSON.stringify([g.mode, g.messages, approvals]);
    if (key !== groupShown) {
      groupHistory = g.messages;
      groupApprovals = approvals;
      const box = $('group-messages');
      const atEnd = !groupShown || box.scrollHeight - box.scrollTop - box.clientHeight < 80;
      groupShown = key;
      box.replaceChildren(...(g.messages.length ? g.messages.map((m) => groupMessage(m, approvals)) : [h('p', { className: 'blank', textContent: MODES[g.mode][1] })]));
      if (atEnd) box.scrollTop = box.scrollHeight;
      updateMemberTranscripts();
    }
    if (g.mode !== 'network') openFirstGroupViews(asked);
  } catch (e) {
    if (run !== groupRun || e.code === 'belum_terhubung') return;
    if (e.code === 'tidak_ditemukan') {
      state.groups = state.groups.filter((g) => g.id !== groupId);
      return renderGroups();
    }
    if (networkTab) {
      peerChat.error = message(e);
      renderPeerMessages();
    } else toast(message(e));
    wait = 10000;
  }
  groupTimer = setTimeout(() => loadGroup(run), wait);
}

$('group-composer').onsubmit = guard(async (e) => {
  e.preventDefault();
  const id = groupId;
  const text = $('group-text').value;
  if ((!text.trim() && !(networkTab && peerChat.files.length)) || $('group-send').disabled || $('group-send').hidden) return;
  if (networkTab) {
    const leader = chatLeader(group());
    const to = receivers(group());
    if (!to.length) return toast('Belum ada penerima. Buka Atur tim untuk memilih.');
    if (to.length > 49) return toast('Sekali kirim maksimal 49 penerima. Kurangi di Atur tim.');
    const chat = peerChat;
    $('group-send').disabled = true;
    const attached = chat.files;
    const files = attached.map(({ name, type, data }) => ({ name, type, data }));
    // Pesan langsung tampil; meneruskannya lewat Muse butuh beberapa detik.
    chat.pending = { text: [text.trim(), ...files.map((f) => '📎 ' + f.name)].filter(Boolean).join('\n'), since: Date.now() - 5000 };
    chat.files = [];
    $('group-text').value = '';
    renderPeerFiles();
    renderPeerMessages();
    try {
      await api('POST', `/accounts/${leader.id}/network/send`, { group_id: id, to, text: text.trim(), files });
      if (chat === peerChat) pollGroup();
    } catch (e2) {
      // Gagal: teks dan lampiran dikembalikan ke kolom tulis.
      chat.pending = null;
      chat.files = attached;
      if (chat === peerChat) {
        if (!$('group-text').value) $('group-text').value = text;
        renderPeerFiles();
        renderPeerMessages();
      }
      throw e2;
    } finally {
      $('group-send').disabled = false;
    }
    return;
  }
  const networkInput = group().mode === 'hybrid' ? $('network-input').value : null;
  if (networkInput !== null && !networkInput.trim()) return $('network-input').focus();
  $('group-send').disabled = true;
  try {
    await api('POST', `/groups/${id}/send`, { text, skill_id: $('group-skill').value || null, to: groupTo, network_input: networkInput });
    if (groupId === id && $('network-input').value === networkInput) $('network-input').value = '';
    if (groupId === id) autoOpenedMembers.clear();
    if (groupId === id && $('group-text').value === text) $('group-text').value = '';
    if (groupId === id) setGroupTo([]);
    pollGroup();
  } finally {
    $('group-send').disabled = false;
  }
});
$('group-discuss').onclick = () => {
  const g = group();
  const muse = g.members.filter((id) => state.accounts.some((a) => a.id === id)).length;
  const rounds = field('Banyaknya putaran', {}, 'select');
  rounds.input.append(...[1, 2, 3].map((n) => h('option', { value: n, textContent: `${n} putaran · ${n * muse} pesan Muse` })));
  ask({
    title: 'Diskusikan jawaban', ok: 'Mulai diskusi',
    body: [h('p', { textContent: 'Anggota bergiliran menanggapi jawaban terakhir. Anda bisa menghentikannya kapan saja.' }), ...rounds.nodes],
    submit: async () => {
      await api('POST', `/groups/${g.id}/discuss`, { rounds: Number(rounds.input.value) });
      pollGroup();
    },
  });
};
$('group-stop').onclick = guard(async () => { await api('POST', `/groups/${groupId}/stop`); pollGroup(); });

function editGroup(g) {
  const people = candidates();
  if (people.length < 2) return toast('Tambahkan minimal dua akun, atau AI lain lewat Pengaturan.');
  const name = field('Nama grup', { required: true, maxLength: 60, value: g?.name ?? '', placeholder: 'Misalnya Tim riset' });
  const mode = field('Cara menjawab', {}, 'select');
  modeOptions(mode.input, true);
  mode.input.value = g?.mode === 'network' ? 'parallel' : g?.mode ?? 'parallel';
  const first = field('Ketua / anggota pertama', {}, 'select');
  first.input.append(...people.map((a) => h('option', { value: a.id, textContent: a.name })));
  first.input.value = g?.members[0] ?? people[0].id;
  const boxes = people.map((a) => h('input', { type: 'checkbox', value: a.id, checked: g ? g.members.includes(a.id) : false }));
  const roles = people.map((a) => h('input', { value: g?.roles?.[a.id] ?? '', maxLength: 80,
    placeholder: 'Peran, misalnya Peneliti', ariaLabel: 'Peran ' + a.name }));
  function refreshMembers() {
    boxes.forEach((box, i) => {
      box.disabled = box.value === first.input.value;
      if (box.disabled) box.checked = true;
      roles[i].hidden = !box.checked;
    });
  }
  first.input.onchange = () => {
    if (!g && !boxes.some((box) => !box.disabled && box.checked)) {
      const previous = boxes.find((box) => box.disabled);
      if (previous && !roles[boxes.indexOf(previous)].value) previous.checked = false;
    }
    refreshMembers();
  };
  for (const box of boxes) box.onchange = refreshMembers;
  refreshMembers();
  ask({
    title: g ? `Atur ${g.name}` : 'Buat grup', ok: 'Simpan',
    body: [...name.nodes, ...mode.nodes,
      ...first.nodes, h('label', { textContent: 'Anggota dan peran' }),
      ...boxes.flatMap((b, i) => [h('label', { className: 'check' }, b, people[i].name), roles[i]]),
      g ? h('div', { className: 'row' },
        h('button', { type: 'button', textContent: 'Ekspor obrolan', onclick: () => { $('dialog').close(); guard(exportGroup)(g); } }),
        h('button', { type: 'button', className: 'danger', textContent: 'Hapus grup', onclick: () => { $('dialog').close(); removeGroup(g); } })) : ''],
    submit: async () => {
      const chosen = boxes.filter((b) => b.checked).map((b) => b.value);
      const body = { name: name.input.value, mode: mode.input.value, members: [...new Set([first.input.value, ...chosen])] };
      body.roles = Object.fromEntries(people.map((a, i) => [a.id, roles[i].value.trim()]).filter(([id, role]) => chosen.includes(id) && role));
      if (body.mode === 'network' && !state.accounts.some((a) => chosen.includes(a.id))) fail('Tambahkan akun Muse ke grup.');
      const saved = g ? await api('PATCH', `/groups/${g.id}`, body) : await api('POST', '/groups', body);
      const entry = { id: saved.id, name: saved.name, mode: saved.mode, members: saved.members, roles: saved.roles };
      state.groups = g ? state.groups.map((x) => (x.id === g.id ? entry : x)) : [...state.groups, entry];
      if (g) { renderGroups(); pollGroup(); } else openGroup(saved.id);
    },
  });
}
function removeGroup(g) {
  ask({
    title: `Hapus ${g.name}?`, ok: 'Hapus grup', danger: true,
    body: [h('p', { textContent: 'Percakapan grup ini dihapus dari laptop. Obrolan sampingannya di Muse tetap ada.' })],
    submit: async () => {
      await api('DELETE', `/groups/${g.id}`);
      state.groups = state.groups.filter((x) => x.id !== g.id);
      renderGroups();
      pollGroup();
    },
  });
}
$('add-group').onclick = () => editGroup(null);
$('edit-group').onclick = () => editGroup(group());

/** Lebar panel grup di samping papan, diingat per perangkat. */
function teamWidth(px) {
  const width = Math.round(Math.min(Math.max(px, 320), innerWidth * .62));
  document.documentElement.style.setProperty('--team', width + 'px');
  localStorage.setItem('panel-tim', width);
}
if (localStorage.getItem('panel-tim')) teamWidth(Number(localStorage.getItem('panel-tim')));
const grip = $('team-resize');
grip.onpointerdown = (e) => { e.preventDefault(); grip.setPointerCapture(e.pointerId); grip.classList.add('dragging'); };
grip.onpointermove = (e) => { if (grip.hasPointerCapture(e.pointerId)) teamWidth(innerWidth - e.clientX); };
grip.onlostpointercapture = () => grip.classList.remove('dragging');
grip.onkeydown = (e) => {
  const step = { ArrowLeft: 32, ArrowRight: -32 }[e.key];
  if (!step) return;
  e.preventDefault();
  teamWidth(document.querySelector('[data-view=grup]').offsetWidth + step);
};

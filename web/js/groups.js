// --- Grup ---

const MODES = {
  leader: ['Team Leader', 'Ketua membagi tugas, lalu menyusun hasil akhir dari pekerjaan anggota.'],
  network: ['Muse Network', 'Pilih kontak di laptop dan tinjau draf sebelum mengirim.'],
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
let mapKey = '';
let peerTarget = null;
let alternateDraft = '';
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
  const network = g && networkTab;
  $('smart-mode').value = g?.mode ?? 'parallel';
  if (g?.mode === 'network' && !network) $('smart-mode').value = 'parallel';
  $('network-input').hidden = network || g?.mode !== 'hybrid';
  $('group-skill').hidden = network || !state.skills.length;
  $('group-meta').textContent = !g ? '' : network ? 'Tinjau di Muse' : `${museCalls(g)} pesan Muse tiap kirim`;
  $('group-text').placeholder = network ? 'Tugas untuk kontak Muse' : g?.mode === 'hybrid' ? 'Pesan untuk seluruh grup' : 'Tulis pesan, @ untuk memilih';
  $('peer-target').hidden = !network;
  $('peer-label').textContent = peerTarget ? alias(peerTarget.id) + ' → ' + peerTarget.name : 'Pilih kartu kontak untuk membuat draf.';
  $('peer-open').hidden = !peerTarget;
  $('group-send').title = $('group-send').ariaLabel = network ? 'Salin draf' : 'Kirim';
  $('group-send').replaceChildren(network ? 'Salin draf' : icon('send'));
  $('group-send').classList.toggle('pick-peer', network);
  renderMemberGrid(g);
  showGroupLayout();
  $('groups').hidden = Boolean(g);
  $('add-group').hidden = Boolean(g);
  $('group-prompts').hidden = !g || !state.prompts.length;
  for (const id of ['all-groups', 'edit-group', 'group-discuss', 'group-network', 'group-layout', 'group-composer']) $(id).hidden = !g;
  $('group-workspace').hidden = !g || !state.local;
  $('group-network').hidden = !g || !state.local || !state.accounts.some((a) => g.members.includes(a.id));
  $('group-workspace').ariaPressed = String(!network);
  $('group-network').ariaPressed = String(Boolean(network));
  $('group-layout').hidden = !g || network;
  $('smart-mode').hidden = Boolean(network);
  $('smart-progress').textContent = network ? 'Cek koneksi → Pilih kontak → Salin draf → Buka di Muse untuk mengirim.' : g ? MODES[g.mode][1] : '';
  $('group-discuss').hidden = !g || network;
  if (!g) {
    $('group-meta').textContent = state.groups.length ? state.groups.length + ' grup · Pilih tim untuk melanjutkan' : 'Satukan akun Muse dan AI lain dalam satu tim.';
    $('groups').replaceChildren(...(state.groups.length ? state.groups.map(groupCard) : [
      h('li', { className: 'team-empty' }, icon('group'), h('b', { textContent: 'Bentuk tim pertamamu' }),
        h('p', { textContent: 'Pilih 2–6 anggota, tentukan ketua, lalu bagi peran. Coba Serentak untuk membandingkan ide atau Team Leader untuk membagi tugas.' })),
    ]));
  }
}

function groupCard(team) {
  const [label, description] = MODES[team.mode];
  const rows = team.members.map((id, index) => {
    const name = alias(id);
    const face = avatar({ id, alias: name });
    face.querySelector('i').remove();
    return h('span', { className: 'team-person' }, face,
      h('span', { className: 'team-person-name', title: name }, name),
      h('span', { className: 'meta', textContent: [!index && 'Ketua', team.roles?.[id]].filter(Boolean).join(' · ') }));
  });
  return h('li', {}, h('button', { type: 'button', onclick: () => openGroup(team.id) },
    h('span', { className: 'team-mode' }, icon('group'), label,
      h('span', { className: 'meta', textContent: rows.length + ' anggota' })),
    h('b', { textContent: team.name }), h('span', { className: 'meta', textContent: description }),
    h('span', { className: 'team-roster' }, ...rows)));
}

function switchGroupTab(network) {
  if (networkTab === network) return;
  [alternateDraft, $('group-text').value] = [$('group-text').value, alternateDraft];
  networkTab = network;
  if (network) closeGroupViews();
  renderGroups();
  pollGroup();
}
$('group-network').onclick = () => switchGroupTab(true);
$('group-workspace').onclick = guard(async () => {
  const g = group();
  if (g.mode === 'network') {
    await api('PATCH', '/groups/' + g.id, { name: g.name, members: g.members, mode: 'parallel' });
    if (group()?.id !== g.id) return;
    group().mode = 'parallel';
  }
  switchGroupTab(false);
});
$('peer-open').onclick = guard(async () => {
  if (networkTab && peerTarget) await api('POST', '/accounts/' + peerTarget.id + '/network/peers', { contact: peerTarget.name });
});

function showConnections(g, data) {
  const accounts = g.members.map((id) => state.accounts.find((a) => a.id === id)).filter(Boolean);
  const key = JSON.stringify(accounts.map((a) => [a.id, a.alias, data[a.id], g.roles?.[a.id]]));
  if (key === mapKey) return;
  mapKey = key;
  const map = $('connection-map');
  if (peerTarget && (!g.members.includes(peerTarget.id) || !data[peerTarget.id]?.names?.includes(peerTarget.name))) {
    peerTarget = null;
    renderGroups();
  }
  const rows = accounts.map((a) => {
    const entry = data[a.id];
    const names = entry?.names ?? [];
    const check = h('button', { type: 'button', textContent: 'Cek koneksi', ariaLabel: 'Cek koneksi ' + a.alias,
      onclick: guard(async () => {
        check.disabled = true;
        check.textContent = 'Memeriksa…';
        try {
          await api('POST', '/accounts/' + a.id + '/network/peers', { background: true });
          toast('Membaca kontak di latar belakang. Peta akan diperbarui otomatis.');
        } finally { check.disabled = false; check.textContent = 'Cek koneksi'; }
      }) });
    const card = h('div', { className: 'map-source' },
      h('div', { className: 'row' }, avatar(a), h('strong', { textContent: a.alias })),
      h('span', { className: 'meta', textContent: [g.roles?.[a.id], entry?.current?.status || 'Belum diperiksa'].filter(Boolean).join(' · ') }),
      h('div', { className: 'row' }, check, h('button', { type: 'button', textContent: 'Kelola', onclick: () => openPeers(a.id, g.members) })));
    const contacts = names.map((name) => h('button', { type: 'button', className: 'map-contact',
      ariaPressed: String(peerTarget?.id === a.id && peerTarget.name === name),
      onclick: (event) => {
        peerTarget = { id: a.id, name };
        for (const card of map.querySelectorAll('.map-contact')) card.ariaPressed = String(card === event.currentTarget);
        renderGroups();
        $('group-text').focus();
      } }, h('span', { className: 'map-pulse', ariaHidden: 'true' }), icon('group'), h('span', {}, h('b', { textContent: name }),
      h('small', { textContent: 'Pilih kontak' }))));
    const list = h('div', { className: 'map-targets' }, ...contacts);
    if (!names.length) list.append(h('p', { className: 'meta', textContent: entry?.updated ?
      'Belum ada kontak terbaca. Buka Kelola untuk berbagi undangan.' : 'Cek koneksi untuk membaca daftar kontak di Muse.' }));
    return h('article', { className: 'map-row' }, card, list,
      entry?.updated ? h('small', { textContent: 'Terakhir dibaca ' + new Date(entry.updated).toLocaleString('id-ID') }) : null);
  });
  map.replaceChildren(h('h3', { textContent: 'Peta koneksi' }),
    h('p', { className: 'meta', textContent: 'Garis menunjukkan kontak yang terbaca di Muse. Animasi hanya penanda koneksi.' }), ...rows);
}

function showGroupLayout() {
  const g = group();
  $('connection-map').hidden = !g || !networkTab;
  $('group-members').hidden = !g || networkTab || groupTranscript;
  $('group-messages').hidden = !g || networkTab || !groupTranscript;
  $('group-layout').textContent = groupTranscript ? 'Panel anggota' : 'Percakapan';
}
$('group-layout').onclick = () => {
  groupTranscript = !groupTranscript;
  if (groupTranscript) closeGroupViews();
  showGroupLayout();
  const box = $('group-messages');
  if (groupTranscript) box.scrollTop = box.scrollHeight;
};

function renderMemberGrid(g) {
  const members = (g?.members ?? []).map((id) => {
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
    const history = h('div', { className: 'group-tile-text', tabIndex: 0, ariaLabel: `Percakapan ${name}`, hidden: Boolean(account) });
    const noticeText = h('p', {});
    const noticeAction = h('button', { type: 'button' });
    const note = h('div', { className: 'notice group-tile-note', role: 'status', hidden: true }, noticeText, noticeAction);
    const hint = h('p', { role: 'status', textContent: 'Halaman Muse terbuka saat akun mulai menjawab.' });
    const placeholder = h('div', { className: 'group-muse-placeholder' }, icon('screen'), hint,
      h('button', { type: 'button', textContent: 'Buka Muse', onclick: () => openGroupMember(id) }));
    const area = h('div', { className: 'group-tile-view', hidden: !account }, placeholder);
    const toggle = account ? h('button', {
      type: 'button', textContent: 'Mode teks', ariaLabel: `Mode teks ${name}`, onclick: () => {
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
        h('div', {}, heading, h('p', { className: 'meta', textContent: kind }), progress)), toggle),
      note, history, area);
    const notice = (text, label, action) => {
      note.hidden = !text;
      noticeText.textContent = text ?? '';
      noticeAction.hidden = !action;
      if (action) Object.assign(noticeAction, { textContent: label, onclick: guard(action) });
    };
    const tile = { id, name, history, area, placeholder, hint, toggle, notice, progress, viewer: null, waitingLogin: false, textMode: false };
    progress.onclick = () => {
      closeGroupMember(tile, Boolean(tile.toggle));
      readGroupReply(tile);
      history.focus();
    };
    groupTiles.set(id, tile);
    return element;
  });
  $('group-members').replaceChildren(...tiles);
  updateMemberTranscripts();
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
  tile.viewer = museViewer({ root: tile.area, canvas, keys, status, type }, tile.notice, (_, code) => {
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
  if (networkTab || groupTranscript || asked < 0 || !wide.matches || !groupVisible()) return;
  const active = new Set(groupHistory.slice(asked + 1)
    .filter((m) => m.status === 'answering' || m.status === 'done').map((m) => m.account_id));
  for (const tile of groupTiles.values()) {
    if (!tile.toggle || tile.textMode || !active.has(tile.id) || autoOpenedMembers.has(tile.id)) continue;
    autoOpenedMembers.add(tile.id);
    openGroupMember(tile.id, true);
  }
}

function openGroup(id) {
  closeGroupViews();
  groupId = id;
  networkTab = state.local && group()?.mode === 'network';
  mapKey = '';
  alternateDraft = '';
  peerTarget = null;
  $('connection-map').replaceChildren();
  groupTranscript = false;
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
  pollGroup();
}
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
  let wait = 2000;
  try {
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
    $('group-network').disabled = running;
    $('group-workspace').disabled = running;
    const asked = g.messages.findLastIndex((m) => !m.account_id);
    const latest = g.messages.slice(asked + 1);
    const done = latest.filter((m) => m.status === 'done');
    const final = latest.findLast((m) => m.summary && m.status === 'done');
    $('smart-final').hidden = networkTab || running || !final;
    $('smart-final').onclick = () => ask({ title: 'Hasil akhir · ' + final.name, ok: 'Tutup',
      body: [h('div', { className: 'msg summary', textContent: final.text })], submit: () => {} });
    const progress = running ? `${done.length}/${latest.length} selesai · ${approvals.length ? 'Menunggu izin' : latest.filter((m) => m.status === 'answering').map((m) => m.name).join(', ') || 'Menunggu giliran'}` : MODES[g.mode][1];
    if (!networkTab) $('smart-progress').textContent = progress;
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
    if (networkTab) {
      const data = await api('GET', '/network/peers');
      if (run !== groupRun || !networkTab) return;
      showConnections(g, data);
    } else if (g.mode !== 'network') openFirstGroupViews(asked);
  } catch (e) {
    if (run !== groupRun || e.code === 'belum_terhubung') return;
    if (e.code === 'tidak_ditemukan') {
      state.groups = state.groups.filter((g) => g.id !== groupId);
      return renderGroups();
    }
    toast(message(e));
    wait = 10000;
  }
  groupTimer = setTimeout(() => loadGroup(run), wait);
}

$('group-composer').onsubmit = guard(async (e) => {
  e.preventDefault();
  const id = groupId;
  const text = $('group-text').value;
  if (!text.trim() || $('group-send').disabled || $('group-send').hidden) return;
  if (networkTab) {
    if (!peerTarget) return toast('Pilih kartu kontak terlebih dahulu.');
    await navigator.clipboard.writeText('Koordinasikan tugas berikut dengan Muse milik ' + peerTarget.name +
      ' melalui Muse Network. Minta persetujuan saya sebelum berbagi informasi pribadi.\n\n' + text.trim());
    return toast('Draf disalin. Buka di Muse → Conversation → Ask Muse about this, lalu tempel dan tinjau.');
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

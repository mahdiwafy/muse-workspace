// --- Chat ---

let shown = '';
let shownIds = new Set();
let pollTimer;
let pollRun = 0;

function select(id, connect = true) {
  closeGroupViews();
  if (current) drafts[current] = $('text').value;
  current = id;
  if (id) localStorage.setItem('akun', id); else localStorage.removeItem('akun');
  $('text').value = drafts[id] ?? '';
  shown = '';
  setNotice(null);
  $('composer').classList.toggle('open', Boolean($('text').value));
  $('messages').replaceChildren(h('p', { className: 'blank', textContent: id ? 'Membuka obrolan…' : 'Tambahkan akun untuk mulai mengobrol.' }));
  $('chat-status').textContent = '';
  renderAccounts();
  renderChatHead();
  if (connect) pollSoon();
  else {
    clearTimeout(pollTimer);
    pollRun++;
    closeLive();
    $('canvas').width = 0;
    $('live-status').textContent = 'Menunggu login di laptop…';
  }
}

function renderChatHead() {
  const a = account();
  const f = a?.logged_in && fuel(a.quota);
  document.querySelector('[data-view="chat"]').classList.toggle('no-account', !a);
  $('chat-avatar').replaceChildren(...(a ? [avatar(a)] : []));
  $('chat-name').textContent = a?.alias ?? 'Chat';
  $('chat-sub').textContent = a ? [a.logged_in ? networkName(a) : 'Perlu login',
    f && ('Sisa ' + (f.extra ? 'tambahan ' : 'kuota ') + f.left + '%')].filter(Boolean).join(' · ') : '';
  $('prompts').hidden = !a || !state.prompts.length;
  for (const id of ['network-activity', 'export', 'with-skill', 'main-chat', 'new-chat', 'continue', 'text', 'send', 'skill']) $(id).disabled = !a;
}

function setNotice(text, label, action) {
  $('notice').hidden = !text;
  if (!text) return;
  $('notice').querySelector('p').textContent = text;
  Object.assign($('notice').querySelector('button'), { textContent: label, onclick: guard(action) });
}

function emptyChat() {
  const starters = [
    ['Ringkas teks', 'Ringkas teks berikut menjadi poin utama.\n\n'],
    ['Cari ide', 'Bantu saya mencari ide untuk '],
    ['Susun rencana', 'Susun rencana langkah demi langkah untuk '],
  ];
  const a = account();
  return h('div', { className: 'empty-chat' }, a ? face(a, fuel(a.quota)) : null,
    h('h3', { textContent: a ? `Mau mulai apa dengan ${a.alias}?` : 'Mulai obrolan' }),
    h('div', { className: 'row' }, ...starters.map(([textContent, text]) =>
      h('button', { type: 'button', textContent, onclick: () => insert($('text'), text) }))));
}

function renderChat(chat) {
  const status = $('chat-status');
  if (!chat.working) status.replaceChildren();
  else if (status.dataset.account !== current || !status.hasChildNodes()) {
    const id = current;
    status.dataset.account = id;
    status.replaceChildren(dots(), 'Muse sedang bekerja ', h('button', { type: 'button', textContent: 'Hentikan', onclick: guard(() => stopReply(id)) }));
  }
  if (chat.pending_approval) setNotice('Muse menunggu persetujuan Anda.', 'Buka di laptop', () => login(current));
  else setNotice(null);
  const key = JSON.stringify(chat.messages);
  if (key === shown) return;
  const box = $('messages');
  const atEnd = !shown || box.scrollHeight - box.scrollTop - box.clientHeight < 80;
  const fresh = (m) => shown && !shownIds.has(m.id);
  const nodes = (chat.messages.length
    ? chat.messages.map((m) => h('div', { className: `msg ${m.role === 'user' ? 'user' : ''}${fresh(m) ? ' new' : ''}`, textContent: m.text }))
    : [emptyChat()]);
  shownIds = new Set(chat.messages.map((m) => m.id));
  shown = key;
  box.replaceChildren(...nodes);
  if (atEnd) box.scrollTop = box.scrollHeight;
}

function pollSoon() {
  clearTimeout(pollTimer);
  pollRun++;
  closeLive();
  if (mode === 'asli') openLive(); else poll(pollRun);
}
async function poll(run) {
  if (!current || !chatVisible()) return;
  const id = current;
  let wait = 2000;
  try {
    const chat = await api('GET', `/accounts/${id}/chat`);
    if (run !== pollRun) return;
    renderChat(chat);
  } catch (e) {
    if (run !== pollRun || e.code === 'belum_terhubung') return;
    wait = 10000;
    if (!shown) $('messages').replaceChildren(h('p', { className: 'blank', textContent: 'Obrolan belum bisa ditampilkan.' }));
    const needsLogin = e.code === 'perlu_login';
    setNotice(message(e), needsLogin ? 'Login di laptop' : 'Coba lagi', needsLogin ? () => login(id) : async () => pollSoon());
  }
  pollTimer = setTimeout(() => poll(run), wait);
}

$('composer').onsubmit = guard(async (e) => {
  e.preventDefault();
  const id = current;
  const text = $('text').value;
  if (!text.trim() || $('send').disabled) return;
  $('send').disabled = true;
  $('send').setAttribute('aria-busy', 'true');
  try {
    await api('POST', `/accounts/${id}/chat`, { text, skill_id: $('skill').value || null });
    // Draf dihapus hanya setelah terkirim, dan hanya bila tidak diubah lagi.
    if (current === id && $('text').value === text) $('text').value = '';
    if (drafts[id] === text) drafts[id] = '';
    if (current === id && mode === 'teks') pollSoon();
    if (current === id) $('composer').classList.remove('open');
  } finally {
    $('send').removeAttribute('aria-busy');
    $('send').disabled = !account();
  }
});
for (const [box, form] of [['text', 'composer'], ['group-text', 'group-composer']]) {
  $(box).onkeydown = (e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && matchMedia('(pointer: fine)').matches) {
      e.preventDefault();
      $(form).requestSubmit();
    }
  };
}
for (const name of ['main-chat', 'new-chat']) {
  $(name).onclick = guard(async () => {
    const id = current;
    $(name).disabled = true;
    try {
      await api('POST', `/accounts/${id}/${name}`);
      if (current === id) select(id);
    } finally {
      $(name).disabled = !account();
    }
  });
}
$('continue').onclick = guard(async () => {
  $('continue').disabled = true;
  try {
    const { account_id, draft } = await api('POST', `/accounts/${current}/continue`);
    select(account_id);
    const old = $('text').value.trim();
    $('text').value = old ? `${draft}\n\n${old}` : draft;
    $('composer').classList.add('open');
    $('text').focus();
    toast(`Pindah ke ${account().alias}. Periksa drafnya, lalu tekan Kirim.`);
  } finally {
    $('continue').disabled = !account();
  }
});

$('export').onclick = guard(() => exportAccount(account()));

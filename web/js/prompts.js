// --- Prompt cepat ---

/** Menaruh prompt di kotak pesan. Pengirimannya selalu oleh pengguna. */
function insert(box, text) {
  box.value = box.value.trim() ? `${box.value.trimEnd()}\n${text}` : text;
  box.focus();
}
const usePrompt = guard(async (p) => {
  if (mode === 'teks' || $('composer').classList.contains('open')) return insert($('text'), p.text);
  await api('POST', `/accounts/${current}/fill`, { text: p.text });
  $('keys').focus({ preventScroll: true });
});

function renderPrompts() {
  const chips = (use) => state.prompts.map((p) => h('button', { type: 'button', textContent: p.name, title: p.text.slice(0, 200), onclick: () => use(p) }));
  $('prompts').replaceChildren(...chips(usePrompt));
  $('group-prompts').replaceChildren(...chips((p) => insert($('group-text'), p.text)));
  $('prompt-list').replaceChildren(...(state.prompts.length ? state.prompts.map((p) => h('li', {},
    h('div', {}, h('b', { textContent: p.name }), h('p', { textContent: p.text.length > 160 ? `${p.text.slice(0, 160)}…` : p.text })),
    h('button', { textContent: 'Ubah', onclick: () => editPrompt(p) }),
    h('button', { className: 'danger', textContent: 'Hapus', onclick: () => removePrompt(p) })))
    : [h('li', { className: 'blank', textContent: 'Belum ada prompt. Prompt adalah pesan siap pakai yang muncul sebagai tombol di obrolan.' })]));
  renderChatHead();
  renderGroups();
}
function editPrompt(p, imported) {
  const name = field('Nama tombol', { required: true, maxLength: 40, value: (p ?? imported)?.name ?? '' });
  const text = field('Isi pesan', { required: true, value: (p ?? imported)?.text ?? '' }, 'textarea');
  ask({
    title: imported ? 'Impor prompt dari berkas' : p ? 'Ubah prompt' : 'Buat prompt',
    ok: 'Simpan', body: [...name.nodes, ...text.nodes],
    submit: async () => {
      const body = { name: name.input.value, text: text.input.value };
      const saved = p ? await api('PUT', `/prompts/${p.id}`, body) : await api('POST', '/prompts', body);
      state.prompts = p ? state.prompts.map((x) => (x.id === p.id ? saved : x)) : [...state.prompts, saved];
      renderPrompts();
    },
  });
}
function removePrompt(p) {
  ask({
    title: `Hapus ${p.name}?`, ok: 'Hapus prompt', danger: true, body: [h('p', { textContent: 'Prompt ini dihapus dari semua perangkat.' })],
    submit: async () => {
      await api('DELETE', `/prompts/${p.id}`);
      state.prompts = state.prompts.filter((x) => x.id !== p.id);
      renderPrompts();
    },
  });
}
$('add-prompt').onclick = () => editPrompt(null);
const promptFile = $('prompt-file');
$('import-prompt').onclick = $('premium-import-prompt').onclick = () => promptFile.click();
promptFile.onchange = guard(async () => {
  const [file] = promptFile.files;
  promptFile.value = '';
  if (!file) return;
  if (!/\.(md|txt)$/i.test(file.name)) fail('Pilih berkas .md atau .txt.');
  if (file.size > 256 * 1024) fail('Ukuran berkas prompt maksimal 256 KB.');
  let text;
  try {
    text = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
  } catch (_) {
    fail('Berkas tidak bisa dibaca. Pilih berkas .md atau .txt berformat UTF-8.');
  }
  if (!text.trim()) fail('Berkas prompt kosong.');
  const firstLine = text.trimStart().split(/\r\n?|\n/, 1)[0];
  const heading = /^#{1,6}[ \t]+(.+)$/.exec(firstLine)?.[1].replace(/[ \t]+#+[ \t]*$/, '').trim();
  const title = heading || file.name.replace(/\.(md|txt)$/i, '').trim() || 'Prompt baru';
  const name = title.slice(0, 40).replace(/[\uD800-\uDBFF]$/, '').trimEnd();
  editPrompt(null, { name, text });
});

/** Ketik `/` di awal pesan untuk memilih prompt atau skill, atau `@` untuk memilih dari `people`. */
function slashMenu(box, form, skillSelect, people) {
  const list = h('ul', { className: 'slash', id: `${box.id}-slash`, role: 'listbox', hidden: true });
  form.append(list);
  box.setAttribute('aria-controls', list.id);
  let items = [];
  let at = 0;
  const close = () => { list.hidden = true; items = []; };
  const mention = () => people && /(?:^|\s)@([^\s@]*)$/.exec(box.value.slice(0, box.selectionStart));
  const choose = (item) => {
    close();
    if (item.pick) {
      const end = box.selectionStart;
      box.setRangeText('', end - mention()[1].length - 1, end, 'end');
      item.pick();
    } else if (item.skill) { skillSelect.value = item.skill; box.value = ''; } else box.value = item.text;
    box.focus();
  };
  const draw = () => list.replaceChildren(...items.map((item, i) => {
    const row = h('li', { role: 'option', ariaSelected: String(i === at), onpointerdown: (e) => { e.preventDefault(); choose(item); } },
      h('b', { textContent: `${item.pick ? '@' : '/'}${item.name}` }), h('span', { className: 'meta', textContent: item.pick ? 'anggota' : item.skill ? 'skill' : 'prompt' }));
    if (i === at) requestAnimationFrame(() => row.scrollIntoView({ block: 'nearest' }));
    return row;
  }));
  box.addEventListener('input', () => {
    const typed = /^\/([^\n]*)$/.exec(box.value);
    const named = mention();
    if (!typed && !named) return close();
    const word = (named ?? typed)[1].toLowerCase();
    items = (named ? people() : [...state.prompts, ...(skillSelect.hidden ? [] : state.skills).map((s) => ({ name: s.name, skill: s.id }))]).filter((x) => x.name.toLowerCase().includes(word));
    at = 0;
    list.hidden = !items.length;
    draw();
  });
  box.addEventListener('blur', close);
  // Ditangkap lebih dulu, agar Enter memilih dan tidak mengirim pesan.
  form.addEventListener('keydown', (e) => {
    if (list.hidden || e.isComposing) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') at = (at + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
    else if (e.key === 'Escape') close();
    else if (e.key === 'Enter' || e.key === 'Tab') choose(items[at]);
    else return;
    e.preventDefault();
    e.stopPropagation();
    if (!list.hidden) draw();
  }, true);
}
slashMenu($('text'), $('composer'), $('skill'));
slashMenu($('group-text'), $('group-composer'), $('group-skill'), () => (networkTab || ['network', 'hybrid'].includes(group()?.mode) ? [] : group()?.members ?? []).filter((id) => !groupTo.includes(id))
  .map((id) => ({ name: alias(id), pick: () => setGroupTo([...groupTo, id]) })));

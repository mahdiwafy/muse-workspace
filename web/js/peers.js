// Nama koneksi berasal dari Muse. Dua profil bisa memakai nama tampilan yang sama.
function openPeers(id, members = null, contact = null) {
  const accounts = state.accounts.filter((a) => !members || members.includes(a.id));
  if (!accounts.length) return toast('Pilih grup yang memiliki akun Muse.');
  const source = field('Akun Muse', {}, 'select');
  for (const a of accounts) source.input.add(new Option(a.alias, a.id));
  source.input.value = accounts.some((a) => a.id === id) ? id : accounts[0].id;
  const panel = h('div', { className: 'peer-summary' });
  const action = (textContent, onclick) => h('button', { type: 'button', textContent, onclick: guard(onclick) });
  const selected = () => accounts.find((a) => a.id === source.input.value);
  const show = async (a, options = {}) => {
    await api('POST', `/accounts/${a.id}/network/peers`, options);
    toast('Pilih kontak untuk membuka percakapan atau mengatur izin di Muse.');
  };
  const invite = action('Buka undangan', () => {
    $('dialog').close();
    openMuseInvite(selected());
  });
  const share = action('Salin atau bagikan', async () => {
    await show(selected(), { share: true });
    toast('Pilih Copy link, Instagram, atau WhatsApp di Muse. Tautan hanya berlaku sekali.');
  });
  const task = field('Tugas untuk kontak Muse Network', { rows: 3, value: members ? $('group-text').value : '' }, 'textarea');
  const section = (textContent) => h('h3', { textContent });
  const line = (textContent) => h('p', { textContent });
  let data = {};
  function render() {
    const a = selected();
    const entry = data[a.id];
    const heading = entry?.current;
    panel.replaceChildren(section('Permintaan dan izin'));
    const pending = accounts.filter((item) => data[item.id]?.current?.pending || data[item.id]?.current?.fresh);
    for (const item of pending) panel.append(action('Tinjau · ' + item.alias, () => show(item)));
    if (!pending.length) panel.append(line('Belum ada permintaan terdeteksi.'));
    panel.append(section('Peta koneksi'), line(heading ? [heading.status, heading.name].filter(Boolean).join(' · ') : 'Buka Muse Network untuk membaca koneksi.'));
    const names = [...(entry?.names ?? [])];
    if (a.id === id && contact) names.sort((x, y) => Number(y === contact) - Number(x === contact));
    for (const name of names) {
      const row = h('div', { className: 'row' }, h('strong', { textContent: a.alias }), '↔', h('span', { textContent: name }));
      row.append(action('Izin dan percakapan', () => show(a, { contact: name })));
      if (members) row.append(action('Siapkan kolaborasi', async () => {
        const goal = task.input.value.trim();
        if (!goal) return task.input.focus();
        await navigator.clipboard.writeText(`Koordinasikan tugas berikut dengan Muse milik ${name} melalui Muse Network. Minta persetujuan saya sebelum berbagi informasi pribadi.\n\n${goal}`);
        await show(a, { contact: name });
        toast('Draf disalin. Pilih Conversation → Ask Muse about this. Tempel dan tinjau draf sebelum mengirim.');
      }));
      panel.append(row);
    }
    if (entry?.updated) panel.append(line('Terakhir dibaca ' + new Date(entry.updated).toLocaleString('id-ID')));
    panel.append(section('Aktivitas Muse'));
    for (const event of entry?.activity ?? []) panel.append(line(event));
    if (!entry?.activity?.length) panel.append(line('Belum ada aktivitas yang terbaca.'));
    if (entry?.history?.length) {
      const history = h('details', {}, h('summary', { textContent: 'Riwayat sesi' }));
      for (const event of entry.history) history.append(line([new Date(event.time).toLocaleTimeString('id-ID'), event.status, event.name].filter(Boolean).join(' · ')));
      panel.append(history);
    }
  }
  const refresh = guard(async () => {
    data = await api('GET', '/network/peers');
    render();
  });
  source.input.onchange = render;
  ask({
    title: members ? 'Kolaborasi Muse Network' : 'Muse Network', ok: 'Buka di Muse',
    body: [...source.nodes, h('div', { className: 'row' }, share, invite, action('Perbarui', refresh)),
      line('Untuk menghubungkan dua akun, salin tautan dari akun pertama. Pilih akun kedua lalu buka undangan.'),
      ...(members ? [...task.nodes, line('Siapkan kolaborasi menyalin draf. Pilih Conversation → Ask Muse about this untuk meninjau dan mengirimnya.')] : []), panel],
    submit: () => show(selected()),
  });
  render();
  refresh();
}

$('network-activity').onclick = () => state.local ? openPeers(current) : openLiveNetwork();

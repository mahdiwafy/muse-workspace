// --- Skills ---

function renderSkills() {
  $('scan-skills').hidden = !state.local;
  for (const select of [$('skill'), $('group-skill')]) {
    const chosen = select.value;
    select.replaceChildren(h('option', { value: '', textContent: 'Tanpa skill' }), ...state.skills.map((s) => h('option', { value: s.id, textContent: s.name })));
    if (state.skills.some((s) => s.id === chosen)) select.value = chosen;
    select.hidden = !state.skills.length || (select.id === 'group-skill' && (networkTab || group()?.mode === 'network'));
  }
  $('skills').replaceChildren(...(state.skills.length ? state.skills.map((s) => h('li', {},
    h('div', {}, h('b', { textContent: s.name }), h('p', { textContent: s.description })),
    h('a', { className: 'button', href: `/api/skills/${s.id}/markdown`, download: 'SKILL.md', textContent: 'Ekspor' }),
    h('button', { textContent: 'Ubah', onclick: () => editSkill(s) }),
    h('button', { className: 'danger', textContent: 'Hapus', onclick: () => removeSkill(s) })))
    : [h('li', { className: 'blank', textContent: 'Belum ada skill. Skill adalah instruksi yang disisipkan di depan pesan, dan bisa dipakai di semua akun.' })]));
}

function editSkill(s) {
  const name = field('Nama', { required: true, maxLength: 100, value: s?.name ?? '' });
  const description = field('Deskripsi', { maxLength: 2000, value: s?.description ?? '' });
  const content = field('Instruksi', { required: true, maxLength: 40000, value: s?.content ?? '' }, 'textarea');
  ask({
    title: s ? 'Ubah skill' : 'Buat skill', ok: 'Simpan', body: [...name.nodes, ...description.nodes, ...content.nodes],
    submit: async () => {
      const body = { name: name.input.value, description: description.input.value, content: content.input.value };
      const saved = s ? await api('PUT', `/skills/${s.id}`, body) : await api('POST', '/skills', body);
      state.skills = s ? state.skills.map((x) => (x.id === s.id ? saved : x)) : [...state.skills, saved];
      renderSkills();
    },
  });
}
function removeSkill(s) {
  ask({
    title: `Hapus ${s.name}?`, ok: 'Hapus skill', danger: true, body: [h('p', { textContent: 'Skill ini dihapus dari semua perangkat.' })],
    submit: async () => {
      await api('DELETE', `/skills/${s.id}`);
      state.skills = state.skills.filter((x) => x.id !== s.id);
      renderSkills();
    },
  });
}
$('add-skill').onclick = () => editSkill(null);
$('import-skill').onclick = () => $('skill-file').click();
$('scan-skills').onclick = () => {
  const path = field('Folder di laptop', { value: '~\\.claude\\skills' });
  ask({
    title: 'Pindai folder skill', ok: 'Pindai', body: [...path.nodes, h('p', { className: 'meta', textContent: 'Mencari SKILL.md sampai empat tingkat subfolder.' })],
    submit: async () => {
      const { skills } = await api('POST', '/skills/scan', { path: path.input.value });
      const fresh = skills.filter((s, i) => !s.too_long && !state.skills.some((x) => x.name === s.name) && skills.findIndex((x) => x.name === s.name) === i);
      if (!fresh.length) fail(skills.length ? 'Semua skill di folder itu sudah ada.' : 'Tidak ada SKILL.md yang sah di folder itu.');
      setTimeout(() => pickSkills(fresh));
    },
  });
};
function pickSkills(found) {
  const boxes = found.map(() => h('input', { type: 'checkbox' }));
  ask({
    title: `${found.length} skill baru ditemukan`, ok: 'Impor yang dipilih',
    body: [h('p', { className: 'meta', textContent: 'Hanya isi SKILL.md yang diimpor, tanpa file pendukungnya.' }),
      h('div', { className: 'pick' }, ...found.map((s, i) => h('label', { className: 'check', title: s.description }, boxes[i], s.name)))],
    submit: async () => {
      const chosen = found.filter((_, i) => boxes[i].checked);
      if (!chosen.length) fail('Pilih minimal satu skill.');
      for (const s of chosen) state.skills.push(await api('POST', '/skills', { markdown: s.markdown }));
      renderSkills();
      toast(`${chosen.length} skill diimpor.`);
    },
  });
}
$('skill-file').onchange = async (e) => {
  const failed = [];
  for (const file of e.target.files) {
    try { state.skills.push(await api('POST', '/skills', { markdown: await file.text() })); } catch (err) { failed.push(`${file.name}: ${message(err)}`); }
  }
  e.target.value = '';
  renderSkills();
  toast(failed.join(' ') || 'Skill sudah diimpor.');
};

// --- Tugas terjadwal ---

const WEEKDAYS = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];

/** "Tomorrow 13.15" yang dibaca pada `readAt` menjadi { day: tengah malam harinya, time: '13.15' }. */
function taskDay(next, readAt) {
  const found = /^(today|hari ini|tomorrow|besok|sun|mon|tue|wed|thu|fri|sat)\w*,?\s+(?:at\s+)?(.+)$/i.exec(next);
  if (!found) return { day: null, time: next };
  const word = found[1].toLowerCase();
  const day = new Date(readAt);
  day.setHours(0, 0, 0, 0);
  const weekday = WEEKDAYS.indexOf(word);
  const ahead = weekday >= 0 ? (weekday - day.getDay() + 7) % 7 || 7 : word === 'tomorrow' || word === 'besok' ? 1 : 0;
  day.setDate(day.getDate() + ahead);
  return { day: day.getTime(), time: found[2] };
}

/** Semua akun digabung: Hari ini, Besok, tanggal berikutnya, lalu yang tanpa hari dan yang dijeda. */
function taskGroups(accounts, now) {
  const today = new Date(now).setHours(0, 0, 0, 0);
  const rows = accounts.flatMap((a) => (a.tasks?.items ?? []).map((t) => {
    const { day, time } = taskDay(t.next, a.tasks.updated_at_ms);
    const order = t.paused ? Infinity : day ?? Number.MAX_SAFE_INTEGER;
    const diff = day === null ? null : Math.round((day - today) / 864e5);
    const label = t.paused ? 'Dijeda' : diff === null ? 'Lainnya' : diff < 0 ? 'Sudah lewat' : diff === 0 ? 'Hari ini' : diff === 1 ? 'Besok'
      : new Date(day).toLocaleDateString('id-ID', { weekday: 'long', day: 'numeric', month: 'long' });
    return { a, t, time, order, label };
  }));
  rows.sort((x, y) => (x.order > y.order) - (x.order < y.order) || x.time.localeCompare(y.time, 'id', { numeric: true }));
  const groups = new Map();
  for (const row of rows) groups.set(row.label, [...(groups.get(row.label) ?? []), row]);
  return [...groups];
}

function renderTasks() {
  const total = state.accounts.reduce((n, a) => n + (a.tasks?.items.filter((t) => !t.paused).length ?? 0), 0);
  $('task-count').hidden = !total;
  $('task-count').textContent = total;
  $('open-tasks').title = total ? `Tugas terjadwal · ${total} aktif` : 'Tugas terjadwal';
  const list = state.accounts.filter((a) => a.logged_in || a.tasks);
  const groups = taskGroups(list, Date.now()).flatMap(([label, rows]) => [
    h('h3', { textContent: label }),
    h('ul', {}, ...rows.map(({ a, t, time }) => h('li', {},
      time && !t.paused ? h('span', { className: 'task-time', textContent: time }) : null, avatar(a),
      h('div', {}, h('b', { textContent: t.title }), h('p', { textContent: [a.alias, t.paused ? '' : t.repeat].filter(Boolean).join(', ') })),
      h('button', { textContent: 'Buka', ariaLabel: `Buka akun ${a.alias}`, onclick: () => { select(a.id, false); go('chat'); } })))),
  ]);
  const notes = list.map((a) => h('p', { className: 'meta', textContent: `${a.alias}: ${readingTasks.has(a.id) ? 'membaca…' : taskErrors[a.id]
    ?? (a.tasks ? `${a.tasks.items.length ? '' : 'tidak ada tugas, '}dibaca ${ago(a.tasks.updated_at_ms)}` : 'belum dibaca')}` }));
  $('tasks').replaceChildren(...(list.length ? [...groups, h('div', { className: 'task-notes' }, ...notes)] : [h('p', { className: 'blank', textContent: 'Belum ada akun yang login.' })]));
  $('refresh-tasks').disabled = readingTasks.size > 0 || !list.length;
}
const readingTasks = new Set();
const taskErrors = {};
async function refreshTasks(accounts) {
  if (readingTasks.size) return;
  for (const a of accounts) readingTasks.add(a.id);
  for (const a of accounts) {
    renderTasks();
    delete taskErrors[a.id];
    try {
      put(await api('POST', `/accounts/${a.id}/tasks`));
    } catch (e) {
      taskErrors[a.id] = `${message(e)}${a.tasks ? ` Daftar ini dari ${ago(a.tasks.updated_at_ms)}.` : ''}`;
    }
    readingTasks.delete(a.id);
  }
  renderTasks();
}
$('refresh-tasks').onclick = () => refreshTasks(state.accounts.filter((a) => a.logged_in));
$('open-tasks').onclick = () => {
  go('tugas');
  refreshTasks(state.accounts.filter((a) => a.logged_in && Date.now() - (a.tasks?.updated_at_ms ?? 0) > STALE_MS));
};

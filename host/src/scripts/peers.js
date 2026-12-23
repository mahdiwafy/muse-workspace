// Hanya ringkas bagian Muse Network yang sedang ditampilkan. Abaikan teks percakapan.
(() => {
  const empty = JSON.stringify(null);
  if (location.origin !== 'https://muse.ai' || document.querySelector('input[type="password"],[data-testid="native-auth-access-pane"]')) return empty;
  const clean = (s) => (s || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  const label = (e) => clean(e.getAttribute('aria-label') || e.innerText || e.textContent);
  const visible = (e) => e.getClientRects().length && !e.closest('[role="log"],[data-message-item],[aria-hidden="true"],[contenteditable="true"]');
  const buttons = [...document.querySelectorAll('button,[role="button"],[role="tab"]')].filter(visible);
  const has = (pattern) => buttons.some((e) => pattern.test(label(e)));
  const network = /^(muse network|jaringan muse)/i;
  const headings = [...document.querySelectorAll('h1,h2,h3,h4,[role="heading"],[role="region"],section[aria-label]')].filter(visible);
  const title = (e) => clean(e.getAttribute('aria-label') || document.getElementById(e.getAttribute('aria-labelledby'))?.textContent || label(e));
  const section = (pattern, action = null) => {
    const h = headings.find((e) => pattern.test(title(e)));
    if (!h) return [];
    let root = h;
    while (root && root !== document.body && !root.querySelector('ul,ol,[role="list"]')) root = root.parentElement;
    if (!root || root === document.body) return [];
    const list = root.querySelector('ul,ol,[role="list"]');
    // Avatar tanpa foto menampilkan inisial di baris tersendiri; namanya ada di baris terakhir.
    const contact = (e) => clean(e.getAttribute('aria-label') || (e.innerText || '').trim().split('\n').pop() || e.textContent);
    const rows = [...list.querySelectorAll('li,[role="listitem"]')].filter(visible)
      .map((row) => row.querySelector('button,[role="button"]') || row);
    if (action) {
      const connect = /^(connect|hubungkan|terhubung|sambungkan)$/i;
      const matches = rows.filter((row) => row.matches('button,[role="button"]') &&
        (action.share ? connect.test(label(row)) : !connect.test(label(row)) && contact(row) === action.name));
      if (matches.length === 1) {
        matches[0].click();
        return true;
      }
      return false;
    }
    return rows.map(pattern === connections ? contact : label)
      .filter((s) => s && !/https?:\/\//i.test(s)).slice(0, 60);
  };
  const page = headings.some((e) => network.test(title(e)));
  const invite = location.pathname === '/peer/accept';
  const pending = has(/^(accept|terima)$/i) && has(/^(decline|tolak)$/i);
  const waiting = has(/^(remove request|hapus permintaan|batalkan permintaan)$/i);
  const fresh = has(/^(muse network|jaringan muse),? (new activity|aktivitas baru)$/i);
  const summary = (status, extra = {}) => JSON.stringify({ status, pending: false, fresh, ...extra });
  const connections = /^(your connections|koneksi anda|koneksi kamu|koneksi saya)$/i;
  const action = __PEER_ACTION__;
  if (action && !pending) {
    if (action.share) {
      if (has(/^(share a link to connect|bagikan tautan untuk terhubung|copy link|salin tautan)$/i)) return summary('selected');
    }
    if (section(connections, action) === true) return summary('selected');
    return summary('waiting');
  }
  if (invite || page || has(network)) {
    const prompt = headings.map(title).find((s) => /^(connect with|connection with|hubungkan dengan|koneksi dengan) /i.test(s));
    const name = prompt?.replace(/^(connect with|connection with|hubungkan dengan|koneksi dengan) /i, '').slice(0, 80);
    if ((invite || prompt || page) && pending) return summary('Perlu persetujuan', { pending, name });
    if ((invite || prompt) && waiting) return summary('Menunggu konfirmasi', { name });
    if (headings.some((e) => connections.test(title(e)))) {
      const names = section(connections).filter((s) => !/^(connect|hubungkan|terhubung|sambungkan)$/i.test(s)).map((s) => s.slice(0, 80));
      const activity = section(/^(activity|aktivitas)$/i).map((s) => s.slice(0, 200));
      return summary(names.length ? 'Terhubung' : 'Daftar koneksi terbuka', { names, activity });
    }
    if (has(/^(share a link to connect|bagikan tautan untuk terhubung)$/i)) return summary('Belum terhubung', { names: [], activity: [] });
    if (has(/^(add permission|tambahkan izin)$/i) && has(/^(conversation|percakapan)$/i)) return summary('Detail koneksi');
    if (fresh) return summary('Aktivitas baru');
  }
  return empty;
})()

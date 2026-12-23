// Menyambungkan dua akun lewat Muse Network tanpa jendela Muse. __STEP__ berisi langkahnya:
// link (ambil tautan undangan), read (baca izin yang diminta), accept (tekan Terima atas pilihan pemilik),
// pending (cari penerima yang menunggu konfirmasi ketua), confirm (tekan Confirm atas pilihan pemilik).
(() => {
  const step = __STEP__;
  const out = (status, extra = {}) => JSON.stringify({ status, ...extra });
  if (location.origin !== 'https://muse.ai') return out('waiting');
  if (document.querySelector('input[type="password"],[data-testid="native-auth-access-pane"]')) return out('unavailable');
  const clean = (s) => (s || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  const label = (e) => clean(e.getAttribute('aria-label') || e.innerText || e.textContent);
  const visible = (e) => e.getClientRects().length && !e.closest('[role="log"],[data-message-item],[aria-hidden="true"],[contenteditable="true"]');
  const buttons = [...document.querySelectorAll('button,[role="button"]')].filter(visible);
  const find = (pattern) => buttons.find((e) => pattern.test(label(e)));
  // Bila macet, host mencatat halaman dan tombol yang terlihat untuk diperbaiki.
  const wait = () => out('waiting', { path: location.pathname, buttons: buttons.map((e) => label(e).slice(0, 40)).slice(0, 40) });

  if (step.do === 'pending' || step.do === 'confirm') {
    if (location.pathname !== '/connections' || !find(/^(connect|hubungkan|sambungkan)$/i)) return wait();
    // Label tombolnya memuat nama penerima: "Confirm Budi".
    const confirm = /^(confirm|konfirmasi) (.+)$/i;
    const waiting = buttons.map((button) => ({ button, name: (confirm.exec(label(button))?.[2] || '').slice(0, 80) }))
      .filter((found) => found.name);
    if (step.do === 'confirm') {
      const found = waiting.find((w) => w.name === step.name);
      if (!found) return wait();
      found.button.click();
      return out('ok');
    }
    if (waiting.length) return out('ok', { name: waiting[0].name });
    // Daftar aktivitas menyusul setelah tombol Connect tampil.
    window.__museSeen ??= Date.now();
    return Date.now() - window.__museSeen > (step.wait ? 15000 : 8000) ? out('ok', { name: null }) : wait();
  }

  if (step.do === 'link') {
    if (location.pathname !== '/connections') return wait();
    // Jendela tersembunyi tidak boleh menulis papan klip, jadi tautannya ditangkap di sini.
    if (!window.__museHooked) {
      window.__museHooked = true;
      navigator.clipboard.writeText = async (text) => { window.__museLink = String(text); };
    }
    const link = [window.__museLink, ...[...document.querySelectorAll('input,textarea')].map((e) => e.value)]
      .map((s) => /https:\/\/muse\.ai\/peer\/accept#[\w.-]+/.exec(s || '')?.[0]).find(Boolean);
    if (link) return out('ok', { link });
    // Copy link boleh diulang: tautannya kadang belum siap saat tombol sudah tampil.
    // Tombol pembuka dialog ditekan sekali saja agar tidak buka-tutup.
    const copy = find(/^(copy link|salin tautan)$/i);
    const next = copy || find(/^(share a link to connect|bagikan tautan untuk terhubung)$/i) || find(/^(connect|hubungkan|sambungkan)$/i);
    if (next && (!next.dataset.museClicked || (copy && Date.now() - next.dataset.museClicked > 2000))) {
      next.dataset.museClicked = Date.now();
      next.click();
    }
    return wait();
  }

  // Undangan ke akun yang sudah terhubung dialihkan ke halaman pemberitahuan.
  const already = /^(you.re already connected with|(anda|kamu) sudah terhubung dengan) (.+)$/i;
  const known = step.do === 'read' && document.body.innerText.split('\n').map((line) => already.exec(clean(line))).find(Boolean);
  if (known) return out('ok', { connected: true, name: known[3].slice(0, 80) });
  // Muse mengalihkan undangan ke /connections, jadi halamannya dikenali dari tombol dan judulnya.
  const accept = find(/^(accept|terima)$/i);
  if (!accept || !find(/^(decline|tolak)$/i)) return wait();
  const prefix = /^(connect with|connection with|hubungkan dengan|koneksi dengan) /i;
  const heading = [...document.querySelectorAll('h1,h2,h3,h4,[role="heading"]')].filter(visible)
    .find((e) => prefix.test(clean(e.textContent)));
  if (!heading) return wait();
  const name = clean(heading.textContent).replace(prefix, '').slice(0, 80);
  if (step.do === 'accept') {
    if (name !== step.name) return wait();
    accept.click();
    return out('ok');
  }
  let root = accept.parentElement;
  while (root && !root.contains(heading)) root = root.parentElement;
  const labels = buttons.map(label);
  const detail = (root || document.body).innerText.split('\n').map(clean)
    .filter((line) => line && !labels.includes(line)).join('\n').slice(0, 600);
  return out('ok', { name, detail });
})()

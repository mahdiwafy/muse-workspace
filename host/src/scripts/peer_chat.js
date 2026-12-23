// Membuka percakapan satu kontak di Muse Network lalu membaca transkripnya.
// Dipanggil berulang: tiap panggilan maju satu langkah sampai statusnya "ok". Tidak mengirim apa pun.
// Bila __FILE__ diisi, yang diambil adalah isi satu lampiran, bukan transkripnya.
(() => {
  const result = (status, extra = {}) => JSON.stringify({ status, ...extra });
  if (location.origin !== 'https://muse.ai' ||
      document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')) return result('unavailable');
  const contact = __CONTACT__;
  const wanted = __FILE__;
  const shot = (img, max) => {
    try {
      const k = Math.min(1, max / Math.max(img.naturalWidth, img.naturalHeight));
      const canvas = Object.assign(document.createElement('canvas'),
        { width: Math.round(img.naturalWidth * k), height: Math.round(img.naturalHeight * k) });
      canvas.getContext('2d').drawImage(img, 0, 0, canvas.width, canvas.height);
      return canvas.toDataURL('image/webp', 0.8);
    } catch { return ''; }
  };
  const cards = (entry) => [...entry.querySelectorAll('[data-testid^="hatch-chat-file-card-"]')];
  const cardName = (card) => card.querySelector('[title]')?.getAttribute('title') || '';
  const photos = (entry) => [...entry.querySelectorAll('img[alt]')].filter((img) => img.alt &&
    !img.closest('[data-testid^="hatch-chat-file-card-"],[data-testid="trusted-network-conversation-avatar"]'));
  // Isi lampiran dibaca tidak serentak, jadi hasilnya disimpan untuk panggilan berikutnya.
  const download = (entry) => {
    const key = JSON.stringify(wanted);
    let job = window.__museFile;
    if (job?.key !== key) {
      job = window.__museFile = { key };
      const pause = (ms) => new Promise((done) => setTimeout(done, ms));
      const read = async (url) => {
        const blob = await (await fetch(url)).blob();
        if (blob.size > 15 * 1024 * 1024) { job.error = 'terlalu_besar'; return; }
        const reader = new FileReader();
        reader.onload = () => { job.data = reader.result; };
        reader.readAsDataURL(blob);
      };
      // Lampiran tanpa kartu adalah gambar yang sudah termuat di halaman.
      const viaMenu = async (card) => {
        const original = HTMLAnchorElement.prototype.click;
        let link = '';
        // Muse mengunduh lewat tautan blob sementara; isinya diambil di sini, bukan disimpan browser.
        HTMLAnchorElement.prototype.click = function () {
          if (!this.href.startsWith('blob:')) return original.call(this);
          link = this.href;
          read(link).catch(() => { job.error = 'gagal'; });
        };
        try {
          const more = card.querySelector('[data-testid="hatch-sandbox-file-card-options"]');
          for (let i = 0; i < 40 && !link; i++) {
            const item = [...document.querySelectorAll('[role="menuitem"]')]
              .find((m) => /^(download|unduh)/i.test(clean(m.innerText)));
            if (item) item.click();
            else if (i % 8 === 0) {
              for (const type of ['pointerdown', 'pointerup']) {
                more?.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, pointerType: 'mouse' }));
              }
              more?.click();
            }
            await pause(250);
          }
          if (!link) job.error = 'gagal';
        } finally {
          HTMLAnchorElement.prototype.click = original;
        }
      };
      const card = cards(entry).find((c) => cardName(c) === wanted.name);
      const photo = photos(entry).find((img) => img.alt === wanted.name);
      if (card) viaMenu(card).catch(() => { job.error = 'gagal'; });
      else if (photo) read(photo.src).catch(() => { job.error = 'gagal'; });
      else job.error = 'tidak_ada';
    }
    if (!job.data && !job.error) return result('waiting');
    window.__museFile = undefined;
    return result('ok', job.error ? { error: job.error } : { file: { name: wanted.name, data: job.data } });
  };
  const clean = (s) => (s || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  const dialog = document.querySelector('[data-slot="dialog-surface"]');
  if (dialog) {
    const name = clean(dialog.querySelector('[data-slot="dialog-title"]')?.textContent);
    if (name !== contact) {
      dialog.querySelector('[data-slot="dialog-close"]')?.click();
      return result('waiting');
    }
    const log = dialog.querySelector('[data-testid="trusted-network-conversation-log"]');
    if (!log) {
      const tab = dialog.querySelector('[data-testid="connections-person-conversation-tab"]');
      if (tab && tab.getAttribute('aria-pressed') !== 'true') tab.click();
      else if (dialog.querySelector('[data-testid="connections-conversation"]')) return result('ok', { messages: [], avatars: {} });
      return result('waiting');
    }
    if (wanted) {
      const entry = [...log.querySelectorAll('[data-transcript-entry]')]
        .find((e) => e.dataset.transcriptEntry === wanted.message);
      return entry ? download(entry) : result('ok', { error: 'tidak_ada' });
    }
    const avatars = {};
    const messages = [...log.querySelectorAll('li')].flatMap((li) => {
      const sender = li.querySelector('p span[title]')?.getAttribute('title') || '';
      const time = li.querySelector('time')?.getAttribute('datetime') || '';
      const mine = /\((your muse|muse (anda|kamu|saya))\)/i.test(clean(sender));
      return [...li.querySelectorAll('[data-transcript-entry]')].map((entry) => {
        const key = mine ? '' : contact;
        const face = entry.querySelector('[data-testid="trusted-network-conversation-avatar"] img');
        if (!avatars[key] && face?.naturalWidth) avatars[key] = shot(face, 96);
        const files = [
          ...cards(entry).map((card) => {
            const thumb = card.querySelector('img');
            return { name: cardName(card), thumb: thumb?.naturalWidth ? shot(thumb, 320) : '' };
          }),
          ...photos(entry).map((img) => ({ name: img.alt, thumb: img.naturalWidth ? shot(img, 320) : '' })),
        ].filter((f) => f.name);
        const names = new Set(files.map((f) => f.name));
        const text = (entry.querySelector('[dir="auto"]')?.innerText || '')
          .split('\n').filter((line) => !names.has(line.trim())).join('\n').trim().slice(0, 4000);
        return { id: entry.dataset.transcriptEntry, from: key, mine, time, text, files };
      });
    }).filter((m) => m.text || m.files.length);
    return result('ok', { messages: messages.slice(-60), avatars });
  }
  const controls = [...document.querySelectorAll('button,[role="button"],[role="tab"]')]
    .filter((e) => e.getClientRects().length && !e.closest('[role="log"],[data-message-item],[aria-hidden="true"]'));
  const label = (e) => clean(e.getAttribute('aria-label') || e.innerText);
  const onPage = [...document.querySelectorAll('h1,h2')].some((h) => /^(muse network|jaringan muse)$/i.test(clean(h.textContent)));
  if (onPage) {
    // Avatar tanpa foto menambah baris inisial di atas nama.
    controls.find((e) => label(e) === contact || clean((e.innerText || '').trim().split('\n').pop()) === contact)?.click();
    return result('waiting');
  }
  controls.find((e) => /^(muse network|jaringan muse)(,? (new activity|aktivitas baru))?$/i.test(label(e)))?.click();
  return result('waiting');
})()

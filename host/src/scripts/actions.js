// Tombol yang sedang ditawarkan Muse di obrolan utama: kartu persetujuan dan saran balasan.
// __CLICK__ berisi tombol yang dipilih pemilik; tanpa itu skrip hanya membaca.
(() => {
  if (location.origin !== 'https://muse.ai') return JSON.stringify({ ok: false, error: 'bukan halaman Muse' });
  const click = __CLICK__;
  const clean = (s) => (s || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  const lines = (s) => s.split('\n').map(clean).filter(Boolean);
  const approvals = [...document.querySelectorAll('[data-testid="hatch-inline-approval-card"]')].map((card) => {
    const buttons = [...card.querySelectorAll('button')]
      .filter((b) => clean(b.innerText) && !/details|rincian|detail/i.test(b.innerText));
    const labels = buttons.map((b) => clean(b.innerText));
    const text = lines(card.innerText).filter((line) => !labels.includes(line) && !/^(hide|show) details$/i.test(line));
    return { title: text[0] || '', detail: text.slice(1).join(' · ').slice(0, 300), buttons };
  });
  const last = [...document.querySelectorAll('[role="log"] [data-message-item]')].at(-1);
  const replies = last?.dataset.messageRole === 'user' ? [] :
    [...(last?.querySelectorAll('[data-hatch-assistant-message-body] button') ?? [])]
      .filter((b) => clean(b.innerText) && !b.getAttribute('aria-label') && !b.dataset.testid && !b.querySelector('img,svg'));
  if (click?.stop) {
    const stop = [...document.querySelectorAll('[data-testid="hatch-composer-stop-button"]')].find((b) => b.getClientRects().length);
    stop?.click();
    return JSON.stringify(stop ? { ok: true } : { ok: false, error: 'Muse sudah tidak menulis' });
  }
  if (click) {
    const pool = click.title ? approvals.find((a) => a.title === click.title)?.buttons ?? [] : replies;
    const button = pool.find((b) => clean(b.innerText) === click.label);
    button?.click();
    return JSON.stringify(button ? { ok: true } : { ok: false, error: 'tombol sudah tidak ada' });
  }
  return JSON.stringify({
    ok: true,
    approvals: approvals.map((a) => ({ title: a.title, detail: a.detail, buttons: a.buttons.map((b) => clean(b.innerText)) })),
    replies: replies.map((b) => clean(b.innerText).slice(0, 200)).slice(0, 6),
  });
})()

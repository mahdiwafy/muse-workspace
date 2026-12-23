// Obrolan yang sedang terbuka: utama atau sampingan, beserta judulnya.
// Fail-closed: bila baris obrolan utama tidak ada di DOM (panel tertutup), panel dibuka dulu;
// selama belum diketahui, isMain dilaporkan true agar pengiriman grup ditolak, bukan salah tempat.
(() => {
  const find = (id) => document.querySelector(`[data-testid="${id}"]`);
  if (document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')) {
    return JSON.stringify({ ok: false, known: false, isMain: true, title: '' });
  }
  const clean = (s) => (s || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  const main = find('hatch-thread-row');
  if (!main) {
    const trigger = find('hatch-chat-switcher-trigger');
    if (trigger && Date.now() - (window.__mwPanelAt ?? 0) > 2500) {
      trigger.click();
      window.__mwPanelAt = Date.now();
    }
    return JSON.stringify({ ok: false, known: false, isMain: true, title: '' });
  }
  const isMain = main.getAttribute('aria-current') === 'page';
  const current = document.querySelector('[aria-current="page"]');
  const title = isMain ? '' : clean((current?.textContent || '').split('\n')[0]);
  return JSON.stringify({ ok: true, known: true, isMain, title });
})()

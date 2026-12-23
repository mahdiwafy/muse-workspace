// Hanya membaca halaman yang sedang terbuka, untuk panel akun di papan.
(() => {
  if (location.origin !== 'https://muse.ai') return JSON.stringify({ ok: false });
  const clean = (s) => (s || '').replace(/[⁦-⁩]/g, '').replace(/\s+/g, ' ').trim();
  const approvals = [...document.querySelectorAll('[data-testid="hatch-inline-approval-card"]')].map((card) => {
    const buttons = [...card.querySelectorAll('button')].map((b) => clean(b.innerText))
      .filter((t) => t && !/details|rincian|detail/i.test(t));
    const title = card.innerText.split('\n').map(clean).find((line) => line && !buttons.includes(line)) || '';
    return { title, buttons: buttons.slice(0, 2) };
  });
  const items = [...document.querySelectorAll('[role="log"] [data-message-item]')];
  const reply = items.filter((m) => m.dataset.messageRole !== 'user').at(-1);
  const body = reply?.querySelector('[data-hatch-assistant-message-body]') ?? reply;
  const visible = (el) => el.getClientRects().length > 0;
  return JSON.stringify({
    ok: true,
    approvals: approvals.slice(0, 1),
    last: clean(body?.innerText).slice(0, 160),
    working: [...document.querySelectorAll('[data-testid="hatch-composer-stop-button"]')].some(visible) ||
      Boolean(items.at(-1)?.querySelector('[aria-busy="true"]')),
  });
})()

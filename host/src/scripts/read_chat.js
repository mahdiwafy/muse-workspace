(() => {
  const visible = (e) => e.getBoundingClientRect().width > 0 && e.checkVisibility();
  const log = document.querySelector('[role="log"]');
  const loginPane = document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]');
  if (loginPane) return JSON.stringify({ ok: false, loggedIn: false });
  if (!log) {
    // Akun baru bisa sudah menampilkan kotak pesan sebelum punya riwayat.
    const editor = [...document.querySelectorAll('textarea, [contenteditable="true"]')]
      .some((e) => visible(e) && !e.disabled && !e.readOnly && !e.closest('[data-testid="hatch-side-chats-panel-content"]'));
    const emptyStart = editor && !document.querySelector('[data-message-item]') &&
      Boolean(document.querySelector('[data-testid="hatch-chat-switcher-trigger"], [data-testid="hatch-chat-compose"]'));
    return JSON.stringify({ ok: false, emptyStart, error: 'area chat tidak ditemukan' });
  }

  const textOf = (root) => {
    let out = '';
    let last = null;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    for (let n; (n = walker.nextNode());) {
      if (n.nodeType === Node.ELEMENT_NODE) {
        if (n.tagName === 'BR' && out) out += '\n';
        continue;
      }
      const p = n.parentElement;
      if (!n.nodeValue.trim() || p.closest('button, script, style, svg, [data-copy-exclude], [aria-hidden="true"]')) continue;
      const block = p.closest('pre, p, li, tr, h1, h2, h3, h4, h5, h6, blockquote, div');
      if (last && block !== last) out += '\n';
      out += n.nodeValue;
      last = block;
    }
    // Label untuk pembaca layar pada pesan yang berada di luar layar.
    return out.trim().replace(/^(assistant|user) message:\s*/i, '');
  };

  // Saat mengekspor, pesan tanpa teks tetap dicatat agar tidak hilang tanpa jejak.
  const whole = __LIMIT__ > 1000;
  const messages = [];
  // Potong dulu sebelum mengekstrak teks: obrolan panjang tidak perlu dibaca seluruhnya.
  const items = [...log.querySelectorAll('[data-message-item]')];
  for (const e of whole ? items : items.slice(-__LIMIT__)) {
    const text = textOf(e) || (e.querySelector('[data-hatch-thread-media], img') ? '[Gambar]' : whole ? '[Lampiran]' : '');
    if (text) messages.push({ id: e.dataset.messageId ?? '', role: e.dataset.messageRole === 'user' ? 'user' : 'assistant', text });
  }
  const button = (label) => [...document.querySelectorAll('button')].some((b) => visible(b) && label.test((b.getAttribute('aria-label') ?? b.textContent).trim()));
  return JSON.stringify({
    ok: true,
    // Tombol berhenti di tempat lain milik tugas latar belakang, bukan balasan yang sedang ditulis.
    working: Boolean([...document.querySelectorAll('[data-testid="hatch-composer-stop-button"]')].some(visible) ||
      [...log.querySelectorAll('[data-message-item]')].at(-1)?.querySelector('[aria-busy="true"]')),
    pendingApproval: button(/^(allow|approve|izinkan|setujui)\b/i) ||
      Boolean(document.querySelector('[data-testid="hatch-inline-approval-card"]')),
    messages: messages.slice(-__LIMIT__),
  });
})()

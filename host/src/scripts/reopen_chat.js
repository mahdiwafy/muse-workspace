// Membuka ulang obrolan sampingan lama lewat pencarian panel, agar satu grup memakai satu obrolan.
// __QUERY__ potongan pesan penanda atau judul persis, __INDEX__ baris hasil keberapa yang diklik
// (-1 = bersihkan pencarian), __EXACT__ true berarti hanya baris berjudul persis __QUERY__.
(() => {
  const query = __QUERY__;
  const index = __INDEX__;
  const exact = __EXACT__;
  const find = (id) => document.querySelector(`[data-testid="${id}"]`);
  if (document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')) {
    return JSON.stringify({ ok: false, state: 'login' });
  }
  const panel = find('hatch-side-chats-panel-content');
  const loading = Boolean(find('hatch-side-chats-panel-loading') || find('hatch-side-chats-list-skeleton'));
  if (!panel) {
    const trigger = find('hatch-chat-switcher-trigger');
    if (trigger && Date.now() - (window.__mwPanelAt ?? 0) > 2500) {
      trigger.click();
      window.__mwPanelAt = Date.now();
    }
    return JSON.stringify({ ok: false, state: 'opening', loading });
  }
  if (loading) return JSON.stringify({ ok: false, state: 'loading' });
  const search = find('hatch-chat-search-field');
  const input = search?.matches('input') ? search : search?.querySelector('input');
  const setValue = (value) => {
    if (!input) return;
    const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
    setter.call(input, value);
    input.dispatchEvent(new InputEvent('input', { bubbles: true }));
    input.dispatchEvent(new Event('change', { bubbles: true }));
  };
  if (index < 0) {
    setValue('');
    return JSON.stringify({ ok: true, state: 'cleared' });
  }
  if (input && input.value !== query) {
    setValue(query);
    return JSON.stringify({ ok: false, state: 'searching' });
  }
  const clean = (t) => (t || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  const rows = [...panel.querySelectorAll('button, [role="button"], a')].filter((b) => {
    if (b.disabled || b.closest('[data-testid="hatch-chat-search-field"]')) return false;
    const text = b.textContent.trim();
    if (!text) return false;
    if (/^(new side chat|obrolan sampingan baru|main chat|obrolan utama)$/i.test(text)) return false;
    if (b.dataset.testid === 'hatch-thread-row' || b.dataset.testid === 'hatch-chat-compose') return false;
    if (exact && clean(text.split('\n')[0]) !== clean(query)) return false;
    return b.getBoundingClientRect().width > 0;
  });
  if (!rows.length) return JSON.stringify({ ok: false, state: 'none' });
  if (index >= rows.length) return JSON.stringify({ ok: false, state: 'exhausted', rows: rows.length });
  rows[index].click();
  return JSON.stringify({ ok: true, state: 'clicked', rows: rows.length });
})()

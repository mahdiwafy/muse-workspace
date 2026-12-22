// Hanya buka navigasi Muse. Keputusan izin tetap di tangan pengguna.
(() => {
  const result = (status) => JSON.stringify({ status });
  if (location.origin !== 'https://muse.ai' ||
      document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')) return result('unavailable');
  const visible = (node) => node.getClientRects().length && node.checkVisibility?.() !== false &&
    !node.closest('[role="log"], [data-message-item], [contenteditable="true"], [aria-hidden="true"]');
  const label = (node) => (node.getAttribute('aria-label') || node.title || node.textContent || '').trim().replace(/\s+/g, ' ');
  const network = /^(?:network activity|aktivitas jaringan)(?: muse)?(?:\s*\(\d+\))?$/i;
  const find = (selector, pattern) => [...document.querySelectorAll(selector)]
    .find((node) => visible(node) && pattern.test(label(node)));
  const heading = find('h1,h2,h3,h4,[role="heading"]', network);
  const controls = 'button:not(:disabled),[role="button"],[role="tab"],[role="menuitem"],a[href^="/"]:not([href^="//"])';
  const target = find(controls, network);
  if (heading && !heading.closest(controls) && !heading.querySelector(controls)) {
    heading.scrollIntoView({ block: 'center' });
    return result('open');
  }
  if (target) {
    target.scrollIntoView({ block: 'center' });
    if (target.getAttribute('aria-disabled') === 'true') return result('waiting');
    if (target.getAttribute('aria-expanded') !== 'true' && target.getAttribute('aria-selected') !== 'true') target.click();
    return result('selected');
  }
  if (!__OPEN_PANEL__) return result('waiting');
  const panel = document.querySelector('[data-testid="hatch-status-panel-sliding-surface"]');
  if (panel && visible(panel)) return result('waiting');
  const handle = find('[data-testid="hatch-status-panel-open-drag-handle"]', /.*/) ||
    find(controls, /^(?:activity|aktivitas)$/i);
  if (!handle) return result('waiting');
  if (handle.dataset.testid === 'hatch-status-panel-open-drag-handle') {
    const rect = handle.getBoundingClientRect();
    const options = { bubbles: true, pointerId: 1, isPrimary: true, clientX: rect.left + 4, clientY: rect.top + 20 };
    for (const type of ['pointerdown', 'pointerup']) handle.dispatchEvent(new PointerEvent(type, options));
  }
  handle.click();
  return result('waiting');
})()

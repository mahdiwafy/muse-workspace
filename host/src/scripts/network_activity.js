// Navigasi dan berbagi tetap memakai kontrol resmi Muse.
(() => {
  const result = (status) => JSON.stringify({ status });
  if (location.origin !== 'https://muse.ai' ||
      document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')) return result('unavailable');
  const visible = (node) => node.getClientRects().length && node.checkVisibility?.() !== false &&
    !node.closest('[role="log"], [data-message-item], [contenteditable="true"], [aria-hidden="true"]');
  const label = (node) => (node.getAttribute('aria-label') || node.title || node.textContent || '').trim().replace(/\s+/g, ' ');
  const find = (selector, pattern) => [...document.querySelectorAll(selector)].find((node) => visible(node) && pattern.test(label(node)));
  const controls = 'button:not(:disabled),[role="button"],[role="tab"],[role="menuitem"]';
  if (location.pathname === '/peer/accept' && find(controls, /^(accept|terima|remove request|hapus permintaan)$/i)) return result('open');
  const network = /^(?:muse network|jaringan muse)(?:,? (?:new activity|aktivitas baru))?$/i;
  const heading = find('h1,h2,h3,h4,[role="heading"]', network);
  if (heading && !heading.closest(controls)) return result('open');
  const target = find(controls, network);
  if (target) {
    if (target.getAttribute('aria-disabled') === 'true') return result('waiting');
    if (target.getAttribute('aria-selected') !== 'true' && target.getAttribute('aria-current') !== 'page') target.click();
    return result('selected');
  }
  if (__OPEN_PANEL__) {
    const menu = find(controls, /^(?:open sidebar|open navigation|open menu|buka bilah sisi|buka navigasi|buka menu)$/i);
    if (menu) menu.click();
  }
  return result('waiting');
})()

// Jendela tersembunyi tidak menjalankan requestAnimationFrame, jadi dipakai timer.
(() => {
  if (window.__mwBackground) return;
  window.__mwBackground = true;
  const raf = window.requestAnimationFrame.bind(window);
  const cancel = window.cancelAnimationFrame.bind(window);
  const timers = new Map();
  let next = -1;
  window.requestAnimationFrame = (cb) => {
    if (document.visibilityState !== 'hidden') return raf(cb);
    const id = next--;
    const delay = Date.now() < (window.__mwFastUntil || 0) ? 250 : 1000;
    timers.set(id, setTimeout(() => { timers.delete(id); cb(performance.now()); }, delay));
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    if (!timers.has(id)) return cancel(id);
    clearTimeout(timers.get(id));
    timers.delete(id);
  };
})();

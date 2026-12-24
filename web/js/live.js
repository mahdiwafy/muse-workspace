// --- Tampilan asli: halaman Muse disiarkan dari laptop ---

let mode = localStorage.getItem('tampilan') === 'teks' ? 'teks' : 'asli';

function setMode(next) {
  mode = next;
  localStorage.setItem('tampilan', mode);
  document.querySelector('.chat').dataset.mode = mode;
  const label = mode === 'asli' ? 'Mode teks' : 'Tampilan asli';
  $('mode').replaceChildren(icon(mode === 'asli' ? 'text' : 'screen'), h('span', { textContent: label }));
  $('mode').ariaLabel = $('mode').title = label;
  $('embedded-mode').textContent = mode === 'asli' ? 'Teks' : 'Asli';
  tellLayout();
  shown = '';
  $('chat-status').textContent = '';
  setNotice(null);
  if (chatVisible()) pollSoon();
}
$('mode').onclick = () => setMode(mode === 'asli' ? 'teks' : 'asli');
$('embedded-mode').onclick = () => setMode(mode === 'asli' ? 'teks' : 'asli');
$('with-skill').onclick = () => { if ($('composer').classList.toggle('open')) $('text').focus(); };

function museViewer({ root, canvas, keys, status, type, dprCap }, notice, onEnd) {
  let connection = null;
  let request = null;
  let reconnectTimer;
  let resizeTimer;

  function close() {
    if (request && !request.groupId) $('network-activity').removeAttribute('aria-busy');
    request = null;
    clearTimeout(reconnectTimer);
    const ws = connection?.ws;
    connection = null;
    ws?.close();
    touch = null;
    moveQueued = null;
    lastClick = { time: 0, x: 0, y: 0, count: 0 };
    keys.value = MARK;
  }

  const tell = (input) => { if (connection?.ws.readyState === WebSocket.OPEN) connection.ws.send(JSON.stringify(input)); };
  function tellSize() {
    const { clientWidth: w, clientHeight: h } = root;
    if (!connection || !w || !h) return;
    Object.assign(connection, { w, h });
    tell({ t: 'size', w, h, dpr: Math.min(devicePixelRatio, dprCap ?? devicePixelRatio) });
  }

  function connect(selection) {
    const { id, groupId, visible } = selection;
    if (request !== selection || !visible()) return;
    const query = groupId ? `?group=${encodeURIComponent(groupId)}` : '';
    const ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/accounts/${encodeURIComponent(id)}/view${query}`);
    ws.binaryType = 'blob';
    const me = { ws, frame: 0, w: 0, h: 0 };
    connection = me;
    canvas.width = 0;
    status.textContent = 'Membuka Muse…';
    ws.onopen = tellSize;
    ws.onmessage = async ({ data }) => {
      if (connection !== me) return;
      if (typeof data === 'string') {
        const note = JSON.parse(data);
        if (note.networkActivity !== undefined) {
          $('network-activity').removeAttribute('aria-busy');
          if (!note.networkActivity) toast('Buka Muse Network dari menu navigasi Muse.');
        }
        if (note.popup) toast('Muse membuka jendela baru di laptop. Selesaikan di sana.');
        if (note.clipboard) {
          navigator.clipboard?.writeText(note.clipboard)
            .then(() => toast('Teks tersalin ke clipboard perangkat ini.'))
            .catch(() => toast('Teks disalin di Muse, tetapi clipboard perangkat ini menolak.'));
        }
        if (note.editing !== undefined && matchMedia('(pointer: coarse)').matches) {
          if (note.editing) keys.focus();
          else if (document.activeElement === keys) keys.blur();
        }
        if (note.link) {
          const url = URL.canParse(note.link) ? new URL(note.link) : null;
          if (url?.protocol === 'https:') notice(`Tautan ke ${url.hostname}`, 'Buka tautan', () => {
            open(url.href, '_blank', 'noopener');
            notice(null);
          });
        }
        if (!note.end || note.end === 'putus') return;
        close();
        if (note.end === 'belum_terhubung') return screen('kode');
        status.textContent = 'Muse belum bisa ditampilkan.';
        return onEnd(id, note.end);
      }
      const order = ++me.frame;
      const image = await createImageBitmap(data).catch(() => null);
      if (!image) return;
      if (connection === me && order === me.frame) {
        if (canvas.width !== image.width || canvas.height !== image.height) Object.assign(canvas, { width: image.width, height: image.height });
        canvas.getContext('2d').drawImage(image, 0, 0);
        if (selection.activity) {
          selection.activity = false;
          tell({ t: 'networkactivity' });
        }
        status.textContent = '';
      }
      image.close();
    };
    ws.onclose = () => {
      if (connection !== me) return;
      if (!groupId) $('network-activity').removeAttribute('aria-busy');
      connection = null;
      status.textContent = 'Sambungan terputus. Menyambung lagi…';
      reconnectTimer = setTimeout(async () => {
        if (request !== selection || !visible()) return;
        try { await api('GET', '/state'); } catch (e) { if (e.code === 'belum_terhubung') return; }
        connect(selection);
      }, 3000);
    };
  }

  const observer = new ResizeObserver(() => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(tellSize, 150);
  });
  observer.observe(root);

  // Penunjuk: tetikus diteruskan apa adanya; sentuhan menjadi ketukan atau guliran.
  const at = (e) => {
    const box = canvas.getBoundingClientRect();
    return { x: ((e.clientX - box.left) / box.width) * (connection?.w ?? 0), y: ((e.clientY - box.top) / box.height) * (connection?.h ?? 0) };
  };
  const mouse = (kind, p, held, clicks = 1) => tell({ t: 'mouse', kind, x: p.x, y: p.y, held, clicks });
  let touch = null;
  let lastClick = { time: 0, x: 0, y: 0, count: 0 };
  let moveQueued = null;

  canvas.addEventListener('pointerdown', (e) => {
    if (!e.isPrimary || e.button !== 0) return;
    e.preventDefault();
    flushKeys();
    canvas.setPointerCapture(e.pointerId);
    const p = at(e);
    if (e.pointerType === 'touch') { touch = { ...p, start: p, moved: false }; return; }
    keys.focus({ preventScroll: true });
    const again = e.timeStamp - lastClick.time < 400 && Math.hypot(p.x - lastClick.x, p.y - lastClick.y) < 5;
    lastClick = { time: e.timeStamp, ...p, count: again ? lastClick.count + 1 : 1 };
    mouse('down', p, true, lastClick.count);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!e.isPrimary) return;
    const p = at(e);
    if (e.pointerType === 'touch') {
      if (!touch) return;
      touch.moved ||= Math.hypot(p.x - touch.start.x, p.y - touch.start.y) > 8;
      if (!touch.moved) return;
      tell({ t: 'wheel', ...touch.start, dx: touch.x - p.x, dy: touch.y - p.y });
      Object.assign(touch, p);
      return;
    }
    if (!moveQueued) {
      const owner = connection;
      requestAnimationFrame(() => {
        if (connection === owner && moveQueued) mouse('move', moveQueued.p, moveQueued.held);
        moveQueued = null;
      });
    }
    moveQueued = { p, held: (e.buttons & 1) === 1 };
  });
  canvas.addEventListener('pointerup', (e) => {
    if (!e.isPrimary || e.button !== 0) return;
    const p = at(e);
    if (e.pointerType !== 'touch') return mouse('up', p, false, lastClick.count);
    if (touch && !touch.moved) {
      mouse('move', p, false);
      mouse('down', p, true);
      mouse('up', p, false);
    }
    touch = null;
  });
  canvas.addEventListener('pointercancel', () => { touch = null; });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    const unit = e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? root.clientHeight : 1;
    tell({ t: 'wheel', ...at(e), dx: e.deltaX * unit, dy: e.deltaY * unit });
  }, { passive: false });

  // Papan ketik: teks lewat kotak tak terlihat, supaya papan ketik ponsel, emoji, dan tempel ikut berfungsi.
  const MARK = '​';
  const VK = { Backspace: 8, Enter: 13, Escape: 27, PageUp: 33, PageDown: 34, End: 35, Home: 36, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Delete: 46 };
  function press(key, code = key, vk = VK[key], mods = 0) {
    for (const down of [true, false]) tell({ t: 'key', down, key, code, vk, mods });
  }
  function flushKeys() {
    const value = keys.value;
    keys.value = MARK;
    const text = value.replaceAll(MARK, '');
    if (text === '\n') press('Enter');
    else if (text) tell({ t: 'text', text });
    return value;
  }
  keys.value = MARK;
  keys.addEventListener('input', (e) => {
    if (e.isComposing) return;
    // Penanda ikut terhapus berarti pengguna menekan hapus di papan ketik ponsel.
    if (!flushKeys().includes(MARK)) press('Backspace');
  });
  keys.addEventListener('compositionend', flushKeys);
  keys.addEventListener('paste', (e) => {
    const text = e.clipboardData?.getData('text');
    if (text) { e.preventDefault(); flushKeys(); tell({ t: 'text', text }); }
  });
  keys.addEventListener('keydown', (e) => {
    if (e.isComposing) return;
    // Tempel dari clipboard perangkat: baca langsung, jangan andalkan event tempel kotak tersembunyi.
    if ((e.ctrlKey || e.metaKey) && !e.altKey && /^v$/i.test(e.key)) {
      e.preventDefault();
      flushKeys();
      navigator.clipboard?.readText().then((text) => { if (text) tell({ t: 'text', text }); }).catch(() => {});
      return;
    }
    const shortcut = (e.ctrlKey || e.metaKey) && !e.altKey && /^[abcixyz]$/i.test(e.key);
    if (!VK[e.key] && !shortcut) return;
    e.preventDefault();
    flushKeys();
    const mods = (e.altKey ? 1 : 0) | (e.ctrlKey || e.metaKey ? 2 : 0) | (e.shiftKey ? 8 : 0);
    press(e.key, e.code, e.keyCode, mods);
  });
  type.onclick = () => keys.focus();

  return {
    openActivity() {
      if (!request || !request.visible()) return;
      $('network-activity').setAttribute('aria-busy', 'true');
      if (connection?.ws.readyState === WebSocket.OPEN && canvas.width) tell({ t: 'networkactivity' });
      else request.activity = true;
    },
    open(id, groupId, visible) {
      close();
      notice(null);
      request = { id, groupId, visible };
      connect(request);
    },
    close,
    dispose() {
      close();
      clearTimeout(resizeTimer);
      observer.disconnect();
    },
  };
}

const personalMuse = museViewer({
  root: $('live'), canvas: $('canvas'), keys: $('keys'), status: $('live-status'), type: $('type'),
}, setNotice, (id, code) => {
  const needsLogin = code === 'perlu_login';
  setNotice(needsLogin ? 'Login harus diselesaikan di laptop.' : message({ code }),
    needsLogin ? 'Buka di laptop' : 'Tampilkan di sini',
    needsLogin ? () => resumeAfterLogin(id) : () => { setNotice(null); pollSoon(); });
});

function closeLive() { personalMuse.close(); }
function openLiveNetwork() {
  if (!current || !chatVisible()) return;
  if (mode !== 'asli') setMode('asli');
  else if ($('live-status').textContent) pollSoon();
  personalMuse.openActivity();
};
let directShown = '';
async function openDirect(id) {
  // Switch akun hangat harus terasa seketika: jangan pasang spinner dan
  // jangan tahan UI menunggu API; galat tetap dilaporkan setelahnya.
  const started = performance.now();
  $('live-status').textContent = directShown ? '' : 'Membuka Muse…';
  try {
    await api('POST', `/accounts/${id}/show`, {});
    window.__mwSwitchMs = Math.round(performance.now() - started);
    if (current !== id) return;
    directShown = id;
    $('canvas').width = 0;
    $('live-status').textContent = '';
    setNotice(null);
  } catch (e) {
    if (current !== id) return;
    directShown = '';
    $('live-status').textContent = 'Muse belum bisa ditampilkan.';
    const needsLogin = e.code === 'perlu_login';
    setNotice(needsLogin ? 'Login harus diselesaikan di laptop.' : message(e),
      needsLogin ? 'Buka di laptop' : 'Coba lagi',
      needsLogin ? () => resumeAfterLogin(id) : () => openDirect(id));
  }
}
function openLive() {
  if (current && chatVisible()) {
    const id = current;
    // Di laptop sendiri tampilkan halaman aslinya menyatu di jendela utama; screencast hanya untuk perangkat lain.
    if (state.local) { closeLive(); openDirect(id); return; }
    personalMuse.open(id, null, () => current === id && mode === 'asli' && chatVisible());
  }
}

function resumeLive() {
  if (!groupVisible()) closeGroupViews();
  if (chatVisible()) pollSoon();
  else closeLive();
}

/** Login bisa juga berarti izin Google di jendela Muse, jadi sesi yang masih berlaku pun ditunggu. */
async function resumeAfterLogin(id) {
  const a = state.accounts.find((x) => x.id === id);
  if (a) a.logged_in = false;
  await login(id);
}

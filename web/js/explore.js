// --- Jelajahi ---

const PRODUCTS = 'https://raw.githubusercontent.com/ncholis/muse-workspace/main/produk.json';
/** Produk dan versi baru diperiksa lagi setelah selang ini. */
const RECHECK_MS = 6 * 60 * 60 * 1000;
let productsAt = 0;
let products = [];
const refreshProducts = $('refresh-products');

const NEW_MS = 14 * 24 * 60 * 60 * 1000;

const isNew = (p) => Date.now() - Date.parse(p.added) < NEW_MS;

function flame() {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 120 150');
  svg.setAttribute('aria-hidden', 'true');
  svg.setAttribute('class', 'flame');
  for (const d of [
    'M58 4C66 30 100 48 104 92 107 126 86 150 60 150 32 150 12 128 15 96 17 76 30 66 34 46 42 54 45 62 46 70 58 52 62 28 58 4Z',
    'M62 52C66 72 88 82 88 110 88 134 76 150 59 150 42 150 29 136 30 116 31 102 40 96 42 82 48 88 50 94 51 99 60 88 64 70 62 52Z',
    'M60 98C63 110 74 116 74 130 74 142 68 150 59 150 50 150 44 142 45 132 46 122 56 114 60 98Z',
  ]) {
    const path = document.createElementNS(ns, 'path');
    path.setAttribute('d', d);
    svg.append(path);
  }
  return svg;
}

function productCard(p) {
  const fresh = isNew(p);
  const type = p.type || 'Produk';
  const since = fresh && new Date(p.added).toLocaleDateString('id-ID', { day: 'numeric', month: 'short' });
  return h('li', { className: fresh ? 'hot' : '' },
    h('div', {},
      h('h3', { textContent: p.name }),
      p.description ? h('p', { textContent: p.description }) : null,
      h('span', { className: 'kind', textContent: fresh ? `${type} baru, masuk ${since}` : type }),
      h('a', { className: 'button', href: p.url, target: '_blank', rel: 'noopener noreferrer', textContent: 'Lihat & beli', ariaLabel: `Lihat & beli ${p.name}` })),
    fresh ? flame() : null);
}

/** Daftarnya dari internet, jadi hanya tautan Lynk yang boleh menjadi tombol. */
function renderProducts(list) {
  const valid = list.filter((p) => p?.name && /^https:\/\/lynk\.id\//.test(p.url));
  if (list.length && !valid.length) throw new Error('Katalog tidak sah');
  products = valid.sort((a, b) => isNew(b) - isNew(a));
  $('products').replaceChildren(...(products.length ? products.map(productCard) : [h('li', { className: 'blank', textContent: 'Belum ada produk.' })]));
}
/** Api di menu Skills menyala sampai produk barunya dilihat di perangkat ini. */
function markProducts() {
  const fresh = products.filter(isNew).map((p) => p.url);
  if (document.body.dataset.tab === 'skills' && fresh.length) localStorage.setItem('produk-dilihat', JSON.stringify(fresh));
  const seen = JSON.parse(localStorage.getItem('produk-dilihat') ?? '[]');
  $('skills-new').hidden = fresh.every((url) => seen.includes(url));
}
$('skills-new').prepend(flame());

async function loadProducts(manual = false) {
  if (refreshProducts.disabled || (!manual && Date.now() - productsAt < RECHECK_MS)) return;
  const label = refreshProducts.querySelector('span');
  refreshProducts.disabled = true;
  label.textContent = 'Memperbarui…';
  try {
    const res = await fetch(manual ? `${PRODUCTS}?refresh=${Date.now()}` : PRODUCTS,
      { cache: manual ? 'no-store' : 'default', signal: AbortSignal.timeout(12000) });
    if (!res.ok) throw new Error(res.status);
    renderProducts(await res.json());
    productsAt = Date.now();
    markProducts();
    if (manual) toast('Katalog sudah diperbarui.');
  } catch (_) {
    if (!productsAt) $('products').replaceChildren(h('li', { className: 'blank', textContent: 'Daftar produk belum bisa dimuat. Pilih Perbarui katalog untuk mencoba lagi.' }));
    if (manual) toast('Katalog gagal diperbarui. Coba lagi.');
  } finally {
    refreshProducts.disabled = false;
    label.textContent = 'Perbarui katalog';
  }
}
refreshProducts.onclick = () => loadProducts(true);

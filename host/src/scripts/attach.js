// Menaruh berkas pilihan pemilik ke kotak pesan Muse. Pengiriman tetap lewat send.js dan submit.js.
(() => {
  const input = document.querySelector('[data-hatch-composer-root] input[type="file"]') ??
    document.querySelector('input[type="file"]');
  if (location.origin !== 'https://muse.ai' || !input) return JSON.stringify({ ok: false, error: 'kotak lampiran tidak ditemukan' });
  const data = new DataTransfer();
  for (const file of __FILES__) {
    const bytes = Uint8Array.from(atob(file.data), (c) => c.charCodeAt(0));
    data.items.add(new File([bytes], file.name, { type: file.type }));
  }
  input.files = data.files;
  input.dispatchEvent(new Event('change', { bubbles: true }));
  return JSON.stringify({ ok: true });
})()

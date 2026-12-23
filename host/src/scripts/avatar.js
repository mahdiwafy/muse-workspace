// Foto avatar Muse milik akun ini, diperkecil agar bisa disimpan dan ditampilkan di daftar akun.
(() => {
  const el = document.querySelector('[data-hatch-avatar-slot="current"]');
  let data = '';
  try {
    if (location.origin === 'https://muse.ai' && (el?.naturalWidth || el?.videoWidth)) {
      const canvas = Object.assign(document.createElement('canvas'), { width: 96, height: 96 });
      canvas.getContext('2d').drawImage(el, 0, 0, 96, 96);
      data = canvas.toDataURL('image/webp', 0.8);
    }
  } catch { /* Gambar lintas asal tidak bisa dibaca; pakai inisial. */ }
  return JSON.stringify({ avatar: data });
})()

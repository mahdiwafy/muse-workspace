// Hanya dijalankan saat pemilik menyalakan "Setujui otomatis": menekan tombol setuju pada kartu Muse.
// Undangan Muse Network bukan kartu ini, jadi tidak pernah ikut diterima.
(() => {
  if (location.origin !== 'https://muse.ai') return JSON.stringify({ clicked: 0 });
  const clean = (s) => (s || '').replace(/[\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim();
  // "Selalu izinkan" sengaja tidak ikut: izinnya akan tetap berlaku setelah pengaturan dimatikan.
  const yes = /^(allow( once)?|approve|accept|confirm|send|izinkan( sekali)?|setujui|terima|kirim)\b/i;
  const always = /always|selalu/i;
  const fresh = (b) => !b.disabled && !(Date.now() - b.dataset.museAuto < 30000);
  const press = (b) => { b.dataset.museAuto = Date.now(); b.click(); };
  const cards = [...document.querySelectorAll('[data-testid="hatch-inline-approval-card"]')];
  let clicked = 0;
  for (const card of cards) {
    const button = [...card.querySelectorAll('button')]
      .find((b) => yes.test(clean(b.innerText)) && !always.test(b.innerText));
    if (button && fresh(button)) { press(button); clicked++; }
  }
  // Tugas yang menunggu tinjauan dibuka dulu; kartunya disetujui pada putaran berikutnya.
  if (!cards.length) {
    const review = [...document.querySelectorAll('button')].find((b) => /^(review|tinjau)$/i.test(clean(b.innerText)) &&
      /needs review|perlu ditinjau/i.test(b.parentElement?.parentElement?.innerText || ''));
    if (review && fresh(review)) press(review);
  }
  return JSON.stringify({ clicked });
})()

// Ikon garis memakai warna kontrolnya. Teks dari akun tetap dibuat dengan textContent.
const paths = {
  sort: 'M3 6h10M3 11h7M3 16h4m10-11v14m-4-4 4 4 4-4',
  accounts: 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  chat: 'M21 11.5c0 5-4 8.5-9 8.5a10 10 0 0 1-4-.8L3 21l1.5-5A8 8 0 0 1 3 11.5C3 6.8 7 3 12 3s9 3.8 9 8.5ZM8 10h8m-8 4h5',
  group: 'M15 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2m10-14a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Zm4-3a3.5 3.5 0 0 1 0 6.5M18 14a5 5 0 0 1 4 5v2',
  tasks: 'M6 5H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-1M8 2h8v5H8zm0 12 3 3 5-6',
  skills: 'M11 3c0 6-3 9-9 9 6 0 9 3 9 9 0-6 3-9 9-9-6 0-9-3-9-9Zm8-1v5m-2.5-2.5h5M20 17v4m-2-2h4',
  settings: 'M10 2h4l.6 2.5 2 .9 2.4-1.2 2.8 3-1.3 2.2.9 2.1 2 .5v3l-2.5.6-.8 1.7.9 2.2-2.7 2.2-2.4-1.3-1.9.7-.5 2h-3.7l-.6-2.4-2-.8-2.3 1.2-2.6-2.8L3.6 16l-.8-2L1 13.5V10l2.2-.6.9-2L3 5.3 6 3l2.2 1.4 1.4-.5ZM16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z',
  search: 'M17 10.5A6.5 6.5 0 1 1 4 10.5a6.5 6.5 0 0 1 13 0ZM15.5 15.5 21 21',
  plus: 'M12 5v14M5 12h14',
  attach: 'M21 11.5l-8.6 8.6a5 5 0 0 1-7.1-7.1l9.2-9.2a3.3 3.3 0 0 1 4.7 4.7l-9.2 9.2a1.7 1.7 0 0 1-2.4-2.4l8.5-8.5',
  refresh: 'M20 10a8 8 0 0 0-14-4L3 9m0-5v5h5M4 14a8 8 0 0 0 14 4l3-3m0 5v-5h-5',
  bolt: 'm13 2-10 12h8l-1 8L21 9h-9z',
  activity: 'M2 12h5l3-9 4 18 3-9h5',
  shield: 'm12 2 8 3v6c0 5-3 8-8 11-5-3-8-6-8-11V5zm-4 9 3 3 5-5',
  pin: 'm14 3 7 7-2 1-4 3-1 5-9-9 5-1 3-4zM9 15l-6 6',
  more: 'M5 12h.1M12 12h.1M19 12h.1',
  prev: 'm15 5-7 7 7 7',
  close: 'M6 6l12 12M18 6 6 18',
  send: 'M12 20V4m-7 7 7-7 7 7',
  light: 'M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
  dark: 'M21 14A9 9 0 0 1 10 3a9.2 9.2 0 1 0 11 11Z',
  switch: 'M3 7h17l-4-4m5 14H4l4 4',
  pip: 'M3 4h18v7M3 4v15h7m4-5h7v6h-7z',
  text: 'M4 7V4h16v3m-8-3v16m-4 0h8',
  screen: 'M3 4h18v13H3zM12 17v4m-4 0h8',
  home: 'M3 10l9-7 9 7v11h-7v-7h-4v7H3z',
  fold: 'M3 4h18v16H3zM9 4v16',
  download: 'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',
  phone: 'M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2ZM11 18h2',
  pen: 'M12 5H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7M17 3l4 4-10 10-5 1 1-5Z',
};

function icon(name) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  svg.setAttribute('class', 'icon');
  const path = document.createElementNS(ns, 'path');
  path.setAttribute('d', paths[name]);
  if (name === 'more') path.setAttribute('stroke-width', '3.5');
  svg.append(path);
  return svg;
}
for (const el of document.querySelectorAll('[data-icon]')) el.prepend(icon(el.dataset.icon));

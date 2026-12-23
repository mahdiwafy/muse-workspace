// Jalankan dengan node --test host/tests/current_chat.test.js
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');

function run(elements, window = {}) {
  const source = readFileSync(join(__dirname, '../src/scripts/current_chat.js'), 'utf8');
  const document = {
    querySelector: (selector) => selector.split(', ').map((s) => elements[s]).find(Boolean) ?? null,
  };
  return JSON.parse(vm.runInNewContext(source, { document, window }));
}

test('obrolan utama dikenali dari baris pertama panel', () => {
  const page = { '[data-testid="hatch-thread-row"]': { getAttribute: () => 'page', textContent: 'Main chat' } };
  assert.deepEqual(run(page), { ok: true, known: true, isMain: true, title: '' });
});

test('obrolan sampingan dikenali beserta judulnya', () => {
  const page = {
    '[data-testid="hatch-thread-row"]': { getAttribute: () => null, textContent: 'Main chat' },
    '[aria-current="page"]': { textContent: 'working\npratinjau' },
  };
  assert.deepEqual(run(page), { ok: true, known: true, isMain: false, title: 'working' });
});

test('panel tertutup berarti belum diketahui dan dianggap utama', () => {
  let clicks = 0;
  const page = { '[data-testid="hatch-chat-switcher-trigger"]': { click: () => clicks++ } };
  const found = run(page);
  assert.equal(found.known, false);
  assert.equal(found.isMain, true);
  assert.equal(clicks, 1);
});

test('halaman login tidak pernah dianggap obrolan sampingan', () => {
  const page = {
    'input[type="password"]': {},
    '[data-testid="hatch-thread-row"]': { getAttribute: () => null },
  };
  assert.equal(run(page).isMain, true);
  assert.equal(run(page).known, false);
});

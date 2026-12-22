const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');

const source = readFileSync(join(__dirname, '../src/scripts/network_activity.js'), 'utf8');
function run(buttons, open = true, origin = 'https://muse.ai') {
  const document = {
    querySelector: () => null,
    querySelectorAll: (selector) => selector.startsWith('button') ? buttons : [],
  };
  return JSON.parse(vm.runInNewContext(source.replace('__OPEN_PANEL__', String(open)),
    { document, location: { origin } })).status;
}

function button(textContent) {
  return {
    textContent, dataset: {}, clicks: 0, click() { this.clicks++; },
    getClientRects: () => [{}], getAttribute: () => null, closest: () => null, scrollIntoView() {},
  };
}

test('pintasan membuka panel sekali lalu memilih aktivitas jaringan', () => {
  const activity = button('Aktivitas');
  assert.equal(run([activity]), 'waiting');
  assert.equal(run([activity], false), 'waiting');
  assert.equal(activity.clicks, 1);
  for (const label of ['Network activity', 'Aktivitas jaringan Muse']) {
    const target = button(label);
    assert.equal(run([activity, target], false), 'selected');
    assert.equal(target.clicks, 1);
  }
});

test('abaikan isi pesan, izin, tombol terpilih dan asal lain', () => {
  const message = { ...button('Network activity'), closest: () => ({}) };
  const approval = button('Izinkan');
  const target = { ...button('Network activity'), getAttribute: (name) => name === 'aria-selected' ? 'true' : null };
  assert.equal(run([message, approval]), 'waiting');
  assert.equal(run([target]), 'selected');
  assert.equal(run([button('Activity')], true, 'https://example.org'), 'unavailable');
  assert.equal(message.clicks + approval.clicks + target.clicks, 0);
});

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
  const activity = button('Open sidebar');
  assert.equal(run([activity]), 'waiting');
  assert.equal(run([activity], false), 'waiting');
  assert.equal(activity.clicks, 1);
  for (const label of ['Muse Network', 'Jaringan Muse', 'Muse Network, new activity']) {
    const target = button(label);
    assert.equal(run([activity, target], false), 'selected');
    assert.equal(target.clicks, 1);
  }
});

test('abaikan isi pesan, izin, tombol terpilih dan asal lain', () => {
  const message = { ...button('Muse Network'), closest: () => ({}) };
  const approval = button('Izinkan');
  const target = { ...button('Muse Network'), getAttribute: (name) => name === 'aria-selected' ? 'true' : null };
  assert.equal(run([message, approval]), 'waiting');
  assert.equal(run([target]), 'selected');
  assert.equal(run([button('Activity')], true, 'https://example.org'), 'unavailable');
  assert.equal(message.clicks + approval.clicks + target.clicks, 0);
});

test('koneksi, aktivitas dan kontak tujuan dibaca dari bagian yang tepat', () => {
  const script = readFileSync(join(__dirname, '../src/scripts/peers.js'), 'utf8');
  const connect = button('Connect');
  const contact = button('Kontak');
  const names = [connect, contact];
  const section = (title, rows) => ({
    ...button(title),
    querySelector: () => ({ querySelectorAll: () => rows.map((row) => ({
      ...button(''), querySelector: () => Object.assign(row, { matches: () => true }),
    })) }),
  });
  const headings = [button('Muse Network'), section('Your connections', names), section('Activity', [button('You are connected on Muse.')])];
  const document = {
    querySelector: () => null, getElementById: () => null,
    querySelectorAll: (selector) => selector.startsWith('button') ? [button('Muse Network')] : headings,
  };
  const read = (action = null) => JSON.parse(vm.runInNewContext(script.replace('__PEER_ACTION__', JSON.stringify(action)), {
    document, location: { origin: 'https://muse.ai', pathname: '/' },
  }));
  assert.deepEqual(read().names, ['Kontak']);
  assert.deepEqual(read().activity, ['You are connected on Muse.']);
  assert.equal(read({ name: 'Kontak' }).status, 'selected');
  assert.equal(contact.clicks, 1);
  names.push(button('Kontak'));
  assert.equal(read({ name: 'Kontak' }).status, 'waiting');
  assert.equal(read({ share: true }).status, 'selected');
  assert.equal(connect.clicks, 1);
});

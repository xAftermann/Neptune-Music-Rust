const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

test('sıradaki çal mevcut şarkıyı korur ve kütüphane dizisini değiştirmez', () => {
  const source = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js'), 'utf8');
  const match = source.match(/function addToEditableQueue\(track, next = false\) \{[\s\S]*?\n\}\nfunction restoreEditableQueue/);
  assert.ok(match, 'kuyruk ekleme işlevi bulunmalı');
  const original = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];
  const context = { k: original, A: 0, N: true, P: 'one', Gi() {}, saveEditableQueue() {} };
  vm.runInNewContext(match[0].replace(/\nfunction restoreEditableQueue$/, '') + '\naddToEditableQueue({id:"c"}, true)', context);
  assert.deepEqual(Array.from(context.k, (track) => track.id), ['a', 'c', 'b']);
  assert.deepEqual(original.map((track) => track.id), ['a', 'b', 'c']);
  assert.equal(context.N, false);
  assert.equal(context.P, 'off');
});

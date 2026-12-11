import assert from 'node:assert/strict';
import { test } from 'node:test';

import { forgetNote, forgottenWords, knownLine, stillKnown } from './known-facts.ts';

test('known facts: a fact that left memory is labelled replaced or forgotten', () => {
  assert.equal(forgottenWords(true), 'Replaced');
  assert.equal(forgottenWords(false), 'Forgot');
});

const fact = (id: string) => ({ id, text: `fact ${id}`, category: 'general', at: '2026-11-26T00:00:00Z' });

test('known facts: a forgotten fact leaves the list', () => {
  assert.deepEqual(
    stillKnown([fact('a'), fact('b')], new Set(['a'])).map((f) => f.id),
    ['b'],
  );
});

test('known facts: the chip counts what is left and says when nothing is', () => {
  assert.equal(knownLine(3, 3), 'Knew 3 things about you');
  assert.equal(knownLine(1, 2), 'Knew 1 thing about you');
  assert.equal(knownLine(0, 1), 'Forgot the one thing it knew');
  assert.equal(knownLine(0, 4), 'Forgot all 4 things it knew');
});

test('known facts: a Forget shows the core\'s older-chats sentence only when there is one (DESK-ERASE-003)', () => {
  const said = 'An older chat from before I kept track of where I learned things may still mention it; you can delete that chat from your chats list.';
  assert.equal(forgetNote(said), said);
  assert.equal(forgetNote(null), null);
  assert.equal(forgetNote(undefined), null, 'an older core returns nothing');
  assert.equal(forgetNote('   '), null);
});


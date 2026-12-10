import { test } from 'node:test';
import assert from 'node:assert/strict';

import { nameProblem } from './keeper-name.ts';

// FIX-0069: pressing "Create keeper" with no name did nothing and said nothing.
test('a keeper name that cannot be used says why', () => {
  assert.equal(nameProblem(''), 'Give your keeper a name first.');
  assert.equal(nameProblem('   '), 'Give your keeper a name first.');
  assert.match(nameProblem('Nova!') ?? '', /letters, numbers/);
  assert.match(nameProblem('a'.repeat(25)) ?? '', /letters, numbers/);
  assert.equal(nameProblem('Juniper'), null);
  assert.equal(nameProblem(' Mr Biscuit-2 '), null);
  assert.equal(nameProblem('Zoë'), null);
});

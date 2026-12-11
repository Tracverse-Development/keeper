import assert from 'node:assert/strict';
import { test } from 'node:test';

import { erasedWords } from './erase-view.ts';

test('erase: the done line counts what was erased and says the keeper stays', () => {
  assert.equal(erasedWords('Pip', { erased: 3, droppedWaiting: 0, left: 0 }), "Done. Pip's memory is empty (3 records erased). Pip is still here and starts again from now.");
  assert.match(erasedWords('Pip', { erased: 1, droppedWaiting: 0, left: 0 }), /\(1 record erased\)/);
});

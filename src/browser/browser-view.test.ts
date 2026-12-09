/** Run: node --test --experimental-strip-types src/browser/browser-view.test.ts */
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hostOf } from './browser-view.ts';

test('the toolbar names the site by its host', () => {
  assert.equal(hostOf('https://mail.google.com/mail/u/0/'), 'mail.google.com');
  assert.equal(hostOf('not a url'), '');
});

// FIX-0068: the Memory drawer opened underneath a web page; then the closed Settings sheet
// (still in the page, aria-hidden) kept the page hidden for good.
test('only an overlay that is showing hides the page', async () => {
  const { pageIsCovered } = await import('./browser-view.ts');
  const hidden = { closest: (s: string) => (s === '[aria-hidden="true"]' ? {} : null) };
  const showing = { closest: () => null };
  assert.equal(pageIsCovered([]), false);
  assert.equal(pageIsCovered([hidden]), false, 'a closed Settings sheet');
  assert.equal(pageIsCovered([hidden, showing]), true, 'an open drawer beside a closed sheet');
});

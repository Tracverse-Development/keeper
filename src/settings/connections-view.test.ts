import assert from 'node:assert/strict';
import { test } from 'node:test';

import { loginProblem, stateWords, usedIn } from './connections-view.ts';

test('nothing is wrong only with a Claude account login', () => {
  assert.equal(loginProblem('claude-account'), null);
  assert.match(loginProblem('not-claude-account') ?? '', /API key/);
  assert.match(loginProblem('signed-out') ?? '', /not signed in/);
  assert.match(loginProblem('not-installed') ?? '', /Install/);
});

test('every state is named in plain words', () => {
  assert.equal(stateWords('connected'), 'Connected');
  assert.match(stateWords('not-connected'), /Claude account/);
  assert.match(stateWords('needs-sign-in'), /sign in/);
});

test('the modes a service is used in are named', () => {
  const title = (id: string) => ({ assistant: 'Assistant', system: 'System Administrator' } as Record<string, string>)[id] ?? id;
  assert.equal(usedIn(['assistant'], title), 'Used in Assistant mode.');
  assert.equal(usedIn(['assistant', 'system'], title), 'Used in Assistant and System Administrator modes.');
  assert.equal(usedIn([], title), '');
});

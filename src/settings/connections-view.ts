/**
 * The words of Settings, Connections: what each service's state means, and what to do when
 * Claude Code can't use connectors yet. Pure; tested in `connections-view.test.ts`.
 */
import type { ConnectorService, ConnectorsLogin } from '../kernel/ipc';

const STATE_WORDS: Record<ConnectorService['state'], string> = {
  connected: 'Connected',
  'needs-sign-in': 'Needs you to sign in again at claude.ai',
  failed: "Couldn't be reached just now",
  'not-connected': 'Not connected to your Claude account yet',
};

export function stateWords(state: ConnectorService['state']): string {
  return STATE_WORDS[state];
}

/** What stops connectors from working, in the person's words; null when nothing does. */
export function loginProblem(login: ConnectorsLogin): string | null {
  switch (login) {
    case 'claude-account':
      return null;
    case 'not-installed':
      return 'Connections work through Claude Code. Install it in Settings, Brain, and sign in with your Claude account.';
    case 'signed-out':
      return 'Claude Code is not signed in. Sign in with your Claude account (Settings, Brain).';
    case 'not-claude-account':
      return 'Claude Code is signed in with an API key. Connections need it signed in with your Claude account instead.';
  }
}

/** "Used in Assistant mode" from the mode ids a service is offered in. */
export function usedIn(modes: string[], titleOf: (id: string) => string): string {
  if (modes.length === 0) return '';
  const names = modes.map(titleOf);
  return `Used in ${names.length === 1 ? names[0] : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`} mode${names.length === 1 ? '' : 's'}.`;
}

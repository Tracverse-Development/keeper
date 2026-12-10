/**
 * The connector commands' shapes (Settings, Connections): `core.connectorsStatus`,
 * `core.connectorsSet`. Mirrors `src-tauri/src/connectors/commands.rs`.
 */
/** How the person's Claude Code is signed in, as far as connectors care. */
export type ConnectorsLogin = 'not-installed' | 'signed-out' | 'not-claude-account' | 'claude-account';
/** One service on the person's Claude account (Settings, Connections). */
export interface ConnectorService {
  name: string;
  state: 'connected' | 'needs-sign-in' | 'failed' | 'not-connected';
  /** Keeper's id when Keeper can use it; absent = not yet in Keeper. */
  id?: string | null;
  what?: string | null;
  modes: string[];
  on: boolean;
}
export interface ConnectorsView {
  login: ConnectorsLogin;
  services: ConnectorService[];
  /** Where the person connects services to their Claude account. */
  connectAt: string;
}

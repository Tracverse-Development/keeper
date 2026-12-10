/**
 * Settings, Connections: the services connected to the person's own Claude account (Gmail,
 * Google Calendar, Canva… at claude.ai) and which of them this keeper may use. Keeper never
 * signs in to those services itself: Claude Code reaches them with the person's Claude login,
 * and each one Keeper can use is off until switched on here. Services Keeper doesn't use yet are
 * listed so the person can see what their account has.
 */
import { useEffect, useState } from 'react';

import { core, sentence, type ConnectorsView, type Settings } from '../kernel/ipc';
import { loginProblem, stateWords, usedIn } from './connections-view';

export function ConnectionsSection({ titleOf, onSaved }: { titleOf: (modeId: string) => string; onSaved: (s: Settings) => void }) {
  const [view, setView] = useState<ConnectorsView | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    core.connectorsStatus().then(setView).catch((e) => setError(sentence(e)));
  }, []);

  const toggle = (id: string, on: boolean) => {
    setError(null);
    core
      .connectorsSet(id, on)
      .then((saved) => {
        onSaved(saved);
        setView((v) => v && { ...v, services: v.services.map((s) => (s.id === id ? { ...s, on } : s)) });
      })
      .catch((e) => setError(sentence(e)));
  };

  const problem = view && loginProblem(view.login);
  const usable = view?.services.filter((s) => s.id) ?? [];
  const others = view?.services.filter((s) => !s.id) ?? [];

  return (
    <div className="section">
      <p className="muted small">Services you've connected to your Claude account at claude.ai. Your keeper uses them through Claude Code with your own sign-in, only in the modes shown, and only when the brain is Claude Code.</p>
      {!view && !error && <p className="muted small">Checking your Claude account…</p>}
      {error && <p className="error-line">{error}</p>}
      {problem && <p className="error-line">{problem}</p>}
      {usable.map((s) => (
        <label key={s.id} className="toggle">
          <input type="checkbox" checked={s.on} disabled={!!problem || s.state !== 'connected'} onChange={(e) => toggle(s.id as string, e.target.checked)} />
          <span>
            <strong>{s.name}</strong>
            <span className="muted small">
              {`${s.what} ${usedIn(s.modes, titleOf)} ${stateWords(s.state)}.`}
            </span>
          </span>
        </label>
      ))}
      {others.length > 0 && (
        <p className="muted small">
          {`Also on your Claude account, not used by Keeper yet: ${others.map((s) => s.name).join(', ')}.`}
        </p>
      )}
      {view && (
        <button type="button" className="btn btn-ghost" onClick={() => void core.stageOpen(view.connectAt)}>
          Connect services at claude.ai
        </button>
      )}
    </div>
  );
}

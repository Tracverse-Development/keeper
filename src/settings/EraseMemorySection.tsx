/**
 * Erase everything one keeper remembers and keep the keeper (DESK-ERASE-001): its facts, chats,
 * reminders and routines leave the memory node, and it starts again with an empty memory under
 * the same name, body and soul. Two steps, so it is never pressed by accident; the core checks
 * that nothing is left and says why when it can't erase all of it.
 */
import { useState } from 'react';

import { sentence, type EraseReport } from '../kernel/ipc';
import { erasedWords } from './erase-view';

interface Props {
  name: string;
  /** Erase the keeper's memory. Rejects with the reason when it can't. */
  onErase: () => Promise<EraseReport>;
}

export function EraseMemorySection({ name, onErase }: Props) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);

  const erase = () => {
    setBusy(true);
    setError(null);
    onErase()
      .then((report) => {
        setDone(erasedWords(name, report));
        setAsking(false);
      })
      .catch((e) => setError(sentence(e)))
      .finally(() => setBusy(false));
  };

  if (!asking) {
    return (
      <>
        <p className="muted small">Erase everything {name} remembers about you and keep {name}: a fresh start, with the same name and look.</p>
        <button type="button" className="btn btn-ghost" onClick={() => { setDone(null); setAsking(true); }}>
          Erase {name}'s memory…
        </button>
        {done && <p className="small">{done}</p>}
      </>
    );
  }
  return (
    <div className="remove-app glass">
      <p>
        <strong>Erase everything {name} remembers?</strong> Its facts, chats, reminders and routines are deleted from your memory node. This cannot be undone; a backup made first (Backup, above) can bring them back.
      </p>
      <div className="row">
        <button type="button" className="btn" disabled={busy} onClick={() => setAsking(false)}>
          Cancel
        </button>
        <button type="button" className="btn btn-danger" disabled={busy} onClick={erase}>
          {busy ? 'Erasing…' : `Erase ${name}'s memory`}
        </button>
      </div>
      {error && <p className="error-line">{error}</p>}
    </div>
  );
}

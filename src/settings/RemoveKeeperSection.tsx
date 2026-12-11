/**
 * Remove one keeper from this computer. Two steps, so it is never pressed by accident. By
 * default everything the keeper remembers is erased from the memory node too (the core erases
 * it first and keeps the keeper, with the reason, when it can't erase all of it); unticked, its
 * memory stays on the node as before. A backup made first (Your data, Backup) brings it back.
 */
import { useState } from 'react';

import { sentence } from '../kernel/ipc';

interface Props {
  name: string;
  /** Remove the keeper; `erase` also erases its memory. Rejects with the reason it was kept. */
  onRemove: (erase: boolean) => Promise<unknown>;
}

export function RemoveKeeperSection({ name, onRemove }: Props) {
  const [asking, setAsking] = useState(false);
  const [erase, setErase] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!asking) {
    return (
      <button type="button" className="btn btn-ghost remove-keeper" onClick={() => setAsking(true)}>
        Remove {name} from this computer…
      </button>
    );
  }
  const remove = () => {
    setBusy(true);
    setError(null);
    onRemove(erase)
      .catch((e) => setError(sentence(e)))
      .finally(() => setBusy(false));
  };
  return (
    <div className="remove-app glass">
      <p>
        <strong>Remove {name}?</strong> {name} leaves this computer. Make a backup first (Your data, Backup) if you might want {name} back.
      </p>
      <label className="toggle">
        <input type="checkbox" checked={erase} onChange={(e) => setErase(e.target.checked)} />
        <span>
          <strong>{`Also erase everything ${name} remembers`}</strong>
          <span className="muted small">{erase ? `Its facts, chats and reminders are deleted from your memory node. This cannot be undone.` : `Its memory stays on your memory node, where only a backup can bring it back.`}</span>
        </span>
      </label>
      <div className="row">
        <button type="button" className="btn" disabled={busy} onClick={() => setAsking(false)}>
          Cancel
        </button>
        <button type="button" className={`btn ${erase ? 'btn-danger' : 'btn-primary'}`} disabled={busy} onClick={remove}>
          {busy ? (erase ? 'Erasing…' : 'Removing…') : erase ? `Erase and remove ${name}` : `Remove ${name}`}
        </button>
      </div>
      {error && <p className="error-line">{error}</p>}
    </div>
  );
}

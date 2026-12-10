/**
 * Step 3: your keeper. Names keeper #1, the System Administration keeper, and gives it its own
 * memory: creates a curated Context Graph on the node, writes the keeper's profile as the first
 * Knowledge Asset, then reads it back with SPARQL: the round trip is shown, not assumed.
 */
import { useState } from 'react';

import { core, sentence } from '../../kernel/ipc';
import type { InstallerChoices } from '../InstallerScreen';
import { PanelActions } from '../InstallerScreen';
import { shortId, validName } from '../steps';

interface Props {
  choices: InstallerChoices;
  update: (p: Partial<InstallerChoices>) => void;
  onNext: () => void;
  onBack: () => void;
}

// Plain words lead; the DKG terms stay in the Details list once the memory exists (FIX-0069).
const STAGES = ['Making a private memory on this Mac', 'Writing down who your keeper is', 'Reading it back to check'];

export function GraphPanel({ choices, update, onNext, onBack }: Props) {
  const [busy, setBusy] = useState(false);
  const [stage, setStage] = useState(-1);
  const [error, setError] = useState<string | null>(null);
  const graph = choices.graph;

  const create = async () => {
    if (!choices.node) return;
    setBusy(true);
    setError(null);
    setStage(0);
    // The stages advance while the one call works, so the person sees what is happening.
    const ticker = window.setInterval(() => setStage((s) => Math.min(s + 1, STAGES.length - 1)), 700);
    try {
      update({ graph: await core.createGraph(choices.node.home, choices.assistantName.trim()) });
      setStage(STAGES.length);
    } catch (e) {
      setError(sentence(e));
      setStage(-1);
    } finally {
      window.clearInterval(ticker);
      setBusy(false);
    }
  };

  return (
    <>
      <p className="eyebrow">Your keeper</p>
      <h2>Name your keeper, and give it a memory.</h2>
      <p className="lead">Your first keeper looks after this computer and its files. It keeps what you tell it in its own memory on this Mac. You can add more keepers later.</p>
      <label className="label" htmlFor="assistant-name">
        What should your keeper be called? It answers to this name.
      </label>
      <input
        id="assistant-name"
        className="field"
        value={choices.assistantName}
        maxLength={24}
        disabled={Boolean(graph) || busy}
        onChange={(e) => update({ assistantName: e.target.value })}
        autoCorrect="off"
        spellCheck={false}
      />
      {!graph && (
        <button type="button" className="btn btn-primary create-graph" onClick={create} disabled={busy || !validName(choices.assistantName)}>
          {busy && <span className="spinner" />} Give it a memory
        </button>
      )}
      {stage >= 0 && (
        <ul className="stages">
          {STAGES.map((s, i) => (
            <li key={s} className={stage > i ? 'is-done' : stage === i ? 'is-active' : ''}>
              <span className="stage-tick">{stage > i ? '✓' : ''}</span>
              {s}
            </li>
          ))}
        </ul>
      )}
      {graph && (
        <div className="reveal">
          <p className="ok-line">{graph.verified ? `${choices.assistantName.trim()} has a memory. It was checked and read back in ${graph.queryMs} ms.` : 'The memory was written, but reading it back did not match. Try again.'}</p>
          <details className="graph-details">
            <summary>Details</summary>
            <dl className="facts-grid">
              <dt>Context Graph</dt>
              <dd className="mono selectable">{graph.graphId}</dd>
              <dt>Knowledge Asset</dt>
              <dd className="mono selectable" title={graph.profileUal}>
                {shortId(graph.profileUal)}
              </dd>
              <dt>Merkle root</dt>
              <dd className="mono" title={graph.merkleRoot}>
                {shortId(graph.merkleRoot, 10)}
              </dd>
            </dl>
          </details>
        </div>
      )}
      {error && <p className="error-line">{error}</p>}
      <PanelActions onBack={onBack} onNext={onNext} canNext={Boolean(graph)} />
    </>
  );
}

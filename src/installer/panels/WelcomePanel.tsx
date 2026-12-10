/**
 * Step 1: what Keeper is, in three promises, in words a new person knows (FIX-0069: the welcome
 * led with "knowledge graph", "Knowledge Asset" and "OriginTrail DKG node").
 */
import { PanelActions } from '../InstallerScreen';

const PROMISES = [
  { title: 'It remembers you', body: 'Tell it about your life and it learns. What it learns is kept on this Mac, in your own memory node.' },
  { title: 'It stays with you', body: 'Your memory stays private on this computer. Nothing is shared or published unless you say so.' },
  { title: 'It talks with you', body: 'Speak or type. Your voice is understood on this Mac, and you can always see what it remembered.' },
];

export function WelcomePanel({ onNext }: { onNext: () => void }) {
  return (
    <>
      <p className="eyebrow">Welcome</p>
      <h2>A personal assistant that remembers you, on your own Mac.</h2>
      <ul className="promises">
        {PROMISES.map((p, i) => (
          <li key={p.title} style={{ animationDelay: `${120 + i * 110}ms` }}>
            <span className="promise-num">{i + 1}</span>
            <div>
              <strong>{p.title}</strong>
              <p>{p.body}</p>
            </div>
          </li>
        ))}
      </ul>
      <PanelActions onNext={onNext} nextLabel="Begin" />
    </>
  );
}

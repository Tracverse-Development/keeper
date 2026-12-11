/**
 * The installer's "Control this Mac" row: Automation of System Events (dark mode, volume and
 * the other settings a keeper changes when asked), the Finder and Notes, and Screen Recording (screenshots). Asked
 * during setup so "turn on dark mode" never waits on a question later (FIX-0069). macOS shows
 * its own Automation question; for Screen Recording it shows none, so the core opens the System
 * Settings page where the person turns Keeper on (it takes effect the next time Keeper opens).
 */
import { useEffect, useState } from 'react';

import { core, sentence, type ControlAccess } from '../../kernel/ipc';
import { controlPermission } from '../steps';
import { PermissionRow } from './PermissionRow';

export function ControlRow({ name, onError }: { name: string; onError: (message: string) => void }) {
  const [access, setAccess] = useState<ControlAccess | null>(null);
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    core.controlAccess().then(setAccess).catch(() => undefined);
  }, []);

  const allow = async () => {
    setAsking(true);
    try {
      setAccess(await core.allowControl());
    } catch (e) {
      onError(sentence(e));
    } finally {
      setAsking(false);
    }
  };

  if (access && !access.supported) return null;
  const status = controlPermission(access);
  return (
    <PermissionRow icon="screen" title="Control this Mac" status={status} busy={asking}
      why={`So ${name} can change settings when you ask (dark mode, volume), tidy files through the Finder, make notes in Notes and take a screenshot.`}
      action={status !== 'allowed' && (
        <button type="button" className="btn permission-btn" onClick={allow} disabled={asking}>{access?.automation === null || !access ? 'Allow control' : 'Ask again'}</button>
      )}>
      {access && access.automation !== null && (
        <ul className="folder-list">
          <li className={access.automation ? 'ok-text' : 'warn-text'}>
            <span className={`dot ${access.automation ? 'ok' : 'warn'}`} /> Changing settings
          </li>
          <li className={access.screen ? 'ok-text' : 'warn-text'}>
            <span className={`dot ${access.screen ? 'ok' : 'warn'}`} /> Screenshots
          </li>
        </ul>
      )}
      {access?.automation === false && (
        <p className="permission-note warn-text">To allow it later: System Settings, Privacy & Security, Automation, then under Keeper turn on System Events, Finder and Notes.</p>
      )}
      {access && access.automation !== null && !access.screen && (
        <p className="permission-note warn-text">For screenshots, macOS asks you to switch it on yourself. System Settings is open at Screen & System Audio Recording: turn on Keeper there, or press + and choose Keeper from Applications if it isn't listed. It works the next time Keeper opens.</p>
      )}
    </PermissionRow>
  );
}

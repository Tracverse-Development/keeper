/**
 * Briefs, reminders and calendar:
 * - the morning and evening brief, each said by itself at a time of day (off by default; the
 *   morning brief still shows on the day's first opening), `sdk/packs/day/schedule.rs`
 * - the heads-up before each calendar event (`sdk/packs/calendar/heads_up.rs` LEADS), the "time to
 *   leave" heads-up before an event with a place (the person's own travel time, TRAVEL), and the
 *   download-finished line (`sdk/packs/files/downloaded.rs`)
 * The core keeps only the offered values; an older settings file means a 10-minute heads-up,
 * no briefs at set times, no time-to-leave and downloads on.
 */
import type { Settings, SettingsChange } from '../kernel/ipc';

/** The leads offered, in minutes (0 = off). */
const LEADS = [0, 5, 10, 15, 30] as const;
/** The travel times offered for "time to leave", in minutes (0 = off). */
const TRAVEL = [0, 10, 15, 20, 30, 45, 60] as const;

function BriefTime({ id, label, value, save }: { id: string; label: string; value: string; save: (at: string) => void }) {
  return (
    <div className="model-row">
      <label className="muted small" htmlFor={id}>
        {label}
      </label>
      <span className="model-row-inline">
        <input id={id} type="time" className="field field-small" value={value} disabled={!value} onChange={(e) => e.target.value && save(e.target.value)} />
        <label className="muted small">
          <input type="checkbox" checked={!!value} onChange={(e) => save(e.target.checked ? (id === 'brief-at' ? '07:30' : '21:00') : '')} /> On
        </label>
      </span>
    </div>
  );
}

export function RemindersSection({ settings, save }: { settings: Settings; save: (c: SettingsChange) => void }) {
  return (
    <>
      <BriefTime id="brief-at" label="Morning brief at" value={settings.briefAt ?? ''} save={(briefAt) => save({ briefAt })} />
      <BriefTime id="evening-at" label="Evening brief at" value={settings.eveningAt ?? ''} save={(eveningAt) => save({ eveningAt })} />
      <p className="muted small">At these times your keeper says the brief by itself: today's agenda in the morning; what got done and tomorrow's agenda in the evening. If your Mac was asleep, it is said when you come back, up to two hours late.</p>
      <div className="model-row">
        <label className="muted small" htmlFor="heads-up">
          Heads-up before events
        </label>
        <select id="heads-up" className="field field-small" value={settings.headsUpMinutes ?? 10} onChange={(e) => save({ headsUpMinutes: Number(e.target.value) })}>
          {LEADS.map((m) => (
            <option key={m} value={m}>
              {m === 0 ? 'Off' : `${m} minutes before`}
            </option>
          ))}
        </select>
      </div>
      <div className="model-row">
        <label className="muted small" htmlFor="leave">
          Time to leave, for events with a place
        </label>
        <select id="leave" className="field field-small" value={settings.leaveMinutes ?? 0} onChange={(e) => save({ leaveMinutes: Number(e.target.value) })}>
          {TRAVEL.map((m) => (
            <option key={m} value={m}>
              {m === 0 ? 'Off' : `${m} minutes to get there`}
            </option>
          ))}
        </select>
      </div>
      <div className="model-row">
        <label className="muted small" htmlFor="downloads">
          Say when a download finishes
        </label>
        <input id="downloads" type="checkbox" checked={settings.downloadHeadsUp ?? true} onChange={(e) => save({ downloadHeadsUp: e.target.checked })} />
      </div>
      <p className="muted small">Before each event on your calendar today (not all-day ones), your keeper tells you it's coming up, and tells you to plug in if your battery is low. For time to leave, it uses the travel time you choose here; where you're going is never sent to a map service. Your calendar is read on this Mac only. Focus sessions keep it all quiet.</p>
    </>
  );
}

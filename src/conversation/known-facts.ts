/**
 * "Why did you say that?": the words for the list of what a keeper knew about the person when
 * it answered. Pure, so the wording is tested.
 */
import type { Fact } from '../kernel/ipc-types';

/** The facts still shown: the ones the person has not just forgotten from this list. */
export function stillKnown(facts: Fact[], forgotten: ReadonlySet<string>): Fact[] {
  return facts.filter((f) => !forgotten.has(f.id));
}

/** The line on the closed chip ("Knew 3 things about you"; says so when all were forgotten). */
export function knownLine(left: number, total: number): string {
  if (left === 0) return total === 1 ? 'Forgot the one thing it knew' : `Forgot all ${total} things it knew`;
  return left === 1 ? 'Knew 1 thing about you' : `Knew ${left} things about you`;
}

/**
 * The label on a fact that left memory in a turn: beside something newly remembered it was
 * replaced by it ("Replaced: You live in Port of Spain"); alone, it was forgotten on request.
 */
export function forgottenWords(learnedSomething: boolean): string {
  return learnedSomething ? 'Replaced' : 'Forgot';
}

/**
 * What to show after a Forget: the core's sentence when the chat that taught the fact may still
 * mention it (DESK-ERASE-003), else nothing. Blank or missing (an older core) shows nothing.
 */
export function forgetNote(fromCore: string | null | undefined): string | null {
  const note = fromCore?.trim();
  return note ? note : null;
}


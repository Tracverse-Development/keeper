/**
 * A new keeper's name: its wake word ("Hey Juniper"), so letters, numbers, spaces and dashes,
 * 1 to 24 of them. `nameProblem` says why a name can't be used, in words for the person, or
 * null when it can (FIX-0069: an empty name made "Create keeper" do nothing visible).
 */
const NAME = /^[\p{L}\p{N} -]{1,24}$/u;

export function nameProblem(name: string): string | null {
  const trimmed = name.trim();
  if (!trimmed) return 'Give your keeper a name first.';
  return NAME.test(trimmed) ? null : 'A name can use letters, numbers, spaces and dashes only.';
}

/**
 * The words of the Erase memory section (`EraseMemorySection`), kept pure so they are tested.
 */
import type { EraseReport } from '../kernel/ipc-types';

/** What to say once a keeper's memory is erased, counted in records. */
export function erasedWords(name: string, report: EraseReport): string {
  const records = report.erased === 1 ? '1 record' : `${report.erased} records`;
  return `Done. ${name}'s memory is empty (${records} erased). ${name} is still here and starts again from now.`;
}

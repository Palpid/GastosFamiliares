/**
 * Split redistribution utilities — shared between TicketDetailPage initialization
 * and SplitBlock popover actions.
 */

export type { SplitRow } from '../components/SplitBlock';

import type { SplitRow } from '../components/SplitBlock';

/** Redistribute rows evenly so they sum to 100%, with the remainder going to the last row. */
export function redistributeEqual(rows: SplitRow[], total: number): SplitRow[] {
  if (rows.length === 0) return rows;
  const count = rows.length;
  const basePct = Math.round((100 / count) * 100) / 100;
  const usedPct = basePct * (count - 1);
  return rows.map((r, i) => {
    const pct = i === count - 1 ? Math.round((100 - usedPct) * 100) / 100 : basePct;
    return { ...r, pct, amount: Math.round((pct / 100) * total * 100) / 100 };
  });
}

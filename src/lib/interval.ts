/**
 * A subscription's minimum interval, as the edit dialog shows it and as the
 * database stores it.
 *
 * The stored value is one number of minutes: the interval is shared state and
 * travels in the sync document beside a feed's custom title, and a shared value
 * needs exactly one ordering counter. A `(value, unit)` pair would need either
 * one counter for two fields — so a merge could take the number from one edit
 * and the unit from another — or two counters that can disagree.
 *
 * The unit therefore exists only here. Because every conversion is a fixed
 * number of minutes, `(n, unit)` round-trips exactly: `fromMinutes` takes the
 * largest unit that divides the stored minutes evenly.
 */

export type IntervalUnit = "hour" | "day" | "week" | "month" | "year";

export interface IntervalUnitSpec {
  id: IntervalUnit;
  /** Shown beside the number in the select. */
  label: string;
  minutes: number;
}

/**
 * A month counts as thirty days and a year as three hundred and sixty-five, so
 * that converting never depends on which month or year it is. Ordered largest
 * first: `fromMinutes` walks it in that order to pick the unit to display.
 */
export const INTERVAL_UNITS: readonly IntervalUnitSpec[] = [
  { id: "year", label: "year(s)", minutes: 525_600 },
  { id: "month", label: "month(s)", minutes: 43_200 },
  { id: "week", label: "week(s)", minutes: 10_080 },
  { id: "day", label: "day(s)", minutes: 1_440 },
  { id: "hour", label: "hour(s)", minutes: 60 },
];

/** Hours are the smallest unit offered, so this is the shortest interval the
 *  form can express and the shortest the backend accepts. */
export const MIN_INTERVAL_MINUTES = 60;

const HOUR = INTERVAL_UNITS[INTERVAL_UNITS.length - 1];

/** The minutes a value means in a unit. */
export function toMinutes(value: number, unit: IntervalUnit): number {
  const spec = INTERVAL_UNITS.find((candidate) => candidate.id === unit);
  if (!spec) return value * HOUR.minutes;
  return value * spec.minutes;
}

/**
 * The value and unit to display for a stored interval.
 *
 * A stored number no unit divides evenly is shown in hours, rounded up: the
 * form only ever writes multiples of a unit, so this is about values written by
 * something else, and refusing to open the dialog would be worse than rounding.
 */
export function fromMinutes(minutes: number): { value: number; unit: IntervalUnit } {
  for (const spec of INTERVAL_UNITS) {
    if (minutes >= spec.minutes && minutes % spec.minutes === 0) {
      return { value: minutes / spec.minutes, unit: spec.id };
    }
  }
  return { value: Math.max(1, Math.ceil(minutes / HOUR.minutes)), unit: HOUR.id };
}

/**
 * A short label for how long until a feed may be fetched again.
 *
 * The jitter of up to a minute that the refresh runner adds is deliberately
 * left out: the reader set an interval, and a one-minute correction would only
 * obscure it.
 */
export function waitLabel(waitMs: number): string {
  const MINUTE = 60_000;
  const HOUR_MS = 60 * MINUTE;
  const DAY = 24 * HOUR_MS;
  if (!Number.isFinite(waitMs) || waitMs <= 0) return "due now";
  if (waitMs < MINUTE) return "in under a minute";
  if (waitMs < HOUR_MS) return `in ${Math.round(waitMs / MINUTE)}m`;
  if (waitMs < 2 * DAY) return `in ${Math.round(waitMs / HOUR_MS)}h`;
  return `in ${Math.round(waitMs / DAY)}d`;
}

/**
 * When a feed may next be fetched, as a short wait, or `null` when it has never
 * been fetched — in which case nothing holds it back.
 */
export function nextFetchLabel(
  lastFetchedAt: string | null,
  minutes: number,
  now: number,
): string | null {
  if (lastFetchedAt === null) return null;
  const stamp = Date.parse(lastFetchedAt);
  if (!Number.isFinite(stamp)) return null;
  return waitLabel(stamp + minutes * 60_000 - now);
}

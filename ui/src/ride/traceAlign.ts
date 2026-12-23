// Historical ride graph alignment (issue 323): the compact 05 Summary and the wide
// `sb-ride-graph` detail face plot power and heart rate over one shared x
// list. Trainer power and strap heart rate are separate 1 Hz sources, so a
// DTO can carry a value for only one channel at a time; uPlot's `spanGaps` is
// false and isolated single points draw no line at all.
//
// Every channel is drawn from its own samples: a null hole between two own
// samples at most `RIDE_TRACE_FILL_GAP_MS` apart is filled linearly, while a
// longer silence stays a hole in that channel only (the live graph's freshness
// rule, `series.ts`: 2 s = twice the 1 Hz sample period). Pure arithmetic —
// no DOM, no chart library.

/** The longest gap inside one channel that a historical graph bridges. */
export const RIDE_TRACE_FILL_GAP_MS = 2_000;

type NullableNumber = number | null | undefined;

function finiteOrNull(value: NullableNumber): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * Return one aligned column for a shared x list: the channel's own values stay
 * untouched, null positions between two own samples at most `maxGapMs` apart
 * become the linear interpolation of those neighbors, and positions outside
 * the channel's own span or across a longer gap stay null.
 */
export function fillRideGaps(
  xsMs: readonly NullableNumber[],
  values: readonly NullableNumber[],
  maxGapMs = RIDE_TRACE_FILL_GAP_MS
): Array<number | null> {
  const out: Array<number | null> = xsMs.map((_, index) => finiteOrNull(values[index]));
  const order: number[] = [];
  for (let index = 0; index < xsMs.length; index += 1) {
    if (finiteOrNull(xsMs[index]) !== null) order.push(index);
  }
  order.sort((a, b) => (xsMs[a] as number) - (xsMs[b] as number) || a - b);
  const own: Array<{ readonly position: number; readonly xMs: number; readonly value: number }> = [];
  for (let position = 0; position < order.length; position += 1) {
    const index = order[position] as number;
    const value = out[index] as number | null;
    if (value === null) continue;
    own.push({ position, xMs: xsMs[index] as number, value });
  }
  for (let k = 1; k < own.length; k += 1) {
    const a = own[k - 1] as { position: number; xMs: number; value: number };
    const b = own[k] as { position: number; xMs: number; value: number };
    const span = b.xMs - a.xMs;
    if (span <= 0 || span > maxGapMs) continue;
    for (let position = a.position + 1; position < b.position; position += 1) {
      const index = order[position] as number;
      const x = xsMs[index] as number;
      out[index] = a.value + ((b.value - a.value) * (x - a.xMs)) / span;
    }
  }
  return out;
}

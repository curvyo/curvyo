// Powers of ten and the decimals of a step, from literals and exact operations only: `10 ** n`
// and `Math.log10` are "implementation-approximated" in ECMAScript, so WebView2 (V8) and
// JavaScriptCore may differ in the last digit, and a stored number must not (ADR vtqk
// decision 7, task 6.4a). A literal is the nearest double to its text; one division of 1 by an
// exact power is correctly rounded.

/** `10^0` to `10^15`, all exact doubles. */
const POW10 = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15] as const;

/** `10^n` for an integer `n` from -15 to 15; throws for another `n`. */
export function pow10(n: number): number {
  if (!Number.isInteger(n) || n < -15 || n > 15) {
    throw new RangeError(`pow10: ${n} is not an integer from -15 to 15`);
  }
  return n >= 0 ? POW10[n] : 1 / POW10[-n];
}

/** The decimals a value on a grid of `step` shows: the smallest `k` with `step >= 10^-k`, plus one,
 * never below 0. The same as `max(0, ceil(-log10(step)) + 1)` without the flip of that formula at
 * an exact power of ten. A step of zero or below shows 16. */
export function decimalsOfStep(step: number): number {
  for (let k = -15; k <= 15; k += 1) {
    if (step >= pow10(-k)) {
      return Math.max(0, k + 1);
    }
  }
  return 16;
}

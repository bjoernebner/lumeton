/**
 * Temperatures in words. The stored share runs from 0 (`Warm 100 %`) over a half (`Neutral`) to 1 (`Cold 100
 * %`); fields use a number from -100 to 100, so `Warm 50 %` is -50 and the share 0.25.
 */

/** `Warm 50 %`, `Neutral` or `Cold 40 %`. */
export function temperatureText(read: number): string {
  // Adding 0 turns -0 into 0.
  const whole = Math.round(read) + 0;
  if (whole === 0) return 'Neutral';
  return whole < 0 ? `Warm ${-whole} %` : `Cold ${whole} %`;
}

/** Beside a slider: `W 50`, `N` or `C 40`. */
export function temperatureShortText(read: number): string {
  const whole = Math.round(read) + 0;
  if (whole === 0) return 'N';
  return whole < 0 ? `W ${-whole}` : `C ${whole}`;
}

/** Accepts `warm 50`, `w50`, `Cold 40 %`, `neutral` or a signed number. Null for anything else. */
export function typedTemperature(text: string): number | null {
  const spoken = text.replace(/[\s%]/g, '').toLowerCase();
  if (spoken === '') return null;
  if ('neutral'.startsWith(spoken)) return 0;
  const worded = /^(warm|w|cold|c)(\d+(?:[.,]\d+)?)$/.exec(spoken);
  if (worded) {
    const amount = Number(worded[2]?.replace(',', '.'));
    return worded[1]?.startsWith('w') ? -amount : amount;
  }
  const bare = /^[+-]?\d+(?:[.,]\d+)?$/.test(spoken) ? Number(spoken.replace(',', '.')) : NaN;
  return Number.isFinite(bare) ? bare : null;
}

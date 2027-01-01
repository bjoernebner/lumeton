export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function clamp01(share: number): number {
  return clamp(share, 0, 1);
}

/** For example a color channel. */
export function byteOfShare(share: number): number {
  return Math.round(clamp01(share) * 255);
}

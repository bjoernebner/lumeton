/**
 * Rounds to whole pixels of the screen, because between two of them text gets soft. At 125 % a pixel of the
 * screen is not a whole pixel of the page.
 */
export function onPixel(px: number): number {
  return Math.round(px * devicePixelRatio) / devicePixelRatio;
}

import { clamp01 } from '../../lib/clamp';

/** In CSS pixels of the timeline. */
export interface WaveformView {
  /** The second of the audio file at a pixel. Not linear, because the timeline runs in beats. */
  audioSecondsAt: (timelinePx: number) => number;
  durationSeconds: number;
  /** The first visible pixel of the timeline. */
  viewLeft: number;
  viewWidth: number;
}

/**
 * Paints the visible part of the waveform. The canvas is only as wide as the view and moves by transform,
 * because Chromium limits the size of a canvas and a zoom step then paints only one screen. The columns lie
 * on whole pixels of the timeline, so the peaks do not shift during a scroll.
 */
export function paintAudioWaveform(
  canvas: HTMLCanvasElement,
  peaks: readonly number[],
  view: WaveformView,
  cssHeight: number,
): void {
  if (peaks.length === 0 || view.durationSeconds <= 0) return;

  const dpr = Math.max(1, window.devicePixelRatio || 1);
  // One more column for the fraction at the right edge.
  const w = Math.max(1, Math.ceil(view.viewWidth) + 1);
  const h = Math.max(1, Math.floor(cssHeight));
  if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
    canvas.width = Math.floor(w * dpr);
    canvas.height = Math.floor(h * dpr);
    canvas.style.width = `${w}px`;
    canvas.style.height = `${h}px`;
  }
  const first = Math.floor(view.viewLeft);
  canvas.style.transform = `translateX(${first}px)`;

  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);

  const mid = h * 0.5;
  const amp = h * 0.42;
  const css = getComputedStyle(canvas);
  ctx.fillStyle = css.getPropertyValue('--ui-ink-faint').trim();
  const peakAt = (seconds: number) => (seconds / view.durationSeconds) * peaks.length;

  let drawnFrom: number | null = null;
  let drawnTo = 0;
  /** Half the height of each drawn column. */
  const halves: number[] = [];
  // The maximum keeps short loud hits visible when many peaks share a pixel.
  for (let column = 0; column < w; column++) {
    const from = Math.floor(peakAt(view.audioSecondsAt(first + column)));
    const to = Math.floor(peakAt(view.audioSecondsAt(first + column + 1)));
    if (to <= 0 || from >= peaks.length) continue;
    drawnFrom ??= column;
    drawnTo = column + 1;
    let peak = 0;
    for (let i = Math.max(0, from); i < Math.min(peaks.length, Math.max(from + 1, to)); i++) {
      peak = Math.max(peak, peaks[i] ?? 0);
    }
    const half = clamp01(peak) * amp;
    halves.push(half < 0.5 ? 0 : half);
  }
  if (drawnFrom === null) return;
  fillWave(ctx, drawnFrom, mid, halves);

  ctx.strokeStyle = css.getPropertyValue('--ui-print-line').trim();
  ctx.beginPath();
  ctx.moveTo(drawnFrom, mid);
  ctx.lineTo(drawnTo, mid);
  ctx.stroke();
}

/**
 * One outline around all columns. At a display scale such as 125 % a column ends inside a pixel, so columns
 * filled one by one would leave a dark seam between them.
 */
function fillWave(
  ctx: CanvasRenderingContext2D,
  left: number,
  mid: number,
  halves: readonly number[],
): void {
  ctx.beginPath();
  halves.forEach((half, i) => {
    ctx.lineTo(left + i, mid - half);
    ctx.lineTo(left + i + 1, mid - half);
  });
  const right = left + halves.length;
  halves.toReversed().forEach((half, i) => {
    ctx.lineTo(right - i, mid + half);
    ctx.lineTo(right - i - 1, mid + half);
  });
  ctx.fill();
}

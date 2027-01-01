import { useCallback, useEffect, useLayoutEffect, useRef } from 'react';
import { useElementSize } from '../../hooks/useElementSize';
import { clamp } from '../../lib/clamp';
import { rgbCss } from '../../lib/lightColor';
import {
  EFFECT_PREVIEW_COLUMNS,
  MOTION_PREVIEW_COLUMNS,
  type EffectPreviewSource,
  type EffectPreviewView,
  type Motion,
} from '../../protocol/wireTypes';
import { useLiveStoreApi } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { previewSourceKey, useClipPreviewTitle, usePreviewedEffect } from './usePreviewedEffect';

/** In px. */
const CELL_GAP = 2;
/** In px. */
const DOT_INSET = 3;
/** In px. */
const DOT_MAX_R = 4;
/** Enlarges small movements around the middle. */
const MOTION_LOG_SCALE = 30;
const TRAIL_MS = 1000;
/** Drawn on top of each other, each shorter than the one before. */
const TRAIL_LAYERS = 8;
const TRAIL_LAYER_OPACITY = 0.14;
const TRAIL_WIDTH = 2;

interface TrailStep {
  readonly at: number;
  readonly view: EffectPreviewView;
}

/** False while the frame still shows the effect from before. */
function samePreviewSource(view: EffectPreviewView, source: EffectPreviewSource): boolean {
  return previewSourceKey(view.effect) === previewSourceKey(source);
}

/**
 * The previewed effect on a fixed grid, whatever the groups hold: an area takes the whole grid, a line its
 * middle row or column, a point one cell. A selected clip is shown in its mode. A Generic effect is drawn as
 * bars, because its values say nothing about light. The canvas is painted directly from the live frames,
 * without a render.
 */
export function EffectPreview() {
  const previewed = usePreviewedEffect(useUiStore((s) => s.hoveredEffect));
  const title = useClipPreviewTitle(previewed);
  const boxRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { width, height } = useElementSize(boxRef);
  const live = useLiveStoreApi();
  const trailRef = useRef<readonly TrailStep[]>([]);

  const paint = useCallback(
    (frame: EffectPreviewView | null) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const view = previewed && frame && samePreviewSource(frame, previewed) ? frame : null;
      const now = performance.now();
      trailRef.current = view ? withStep(trailRef.current, view, now) : [];
      paintCells(canvas, view, trailRef.current, now);
    },
    [previewed],
  );

  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    paint(live.getState().effectPreview);
  }, [width, height, live, paint]);

  useEffect(
    () =>
      live.subscribe((state, before) => {
        if (state.effectPreview !== before.effectPreview) paint(state.effectPreview);
      }),
    [live, paint],
  );

  return (
    <div ref={boxRef} className="effect-preview" title={title}>
      <canvas ref={canvasRef} style={{ width, height }} aria-label="Effect preview" />
    </div>
  );
}

/** The same for every form of a type. */
function cellSize(view: EffectPreviewView, width: number, height: number): number {
  const fit = (length: number, count: number) => (length - (count - 1) * CELL_GAP) / count;
  const grid = 'motion' in view.cells ? MOTION_PREVIEW_COLUMNS : EFFECT_PREVIEW_COLUMNS;
  return Math.floor(Math.min(fit(width, grid), fit(height, grid)));
}

/** Without the steps that have faded. Always empty unless it is a Motion. */
function withStep(
  trail: readonly TrailStep[],
  view: EffectPreviewView,
  now: number,
): readonly TrailStep[] {
  if (!('motion' in view.cells)) return [];
  const last = trail.at(-1)?.view;
  if (last === view) return trail;
  const goesOn =
    last !== undefined &&
    previewSourceKey(last.effect) === previewSourceKey(view.effect) &&
    last.form === view.form &&
    last.columns === view.columns;
  const kept = goesOn ? trail.filter((step) => now - step.at < TRAIL_MS) : [];
  return [...kept, { at: now, view }];
}

/** Centered in the canvas. */
function paintCells(
  canvas: HTMLCanvasElement,
  view: EffectPreviewView | null,
  trail: readonly TrailStep[],
  now: number,
) {
  const g = canvas.getContext('2d');
  if (!g) return;
  const ratio = window.devicePixelRatio || 1;
  g.setTransform(ratio, 0, 0, ratio, 0, 0);
  const width = canvas.width / ratio;
  const height = canvas.height / ratio;
  g.clearRect(0, 0, width, height);
  if (!view) return;
  const cells = cellValues(view);
  const columns = view.columns;
  const rows = Math.max(1, Math.ceil(cells.length / columns));
  const cell = cellSize(view, width, height);
  if (cell <= 0) return;
  const step = cell + CELL_GAP;
  const left = Math.round((width - (columns * step - CELL_GAP)) / 2);
  const top = Math.round((height - (rows * step - CELL_GAP)) / 2);
  const style = getComputedStyle(canvas);
  const empty = style.getPropertyValue('--ui-panel-raised').trim();
  const ink = style.getPropertyValue('--ui-ink').trim();
  const corner = (index: number) => ({
    x: left + (index % columns) * step,
    y: top + Math.floor(index / columns) * step,
  });
  g.fillStyle = empty;
  cells.forEach((_, index) => {
    const { x, y } = corner(index);
    g.fillRect(x, y, cell, cell);
  });
  /** Pan to the right, tilt up. */
  const dotAt = (index: number, aim: Motion) => {
    const { x, y } = corner(index);
    const reach = cell / 2 - DOT_INSET;
    return {
      x: x + cell / 2 + fromMiddle(aim.pan) * reach,
      y: y + cell / 2 - fromMiddle(aim.tilt) * reach,
    };
  };
  g.strokeStyle = ink;
  g.lineWidth = TRAIL_WIDTH;
  g.lineJoin = 'round';
  g.globalAlpha = TRAIL_LAYER_OPACITY;
  for (let layer = 1; layer <= TRAIL_LAYERS; layer++) {
    const steps = trail.filter((step) => now - step.at < (TRAIL_MS * layer) / TRAIL_LAYERS);
    g.beginPath();
    cells.forEach((_, index) => {
      let drawing = false;
      for (const { view: past } of steps) {
        const aim = 'motion' in past.cells ? past.cells.motion[index] : null;
        if (!aim) {
          drawing = false;
          continue;
        }
        const dot = dotAt(index, aim);
        if (drawing) g.lineTo(dot.x, dot.y);
        else g.moveTo(dot.x, dot.y);
        drawing = true;
      }
    });
    g.stroke();
  }
  cells.forEach((value, index) => {
    const { x, y } = corner(index);
    g.globalAlpha = 1;
    if (value === null) return;
    switch (value.kind) {
      case 'dim':
        g.globalAlpha = value.level;
        g.fillStyle = ink;
        g.fillRect(x, y, cell, cell);
        return;
      case 'generic': {
        const bar = Math.round(value.level * cell);
        g.fillStyle = ink;
        g.fillRect(x, y + cell - bar, cell, bar);
        return;
      }
      case 'color':
        g.fillStyle = value.css;
        g.fillRect(x, y, cell, cell);
        return;
      case 'motion': {
        const dot = dotAt(index, value.aim);
        g.fillStyle = ink;
        g.beginPath();
        g.arc(dot.x, dot.y, clamp(cell * 0.1, 1.5, DOT_MAX_R), 0, Math.PI * 2);
        g.fill();
        return;
      }
    }
  });
  g.globalAlpha = 1;
}

/** -1 to 1 with 0 in the middle, on a log scale, because most movements stay near the middle. */
function fromMiddle(share: number): number {
  const linear = clamp(share * 2 - 1, -1, 1);
  const scaled = Math.log1p(MOTION_LOG_SCALE * Math.abs(linear)) / Math.log1p(MOTION_LOG_SCALE);
  return Math.sign(linear) * scaled;
}

type CellValue =
  | { kind: 'dim'; level: number }
  | { kind: 'generic'; level: number }
  | { kind: 'color'; css: string }
  | { kind: 'motion'; aim: Motion };

function cellValues(view: EffectPreviewView): readonly (CellValue | null)[] {
  const cells = view.cells;
  if ('dim' in cells) {
    return cells.dim.map((level) => (level === null ? null : { kind: 'dim', level }));
  }
  if ('generic' in cells) {
    return cells.generic.map((level) => (level === null ? null : { kind: 'generic', level }));
  }
  if ('color' in cells) {
    return cells.color.map((light) =>
      light === null ? null : { kind: 'color', css: rgbCss(light) },
    );
  }
  return cells.motion.map((aim) => (aim === null ? null : { kind: 'motion', aim }));
}

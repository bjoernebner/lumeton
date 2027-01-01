import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
} from 'react';
import { observeSize } from '../../hooks/observeSize';
import { ShortcutLayer, isTypingTarget, useShortcut } from '../../keyboard/shortcuts';
import { isZoomWheel } from '../../lib/commandKey';
import { KEY_COMMANDS, isKeyCommand } from '../../lib/keyCommands';
import { GRAPH_ZOOM, clampZoomPct, type ZoomRange } from '../../lib/viewZoom';
import { useUiStore } from '../../state/uiStore';
import { fitGraph } from './fitGraph';
import {
  NODE_H_FALLBACK,
  NODE_W,
  OUTPUT_ROOM,
  OVERVIEW_BELOW_PCT,
  OVERVIEW_UNTIL_PCT,
  overviewZoomFloor,
  type GraphZoom,
  type PlacedCard,
  type Point,
} from './nodeEditorGeometry';

const NO_ORIGIN: Point = { x: 0, y: 0 };

/** Switches to overview cards below 88 % and back from 92 %. */
export function useGraphZoom(): GraphZoom {
  const pct = useUiStore((s) => s.graphZoomPct);
  const [overview, setOverview] = useState(() => pct < OVERVIEW_BELOW_PCT);
  const next = overview ? pct < OVERVIEW_UNTIL_PCT : pct < OVERVIEW_BELOW_PCT;
  // Setting state during the render is the way React documents for derived state.
  if (next !== overview) setOverview(next);
  return useMemo(() => ({ pct, overview: next }), [pct, next]);
}

/**
 * The scroll position and zoom of the canvas. Zooming out stops before overview cards get too close
 * (`overviewZoomFloor`).
 *
 * `origin` is the start of the world on the canvas in screen px. `fit` moves it instead of scrolling, so it
 * needs no extra room and shows no scrollbars. It only changes with `fit`, so nothing jumps during edits,
 * except that it gives way when a card would be hidden.
 */
export function useGraphCamera({
  canvasRef,
  cards,
  outputHeight,
  selectedNodeId,
  pointerHeld,
}: {
  canvasRef: RefObject<HTMLDivElement | null>;
  /** As published or just dropped, not as dragged. */
  cards: readonly PlacedCard[];
  /** In screen px. */
  outputHeight: number;
  selectedNodeId: string | null;
  /** A node selected by the pointer must not move the view. */
  pointerHeld: boolean;
}) {
  const zoomPct = useUiStore((s) => s.graphZoomPct);
  const setZoomPct = useUiStore((s) => s.setGraphZoomPct);
  const zoomScale = zoomPct / 100;
  const [viewportSize, setViewportSize] = useState({ w: 800, h: 420 });
  const [framedOrigin, setFramedOrigin] = useState<Point>(NO_ORIGIN);
  const origin = useMemo(() => {
    if (cards.length === 0) return framedOrigin;
    const x = Math.max(framedOrigin.x, -Math.min(...cards.map(({ at }) => at.x)) * zoomScale);
    const y = Math.max(framedOrigin.y, -Math.min(...cards.map(({ at }) => at.y)) * zoomScale);
    return x === framedOrigin.x && y === framedOrigin.y ? framedOrigin : { x, y };
  }, [cards, framedOrigin, zoomScale]);
  const zoomRange = useMemo(
    (): ZoomRange => ({ min: overviewZoomFloor(cards), max: GRAPH_ZOOM.max }),
    [cards],
  );

  const clientToWorld = useCallback(
    (clientX: number, clientY: number): Point => {
      const el = canvasRef.current;
      if (!el) return { x: 0, y: 0 };
      const rect = el.getBoundingClientRect();
      return {
        x: (clientX - rect.left + el.scrollLeft - origin.x) / zoomScale,
        y: (clientY - rect.top + el.scrollTop - origin.y) / zoomScale,
      };
    },
    [canvasRef, zoomScale, origin],
  );

  const worldToClient = useCallback(
    (at: Point): Point => {
      const el = canvasRef.current;
      if (!el) return at;
      const rect = el.getBoundingClientRect();
      return {
        x: rect.left + origin.x + at.x * zoomScale - el.scrollLeft,
        y: rect.top + origin.y + at.y * zoomScale - el.scrollTop,
      };
    },
    [canvasRef, zoomScale, origin],
  );

  const measure = useCallback(() => {
    const el = canvasRef.current;
    if (!el) return;
    // `clientWidth` rounds up at a display scale such as 125 %. The world would then be a little too large, and
    // the scrollbars would come and go without end.
    const box = el.getBoundingClientRect();
    const w = Math.floor(box.width) - (el.offsetWidth - el.clientWidth);
    const h = Math.floor(box.height) - (el.offsetHeight - el.clientHeight);
    setViewportSize((old) => (old.w === w && old.h === h ? old : { w, h }));
  }, [canvasRef]);
  // When the view shrinks, the world is too large for a moment, so the first measurement includes scrollbars.
  // Measured again once the world has its new size and they are gone.
  useLayoutEffect(measure, [measure, viewportSize]);
  useLayoutEffect(() => {
    const el = canvasRef.current;
    return el ? observeSize([el], measure) : undefined;
  }, [canvasRef, measure]);

  const fit = useCallback(() => {
    const el = canvasRef.current;
    if (!el) return;
    // Without scrollbars, because the fit removes them.
    const canvas = { w: el.offsetWidth, h: el.offsetHeight };
    const { pct, origin: next } = fitGraph(cards, canvas, outputHeight, zoomRange.min);
    setZoomPct(pct);
    setFramedOrigin((before) => (before.x === next.x && before.y === next.y ? before : next));
    // The new size only applies after the next render, so scroll back then.
    requestAnimationFrame(() => {
      el.scrollLeft = 0;
      el.scrollTop = 0;
    });
  }, [canvasRef, cards, outputHeight, setZoomPct, zoomRange]);

  /** Keeps the point under the pointer in place. */
  const zoomAt = useCallback(
    (pct: number, clientX: number, clientY: number) => {
      const el = canvasRef.current;
      if (!el) return;
      const before = clientToWorld(clientX, clientY);
      const nextPct = clampZoomPct(pct, GRAPH_ZOOM);
      const nextScale = nextPct / 100;
      setZoomPct(nextPct);
      requestAnimationFrame(() => {
        const rect = el.getBoundingClientRect();
        el.scrollLeft = Math.max(0, origin.x + before.x * nextScale - (clientX - rect.left));
        el.scrollTop = Math.max(0, origin.y + before.y * nextScale - (clientY - rect.top));
      });
    },
    [canvasRef, clientToWorld, setZoomPct, origin],
  );

  // Once after opening, one frame later so that the cards exist.
  const framed = useRef(false);
  useLayoutEffect(() => {
    if (framed.current) return;
    framed.current = true;
    requestAnimationFrame(() => fit());
  }, [fit]);

  useShortcut(ShortcutLayer.center, (e) => {
    if (!isKeyCommand(e, KEY_COMMANDS.fitGraph) || isTypingTarget(e.target)) return false;
    fit();
    return true;
  });

  useEffect(() => {
    const el = canvasRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!isZoomWheel(e)) return;
      e.preventDefault();
      const wanted = zoomPct * (e.deltaY < 0 ? 1.1 : 1 / 1.1);
      // The zoom may already be below the limit after cards were moved together. Then it can only get larger.
      const nextPct = clampZoomPct(wanted, {
        min: Math.min(zoomRange.min, zoomPct),
        max: zoomRange.max,
      });
      if (nextPct !== zoomPct) zoomAt(nextPct, e.clientX, e.clientY);
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [canvasRef, zoomPct, zoomAt, zoomRange]);

  /** So each selection scrolls only once. */
  const shownNodeId = useRef<string | null>(null);
  // Shows a newly selected node, but not one selected by the pointer, because it would jump away from a drag.
  useEffect(() => {
    if (selectedNodeId === null) shownNodeId.current = null;
    const el = canvasRef.current;
    const shown = cards.find(({ card }) => card.id === selectedNodeId);
    if (!el || !shown || shownNodeId.current === shown.card.id) return;
    shownNodeId.current = shown.card.id;
    if (pointerHeld) return;
    const { x, y } = shown.at;
    const margin = 24;
    const sx = origin.x + x * zoomScale;
    const sy = origin.y + y * zoomScale;
    const sw = NODE_W * zoomScale;
    const sh = NODE_H_FALLBACK * zoomScale;
    let left = el.scrollLeft;
    let top = el.scrollTop;
    if (sx < left + margin) left = Math.max(0, sx - margin);
    const right = el.clientWidth - OUTPUT_ROOM;
    if (sx + sw > el.scrollLeft + right - margin) left = sx + sw + margin - right;
    if (sy < top + margin) top = Math.max(0, sy - margin);
    if (sy + sh > el.scrollTop + el.clientHeight - margin) top = sy + sh + margin - el.clientHeight;
    if (left !== el.scrollLeft || top !== el.scrollTop) {
      el.scrollLeft = left;
      el.scrollTop = top;
    }
  }, [canvasRef, cards, selectedNodeId, zoomScale, origin, pointerHeld]);

  return { viewportSize, origin, clientToWorld, worldToClient, fit, zoomAt };
}

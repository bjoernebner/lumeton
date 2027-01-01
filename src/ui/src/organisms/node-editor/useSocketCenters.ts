import { useLayoutEffect, useState, type RefObject } from 'react';
import type { GraphCard } from '../../show/effectGraph';
import type { Point } from './nodeEditorGeometry';

/** `cardId:in:pin` or `cardId:out:pin` */
type PinKey = string;

/**
 * Measures the centers of all sockets in world coordinates, i.e. screen px divided by the zoom. The rail and
 * the Output do not move with the canvas, so their sockets change with every scroll and resize.
 */
type PinCenters = Record<PinKey, Point>;

export function useSocketCenters({
  worldRef,
  railRef,
  outputRef,
  cards,
  zoomScale,
  selectedNodeId,
  draggingNodeId,
  pendingPos,
  scrollTick,
  worldOrigin,
  railTops,
  viewportSize,
}: {
  worldRef: RefObject<HTMLDivElement | null>;
  railRef: RefObject<HTMLDivElement | null>;
  outputRef: RefObject<HTMLDivElement | null>;
  cards: readonly GraphCard[];
  zoomScale: number;
  selectedNodeId: string | null;
  draggingNodeId: string | null;
  pendingPos: Readonly<Record<string, Point>>;
  scrollTick: number;
  /** A change moves the sockets of the rail. */
  worldOrigin: Point;
  /** A new object when a Control moves. */
  railTops: unknown;
  /** A change moves the Output. */
  viewportSize: unknown;
}): PinCenters {
  const [pinCenters, setPinCenters] = useState<PinCenters>({});

  useLayoutEffect(() => {
    const world = worldRef.current;
    if (!world) return;
    const scale = zoomScale > 0 ? zoomScale : 1;
    const measure = () => {
      const wRect = world.getBoundingClientRect();
      const next: PinCenters = {};
      const sockets = [
        ...world.querySelectorAll<HTMLElement>('[data-pin-key]'),
        ...(railRef.current?.querySelectorAll<HTMLElement>('[data-pin-key]') ?? []),
        ...(outputRef.current?.querySelectorAll<HTMLElement>('[data-pin-key]') ?? []),
      ];
      for (const el of sockets) {
        const key = el.dataset.pinKey;
        if (!key) continue;
        const r = el.getBoundingClientRect();
        next[key] = {
          x: (r.left - wRect.left + r.width / 2) / scale,
          y: (r.top - wRect.top + r.height / 2) / scale,
        };
      }
      // The same object means no render.
      setPinCenters((prev) => (samePins(prev, next) ? prev : next));
    };
    measure();
    const raf = requestAnimationFrame(measure);
    return () => cancelAnimationFrame(raf);
  }, [
    worldRef,
    railRef,
    outputRef,
    cards,
    zoomScale,
    selectedNodeId,
    draggingNodeId,
    pendingPos,
    scrollTick,
    worldOrigin,
    railTops,
    viewportSize,
  ]);

  return pinCenters;
}

function samePins(a: PinCenters, b: PinCenters): boolean {
  const keys = Object.keys(b);
  if (Object.keys(a).length !== keys.length) return false;
  return keys.every((key) => a[key]?.x === b[key]?.x && a[key]?.y === b[key]?.y);
}

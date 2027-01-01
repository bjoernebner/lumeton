import { useState, type PointerEvent } from 'react';
import { holdsCommandKey } from '../../lib/commandKey';
import { stepWithRoom, type KeyMove } from '../../lib/curveKeys';
import { passedDragThreshold } from '../../lib/dragThreshold';
import type { AutomationKey } from '../../protocol/wireTypes';
import { fittedLaneValue, type ClipCurveLane } from '../../show/clipCurves';
import { commands } from '../../state/commands';
import { lockStopsDrag } from '../../state/lock';
import type { CurveSpot } from '../../state/uiSlices/curvesSlice';
import { useUiStore } from '../../state/uiStore';
import { pointIn, type CurvePlot, type Point } from './curvePlot';

/** The index identifies the key. */
export type PlacedKey = AutomationKey<number> & { index: number };

/** In content beats. */
export interface BeatStretch {
  a: number;
  b: number;
}

/** What a press on the curve has started. */
type CurveGesture = { pointerId: number } & (
  | { kind: 'press'; keyIndex: number; from: Point }
  | { kind: 'move'; keyIndex: number; beat: number; value: number }
  | { kind: 'frame'; from: Point; to: Point; moving: boolean; adds: boolean }
  | ({ kind: 'stretch' } & BeatStretch)
);

/** Anything shorter counts as a click. */
const SHAPE_MIN_BEATS = 0.24;

export function frameBox(from: Point, to: Point) {
  return {
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    width: Math.abs(to.x - from.x),
    height: Math.abs(to.y - from.y),
  };
}

/**
 * The pointer on a curve. On a key a drag moves all selected keys, a click selects only that one, and Ctrl
 * adds or removes it. Beside the curve a drag selects the keys in a frame, a click sets the paste mark, and
 * Shift with a drag picks a stretch for a shape (`onStretch`).
 */
export function useCurveGesture({
  spot,
  lane,
  plot,
  keys,
  shownKeys,
  pickedKeys,
  onStretch,
}: {
  spot: CurveSpot;
  lane: ClipCurveLane;
  plot: CurvePlot;
  keys: readonly AutomationKey<number>[];
  shownKeys: readonly PlacedKey[];
  pickedKeys: readonly number[];
  onStretch: (stretch: BeatStretch) => void;
}) {
  const [gesture, setGesture] = useState<CurveGesture | null>(null);
  const selectKeys = useUiStore((s) => s.selectKeys);
  const setPasteMark = useUiStore((s) => s.setPasteMark);
  const pick = (indexes: readonly number[]) => selectKeys({ ...spot, indexes });

  /**
   * The grabbed key follows the pointer and the others move by the same amount. All of them stop at the first
   * beat of the plot and at a beat that already has two keys.
   */
  const movesTo = (keyIndex: number, to: { beat: number; value: number }): KeyMove[] => {
    const grabbed = keys[keyIndex];
    if (!grabbed) return [];
    const group = pickedKeys.includes(keyIndex) ? pickedKeys : [keyIndex];
    const step = stepWithRoom(keys, group, to.beat - grabbed.beat, plot.firstBeat);
    const rise = to.value - grabbed.value;
    return group.flatMap((index) => {
      const key = keys[index];
      if (!key) return [];
      const value = index === keyIndex ? to.value : fittedLaneValue(lane, key.value + rise);
      return [{ index, beat: key.beat + step, value }];
    });
  };

  /** With Ctrl the keys in the frame are added, or removed if all of them were selected. */
  const keysInFrame = (from: Point, to: Point, adds: boolean): number[] => {
    const { x, y, width, height } = frameBox(from, to);
    const framed = shownKeys
      .filter((key) => {
        const at = plot.pointOf(key);
        return at.x >= x && at.x <= x + width && at.y >= y && at.y <= y + height;
      })
      .map((key) => key.index);
    if (!adds) return framed;
    return framed.every((index) => pickedKeys.includes(index))
      ? pickedKeys.filter((index) => !framed.includes(index))
      : [...new Set([...pickedKeys, ...framed])];
  };

  const pressGround = (e: PointerEvent<SVGSVGElement>) => {
    if (e.button !== 0) return;
    const { pointerId } = e;
    const from = pointIn(e.currentTarget, e);
    e.currentTarget.setPointerCapture(pointerId);
    if (e.shiftKey) {
      e.preventDefault();
      e.stopPropagation();
      selectKeys(null);
      const { beat } = plot.keyAt(from);
      setGesture({ pointerId, kind: 'stretch', a: beat, b: beat });
      return;
    }
    const adds = holdsCommandKey(e);
    setGesture({ pointerId, kind: 'frame', from, to: from, moving: false, adds });
  };

  const pressKey = (e: PointerEvent<SVGRectElement>, keyIndex: number) => {
    const picked = pickedKeys.includes(keyIndex);
    if (holdsCommandKey(e)) {
      pick(picked ? pickedKeys.filter((index) => index !== keyIndex) : [...pickedKeys, keyIndex]);
      return;
    }
    if (!picked) pick([keyIndex]);
    const from = { x: e.clientX, y: e.clientY };
    setGesture({ pointerId: e.pointerId, kind: 'press', keyIndex, from });
    // On the key, so a double-click reaches it.
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: PointerEvent<SVGSVGElement>) => {
    if (gesture?.pointerId !== e.pointerId) return;
    // Only the element that captured the pointer.
    if (!(e.target instanceof Element && e.target.hasPointerCapture(e.pointerId))) return;
    const at = pointIn(e.currentTarget, e);
    switch (gesture.kind) {
      case 'press': {
        const { keyIndex, from } = gesture;
        if (!passedDragThreshold(e.clientX - from.x, e.clientY - from.y)) return;
        // While locked keys do not move.
        const starts = !lockStopsDrag();
        const { pointerId } = e;
        setGesture(starts ? { pointerId, kind: 'move', keyIndex, ...plot.keyAt(at) } : null);
        return;
      }
      case 'move':
        setGesture({ ...gesture, ...plot.keyAt(at) });
        return;
      case 'frame': {
        const { from } = gesture;
        const far = passedDragThreshold(at.x - from.x, at.y - from.y);
        setGesture({ ...gesture, to: at, moving: gesture.moving || far });
        return;
      }
      case 'stretch':
        setGesture({ ...gesture, b: plot.keyAt(at).beat });
    }
  };

  const onPointerUp = (e: PointerEvent<SVGSVGElement>) => {
    if (gesture?.pointerId !== e.pointerId) return;
    setGesture(null);
    // Read again, because the last move may not have rendered.
    const at = pointIn(e.currentTarget, e);
    switch (gesture.kind) {
      case 'press':
        pick([gesture.keyIndex]);
        return;
      case 'move': {
        const moves = movesTo(gesture.keyIndex, plot.keyAt(at));
        commands.moveAutomationKeys(spot.trackId, spot.clipId, spot.laneId, moves);
        return;
      }
      case 'frame':
        if (gesture.moving) pick(keysInFrame(gesture.from, gesture.to, gesture.adds));
        else setPasteMark({ ...spot, clipBeat: plot.clipBeatAt(at.x) });
        return;
      case 'stretch': {
        const end = plot.keyAt(at).beat;
        const a = Math.min(gesture.a, end);
        const b = Math.max(gesture.a, end);
        if (b - a >= SHAPE_MIN_BEATS) onStretch({ a, b });
      }
    }
  };

  return {
    gesture,
    /** Empty while no key is dragged. */
    moves: gesture?.kind === 'move' ? movesTo(gesture.keyIndex, gesture) : [],
    pressGround,
    pressKey,
    handlers: { onPointerMove, onPointerUp },
  };
}

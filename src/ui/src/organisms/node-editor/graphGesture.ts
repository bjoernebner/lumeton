import type { GraphWire, PinEnd } from '../../show/effectGraph';
import type { Point } from './nodeEditorGeometry';

/** The current pointer gesture. It is only `armed` after the drag distance, so clicks stay clicks. */
export type GraphGesture = {
  pointerId: number;
  /** In screen px. */
  startClient: Point;
  armed: boolean;
} & (
  | { kind: 'pan'; startScroll: Point }
  | {
      kind: 'marquee';
      /** In the world. */
      start: Point;
      current: Point;
      /** With Ctrl. */
      toggles: boolean;
    }
  | {
      kind: 'moveCards';
      /** By card id, on the canvas. */
      origins: ReadonlyMap<string, Point>;
      /** This card snaps to the grid. */
      grabbedId: string;
      /** In screen px. */
      delta: Point;
      /** By pin key. Lets the other wires stay in place during the drag. */
      restingSockets: Readonly<Record<string, Point>>;
    }
  | { kind: 'sortControl'; nodeId: string; deltaY: number }
  | {
      kind: 'wire';
      from: PinEnd;
      /** Set if the drag started at a wired input. */
      detached: GraphWire | null;
      /** In the world. */
      current: Point;
    }
  /** A wire drawn from an input back to a result. */
  | { kind: 'wireBack'; into: PinEnd; current: Point }
);

export type CardMove = Extract<GraphGesture, { kind: 'moveCards' }>;

import type { Direction } from '../protocol/wireTypes';

/** On a box of 12 x 10. */
const DIRECTION_PATHS: Record<Direction, readonly string[]> = {
  forward: ['M1 5 H10.5', 'M7.5 2 L10.5 5 L7.5 8'],
  reverse: ['M11 5 H1.5', 'M4.5 2 L1.5 5 L4.5 8'],
  centerOut: ['M1 5 H11', 'M3.5 2.5 L1 5 L3.5 7.5', 'M8.5 2.5 L11 5 L8.5 7.5'],
  edgesIn: ['M0.5 5 H4.5', 'M7.5 5 H11.5', 'M2.5 2.5 L5 5 L2.5 7.5', 'M9.5 2.5 L7 5 L9.5 7.5'],
};

/** Which way a clip runs along an axis. */
export function DirectionGlyph({ direction }: { direction: Direction }) {
  return (
    <svg className="direction-glyph" viewBox="0 0 12 10" width="12" height="10" aria-hidden>
      {DIRECTION_PATHS[direction].map((d) => (
        <path key={d} d={d} />
      ))}
    </svg>
  );
}

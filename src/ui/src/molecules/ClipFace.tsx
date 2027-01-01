import type { ReactNode } from 'react';
import { cx } from '../lib/cx';
import type { Clip } from '../protocol/wireTypes';

export type ClipFaceShape = Pick<Clip, 'length' | 'fadeIn' | 'fadeOut'>;

/**
 * A clip in the timeline: a field in the color of the track, with the fades cut in as slopes and the name
 * between them. When the clip starts left of the view, the name sticks to the visible edge. It fills its
 * parent and ignores the pointer.
 */
export function ClipFace({
  clip,
  name,
  color,
  beatPx,
  height,
  silent,
  overridden,
  trail,
}: {
  clip: ClipFaceShape;
  name: string;
  color: string;
  beatPx: number;
  height: number;
  silent: boolean;
  /** A perform clip plays on the track instead. */
  overridden: boolean;
  /** Follows the name and takes the pointer, e.g. the curve key of an unfolded block. */
  trail?: ReactNode;
}) {
  const w = clip.length * beatPx;
  const fadeIn = clip.fadeIn * beatPx;
  const fadeOut = clip.fadeOut * beatPx;
  return (
    <div
      className={cx('clip-face', silent && 'silent', overridden && 'overridden')}
      style={{ ['--clip-color' as string]: overridden ? 'var(--ui-control-auto)' : color }}
    >
      <div
        className="clip-face-field"
        style={{ clipPath: `polygon(0 100%, ${fadeIn}px 0, ${w - fadeOut}px 0, 100% 100%)` }}
      />
      <svg className="clip-face-lines" width={w} height={height} aria-hidden>
        {fadeIn > 0 && <line className="clip-face-slope" x1={0} y1={height} x2={fadeIn} y2={0} />}
        {fadeOut > 0 && (
          <line className="clip-face-slope" x1={w - fadeOut} y1={0} x2={w} y2={height} />
        )}
      </svg>
      <span className="clip-face-name" style={{ left: fadeIn, right: fadeOut }}>
        <span className="clip-face-name-pin">
          <span className="shortens">{name}</span>
          {trail}
        </span>
      </span>
    </div>
  );
}

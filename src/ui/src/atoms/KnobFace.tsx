import { cx } from '../lib/cx';

/**
 * `center` fills from the top to the side the knob is turned to (`share` 0 to 1). `detents` also rests at the
 * top and has `count` steps. `level` fills from the start, like a fader.
 */
export type KnobFaceShape =
  | { kind: 'center'; share: number }
  | { kind: 'detents'; count: number; index: number }
  | { kind: 'level'; share: number };

/** In px. Two sets instead of scaling, so the strokes of the small one stay crisp. */
interface FaceSize {
  side: number;
  /** The slot around the cap: radius of its middle, width, and half the gap at a detent. */
  slotRadius: number;
  slotWidth: number;
  detentGapDeg: number;
  markWidth: number;
  capRadius: number;
  pointerFrom: number;
  pointerWidth: number;
}

const FULL: FaceSize = {
  side: 56,
  slotRadius: 23,
  slotWidth: 4,
  detentGapDeg: 4,
  markWidth: 2,
  capRadius: 16,
  pointerFrom: 6,
  pointerWidth: 2.5,
};
const SMALL: FaceSize = {
  side: 30,
  slotRadius: 12.75,
  slotWidth: 2.5,
  detentGapDeg: 6,
  markWidth: 1.5,
  capRadius: 8.75,
  pointerFrom: 3,
  pointerWidth: 2,
};

/** In degrees, 0 is up, clockwise. The slot is open at the bottom. */
const SWEEP = 270;
const angleOf = (share: number) => (Math.min(1, Math.max(0, share)) - 0.5) * SWEEP;

function polar(size: FaceSize, radius: number, degrees: number): [number, number] {
  const a = ((degrees - 90) * Math.PI) / 180;
  const middle = size.side / 2;
  return [middle + radius * Math.cos(a), middle + radius * Math.sin(a)];
}

function Arc({
  size,
  from,
  to,
  filled = false,
}: {
  size: FaceSize;
  from: number;
  to: number;
  filled?: boolean;
}) {
  if (to - from < 0.5) return null;
  const r = size.slotRadius;
  const [x0, y0] = polar(size, r, from);
  const [x1, y1] = polar(size, r, to);
  return (
    <path
      className={filled ? 'knob-band' : 'knob-slot'}
      strokeWidth={size.slotWidth}
      d={`M ${x0} ${y0} A ${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${x1} ${y1}`}
    />
  );
}

/** A mark across the slot. `rest` marks the resting position. */
function Mark({ size, at, rest = false }: { size: FaceSize; at: number; rest?: boolean }) {
  const [x0, y0] = polar(size, size.slotRadius - size.slotWidth / 2 - 0.5, at);
  const [x1, y1] = polar(size, size.slotRadius + size.slotWidth / 2 + 1, at);
  return (
    <line
      className={cx('knob-mark', rest && 'is-rest')}
      strokeWidth={size.markWidth}
      x1={x0}
      y1={y0}
      x2={x1}
      y2={y1}
    />
  );
}

function Band({ face, size }: { face: KnobFaceShape; size: FaceSize }) {
  switch (face.kind) {
    case 'center':
    case 'level': {
      const angle = angleOf(face.share);
      const start = face.kind === 'center' ? 0 : angleOf(0);
      return (
        <>
          <Arc size={size} from={angleOf(0)} to={angleOf(1)} />
          <Arc size={size} from={Math.min(start, angle)} to={Math.max(start, angle)} filled />
          {face.kind === 'center' && <Mark size={size} at={0} rest />}
        </>
      );
    }
    case 'detents': {
      const fields = face.count - 1;
      const rest = fields / 2;
      const low = Math.min(rest, face.index);
      const high = Math.max(rest, face.index);
      return (
        <>
          {Array.from({ length: fields }, (_, field) => (
            <Arc
              key={field}
              size={size}
              from={angleOf(field / fields) + (field > 0 ? size.detentGapDeg : 0)}
              to={angleOf((field + 1) / fields) - (field < fields - 1 ? size.detentGapDeg : 0)}
              filled={field >= low && field < high}
            />
          ))}
          {Array.from({ length: fields - 1 }, (_, i) => i + 1).map((detent) => (
            <Mark key={detent} size={size} at={angleOf(detent / fields)} rest={detent === rest} />
          ))}
        </>
      );
    }
  }
}

/**
 * The face of a knob in the color `--knob-accent`. It never shows the number; the field beside it does.
 * `small` is for the compact mixer.
 */
export function KnobFace({ face, small = false }: { face: KnobFaceShape; small?: boolean }) {
  const size = small ? SMALL : FULL;
  const middle = size.side / 2;
  const angle = angleOf(
    face.kind === 'detents' ? face.index / Math.max(1, face.count - 1) : face.share,
  );
  const [px0, py0] = polar(size, size.pointerFrom, angle);
  const [px1, py1] = polar(size, size.capRadius, angle);
  return (
    <svg
      className="knob-face"
      width={size.side}
      height={size.side}
      viewBox={`0 0 ${size.side} ${size.side}`}
      aria-hidden
    >
      <Band face={face} size={size} />
      <circle className="knob-cap" cx={middle} cy={middle} r={size.capRadius} />
      <line
        className="knob-pointer"
        strokeWidth={size.pointerWidth}
        x1={px0}
        y1={py0}
        x2={px1}
        y2={py1}
      />
    </svg>
  );
}

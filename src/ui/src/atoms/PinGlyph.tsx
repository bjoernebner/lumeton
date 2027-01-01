import { PIN_SHAPES, type PinShape } from '../show/catalog/pins';
import { cx } from '../lib/cx';
import type { ValueKind } from '../protocol/wireTypes';

const SHAPES: Record<PinShape, string> = {
  circle: 'M7 2.4a4.6 4.6 0 1 1 0 9.2a4.6 4.6 0 1 1 0-9.2Z',
  square:
    'M3.4 2.6h7.2a0.8 0.8 0 0 1 0.8 0.8v7.2a0.8 0.8 0 0 1-0.8 0.8h-7.2a0.8 0.8 0 0 1-0.8-0.8v-7.2a0.8 0.8 0 0 1 0.8-0.8Z',
  diamond: 'M7 1.4L12.6 7L7 12.6L1.4 7Z',
};

/** The socket of a pin. The shape tells the kind of value (`PIN_SHAPES`); it is filled once a wire is in. */
export function PinGlyph({
  kind,
  plugged = false,
  needsWire = false,
}: {
  kind: ValueKind;
  plugged?: boolean;
  /** The node gives no value until this input is wired. */
  needsWire?: boolean;
}) {
  return (
    <svg
      className={cx('pin-glyph', plugged && 'plugged', needsWire && 'needs-wire')}
      viewBox="0 0 14 14"
      width="14"
      height="14"
      aria-hidden
    >
      <path className="pin-glyph-ring" d={SHAPES[PIN_SHAPES[kind]]} strokeLinejoin="round" />
    </svg>
  );
}

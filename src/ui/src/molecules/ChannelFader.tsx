import { PercentSlider } from '../atoms/PercentSlider';
import { cx } from '../lib/cx';

/** One per tenth; the ends and the half are longer. */
const SCALE_MARKS = Array.from({ length: 11 }, (_, tenth) => tenth / 10);

/**
 * The long fader of a mixer strip, for the Blend of a group or the Master Dim. The value does not jump on a
 * press, and a double-click calls `onReset`.
 */
export function ChannelFader({
  value,
  color,
  ariaLabel,
  onChange,
  onChangeEnd,
  onReset,
}: {
  /** 0 to 1. */
  value: number;
  /** The color of the track, or Ink for the Master Dim. */
  color: string;
  ariaLabel: string;
  onChange: (share: number) => void;
  onChangeEnd: () => void;
  onReset: () => void;
}) {
  return (
    <div className="channel-fader" style={{ ['--fader-color' as string]: color }}>
      <div className="channel-fader-body">
        <span className="channel-fader-scale" aria-hidden>
          {SCALE_MARKS.map((mark) => (
            <span
              key={mark}
              className={cx('channel-fader-mark', mark % 0.5 === 0 && 'is-long')}
              style={{ ['--mark-t' as string]: String(mark) }}
            />
          ))}
        </span>
        <PercentSlider
          upright
          value={value}
          ariaLabel={ariaLabel}
          onChange={onChange}
          onChangeEnd={onChangeEnd}
          onReset={onReset}
        />
      </div>
    </div>
  );
}

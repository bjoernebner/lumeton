import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

/** The name and the value beside the control. */
export interface MixerLegend {
  /** With a symbol where it needs one (`◐ dim`). */
  name: ReactNode;
  /** `1x` or `100%`. */
  value: string;
  /** A value that is not neutral is shown inverted, so a turned control stands out. */
  neutral: boolean;
}

/**
 * A knob or fader of a mixer strip with its field. The field shows name and value, in the `compact` strip
 * only the value. The field of the fader also holds the keys of the track (`M S B`).
 */
export function MixerPlace({
  legend,
  fader = false,
  compact = false,
  keys,
  children,
}: {
  /** Leave it out for a place without a control, as on a Scene strip. */
  legend?: MixerLegend;
  /** The place of the long fader, or of the knob that replaces it in the compact strip. */
  fader?: boolean;
  compact?: boolean;
  /** The keys of the track, in the fader place. */
  keys?: ReactNode;
  children?: ReactNode;
}) {
  const value = legend ? (
    <span className={cx('mixer-place-value', !legend.neutral && 'is-off-neutral')}>
      {legend.value}
    </span>
  ) : null;
  const keyRow = keys ? <span className="mixer-place-keys">{keys}</span> : null;
  if (compact) {
    return (
      <div className={cx('mixer-place is-compact', fader && 'is-fader')}>
        {children}
        <div className={cx('mixer-place-field', !legend && 'is-keys-only')}>
          {value}
          {keyRow}
        </div>
      </div>
    );
  }
  return (
    <div className={cx('mixer-place', fader && 'is-fader')}>
      {children ? <div className="mixer-place-box">{children}</div> : null}
      <div className={cx('mixer-place-field', !legend && 'is-keys-only')}>
        {legend ? <span className="mixer-place-name">{legend.name}</span> : null}
        {value}
        {keyRow}
      </div>
    </div>
  );
}

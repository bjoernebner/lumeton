import { cx } from '../lib/cx';

/** The on/off switch of Inspector and Settings. */
export function OnOffSwitch({
  on,
  label,
  disabled,
  ariaLabel,
  title,
  onChange,
}: {
  on: boolean;
  /** Shown on the right, e.g. `pan`. A click on it switches too. */
  label?: string;
  disabled?: boolean;
  ariaLabel: string;
  title?: string;
  onChange: (on: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      className={cx('on-off-switch', on && 'is-on')}
      aria-checked={on}
      aria-label={ariaLabel}
      title={title}
      disabled={disabled}
      onClick={() => onChange(!on)}
    >
      <span className="on-off-switch-well" aria-hidden>
        <span className="on-off-switch-block" />
      </span>
      {label ? <span aria-hidden>{label}</span> : null}
    </button>
  );
}

import type { MouseEvent } from 'react';
import { cx } from '../lib/cx';

/**
 * `number` tells siblings of the same name apart. `inactive` is the reason why the option has no effect now,
 * `title` its tooltip.
 */
export type SegmentedOption<T extends string = string> = {
  value: T;
  label: string;
  number?: number | undefined;
  inactive?: string | undefined;
  title?: string | undefined;
};

/**
 * Picks one of a few options side by side. `well` is for forms; `key` looks like a pair of joined keys.
 * `disabled` marks the whole choice as without effect, but still shows it.
 */
export function SegmentedControl<T extends string>({
  options,
  selected,
  ariaLabel,
  form = 'well',
  disabled = false,
  onSelect,
  onOptionContextMenu,
}: {
  options: readonly SegmentedOption<T>[];
  /** Null while none is chosen. */
  selected: NoInfer<T> | null;
  ariaLabel: string;
  form?: 'well' | 'key';
  disabled?: boolean;
  onSelect: (value: T) => void;
  /** A context menu per option, as for the tabs of the DMX map. */
  onOptionContextMenu?: (value: T, e: MouseEvent) => void;
}) {
  const option = (item: SegmentedOption<T>) => {
    const isSelected = item.value === selected;
    return (
      <button
        key={item.value}
        type="button"
        role="radio"
        aria-checked={isSelected}
        className={cx('segmented-option', isSelected && 'is-selected')}
        disabled={disabled || item.inactive !== undefined}
        title={
          item.inactive ??
          item.title ??
          (item.number === undefined ? item.label : `${item.label} ${item.number}`)
        }
        onClick={() => onSelect(item.value)}
        onContextMenu={onOptionContextMenu ? (e) => onOptionContextMenu(item.value, e) : undefined}
      >
        {item.label}
        {item.number === undefined ? null : <span className="name-number"> {item.number}</span>}
      </button>
    );
  };
  return (
    <div
      className={cx('segmented', form === 'key' && 'is-key', disabled && 'is-disabled')}
      role="radiogroup"
      aria-label={ariaLabel}
    >
      {options.map(option)}
    </div>
  );
}

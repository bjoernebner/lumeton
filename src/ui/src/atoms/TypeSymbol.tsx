import { cx } from '../lib/cx';
import type { SourceType } from '../show/clipContent';
import type { HeldBy } from '../show/fixtureParts';

/** The type of a group or effect, or a fixture capability. */
export type SymbolType = SourceType | HeldBy;

const NAMES: Record<SymbolType, string> = {
  dim: 'Dim',
  color: 'Color',
  motion: 'Motion',
  scene: 'Scene',
  generic: 'Generic',
  fixture: 'Fixture capability',
};

/**
 * The shape alone tells the type, because colors belong to the tracks. It has a name for screen readers and a
 * tooltip unless it is `decorative`.
 */
export function TypeSymbol({
  type,
  className,
  decorative = false,
}: {
  type: SymbolType;
  className?: string;
  /** The word stands right beside it. */
  decorative?: boolean;
}) {
  return (
    <svg
      className={cx('type-symbol', className)}
      viewBox="0 0 16 16"
      width="12"
      height="12"
      {...(decorative
        ? { 'aria-hidden': true }
        : { role: 'img' as const, 'aria-label': NAMES[type] })}
    >
      {decorative ? null : <title>{NAMES[type]}</title>}
      {type === 'dim' ? (
        <>
          <circle cx="8" cy="8" r="5.6" fill="none" stroke="currentColor" strokeWidth="1.4" />
          <path d="M8 2.4a5.6 5.6 0 0 0 0 11.2z" fill="currentColor" />
        </>
      ) : type === 'color' ? (
        <g fill="none" stroke="currentColor" strokeWidth="1.3">
          <circle cx="8" cy="5.4" r="3" />
          <circle cx="5.4" cy="10" r="3" />
          <circle cx="10.6" cy="10" r="3" />
        </g>
      ) : type === 'motion' ? (
        <path
          d="M8 1.8v12.4M1.8 8h12.4M5.8 3.8 8 1.6l2.2 2.2M5.8 12.2 8 14.4l2.2-2.2M3.8 5.8 1.6 8l2.2 2.2M12.2 5.8 14.4 8l-2.2 2.2"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.3"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ) : type === 'scene' ? (
        <path d="M1.8 14.2V10.4h4.2V6.6h4.2V2.8h4v11.4z" fill="currentColor" />
      ) : type === 'generic' ? (
        <path
          d="M1.6 8c1.6-5.2 3.2-5.2 4.8 0s3.2 5.2 4.8 0 2.4-4.4 3.2-2.6"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.4"
          strokeLinecap="round"
        />
      ) : (
        <>
          <path
            d="M8 1.8 14.2 8 8 14.2 1.8 8z"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinejoin="round"
          />
          <circle cx="8" cy="8" r="1.6" fill="currentColor" />
        </>
      )}
    </svg>
  );
}

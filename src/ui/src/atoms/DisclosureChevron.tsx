import { cx } from '../lib/cx';

/** For the DisclosureButton in a track head. */
export function DisclosureChevron({ open }: { open: boolean }) {
  return (
    <svg className={cx('disclosure-chevron', open && 'is-open')} viewBox="0 0 20 20" aria-hidden>
      <path
        d="M5 7.2 L10 12.5 L15 7.2"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

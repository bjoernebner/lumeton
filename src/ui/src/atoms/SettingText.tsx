import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

/** A read-only value in a setting row. `figure` aligns it with the number fields of other rows. */
export function SettingText({
  children,
  figure = false,
  title,
}: {
  children: ReactNode;
  figure?: boolean;
  title?: string;
}) {
  return (
    <span className={cx('setting-text shortens', figure && 'is-figure')} title={title}>
      {children}
    </span>
  );
}

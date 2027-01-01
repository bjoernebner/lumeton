import type { HTMLAttributes, ReactNode } from 'react';
import { cx } from '../lib/cx';
import { SectionHead } from '../atoms/SectionHead';

/** A section of settings in Inspector and Settings. */
export function SettingSection({
  children,
  head,
  title,
  keys,
  className,
  ...rest
}: {
  children: ReactNode;
  head?: ReactNode;
  title?: string;
  /** Small keys at the right of the head. */
  keys?: ReactNode;
  className?: string;
} & Omit<HTMLAttributes<HTMLDivElement>, 'title'>) {
  return (
    <div className={cx('setting-section', head == null && 'is-headless', className)} {...rest}>
      {head != null && (
        <SectionHead title={title} keys={keys}>
          {head}
        </SectionHead>
      )}
      {children}
    </div>
  );
}

import type { ReactNode } from 'react';

/** The head of a section in Inspector and Settings, with small keys on the right. */
export function SectionHead({
  children,
  title,
  keys,
}: {
  children: ReactNode;
  title?: string;
  keys?: ReactNode;
}) {
  return (
    <div className="section-head" title={title}>
      {children}
      {keys != null && <span className="section-head-keys">{keys}</span>}
    </div>
  );
}

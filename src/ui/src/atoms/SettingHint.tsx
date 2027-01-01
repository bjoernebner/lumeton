import type { ReactNode } from 'react';

/** A sentence among settings, or in place of an empty section. Keywords go in `<b>`. */
export function SettingHint({ children }: { children: ReactNode }) {
  return <p className="setting-hint">{children}</p>;
}

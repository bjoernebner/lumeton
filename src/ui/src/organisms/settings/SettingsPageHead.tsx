import type { ReactNode } from 'react';

export function SettingsPageHead({ title, end }: { title: string; end?: ReactNode }) {
  return (
    <div className="settings-page-head">
      <h3 className="settings-page-title">{title}</h3>
      {end ? <div className="settings-page-keys">{end}</div> : null}
    </div>
  );
}

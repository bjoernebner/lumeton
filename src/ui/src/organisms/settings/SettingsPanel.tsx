import type { ReactNode } from 'react';
import { cx } from '../../lib/cx';
import type { SettingsPage } from '../../state/uiSlices/settingsSlice';
import { useUiStore } from '../../state/uiStore';
import { DmxPage } from './DmxPage';
import { LibraryPage } from './LibraryPage';
import { MidiPage } from './MidiPage';

const PAGES: Record<SettingsPage, { label: string; Body: () => ReactNode }> = {
  dmx: { label: 'dmx', Body: DmxPage },
  midi: { label: 'midi', Body: MidiPage },
  effects: { label: 'effects', Body: () => <LibraryPage kind="effect" title="effects" /> },
  fixtureTypes: {
    label: 'fixture types',
    Body: () => <LibraryPage kind="fixtureType" title="fixture types" />,
  },
  stages: { label: 'stages', Body: () => <LibraryPage kind="stage" title="stages" /> },
  controllerProfiles: {
    label: 'controller profiles',
    Body: () => <LibraryPage kind="controllerProfile" title="controller profiles" />,
  },
};

const DEVICE_PAGES: readonly SettingsPage[] = ['dmx', 'midi'];
const LIBRARY_PAGES: readonly SettingsPage[] = [
  'effects',
  'fixtureTypes',
  'stages',
  'controllerProfiles',
];

function PageLink({ page }: { page: SettingsPage }) {
  const shown = useUiStore((s) => s.settingsPage);
  const setPage = useUiStore((s) => s.setSettingsPage);
  return (
    <button
      type="button"
      className={cx('settings-nav-item', page === shown && 'is-active')}
      aria-current={page === shown ? 'page' : undefined}
      onClick={() => setPage(page)}
    >
      {PAGES[page].label}
    </button>
  );
}

/** The settings of this computer, which are not part of the show. They cover the workspace. */
export function SettingsPanel() {
  const page = useUiStore((s) => s.settingsPage);
  const { label, Body } = PAGES[page];
  return (
    <main className="settings" aria-label="Settings">
      <nav className="settings-nav" aria-label="Settings pages">
        <h2 className="settings-title">settings</h2>
        {DEVICE_PAGES.map((id) => (
          <PageLink key={id} page={id} />
        ))}
        <div className="settings-nav-heading">library</div>
        {LIBRARY_PAGES.map((id) => (
          <PageLink key={id} page={id} />
        ))}
      </nav>
      <section className="settings-page" aria-label={label}>
        <Body />
      </section>
    </main>
  );
}

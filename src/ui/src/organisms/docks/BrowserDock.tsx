import { DockRail } from '../../molecules/DockRail';
import { useUiStore } from '../../state/uiStore';
import { EffectsBrowser } from '../browser/EffectsBrowser';
import { StageBrowser } from '../browser/StageBrowser';

/**
 * The dock on the left. Arrange, Perform and Effect share one Browser, so it keeps its search and its place.
 */
export function BrowserDock() {
  const workspace = useUiStore((s) => s.workspace);
  const open = useUiStore((s) => s.docks.browser);
  const setBrowserOpen = useUiStore((s) => s.setBrowserOpen);
  if (!open) {
    return <DockRail side="left" name="browser" onOpen={() => setBrowserOpen(true)} />;
  }
  const stageBrowser = workspace === 'patch' || workspace === 'assign' || workspace === 'monitor';
  return (
    <aside className="browser-dock" aria-label="Browser">
      {stageBrowser ? (
        <StageBrowser key={workspace} building={workspace === 'patch'} />
      ) : (
        <EffectsBrowser />
      )}
    </aside>
  );
}

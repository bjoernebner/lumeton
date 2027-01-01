import { Button } from '../../atoms/Button';
import type { StageOrthoView } from '../../lib/beamDirection';
import { cx } from '../../lib/cx';
import { useLiveStore, useLiveStoreApi } from '../../state/connectedStores';
import { showMix } from '../../state/liveStore';
import { useUiStore } from '../../state/uiStore';

const CORNER_VIEWS: readonly StageOrthoView[] = ['front', 'side', 'top'];

const NAMES_TITLE = 'Names of all fixtures (otherwise only the hovered and the selected one)';
const OUTLINES_TITLE =
  'The box of every fixture, its mounting side filled with a tip to the front (the selected one always shows)';
const LIVE_TITLE = 'The stage and the FX Chain show what goes out';
const BLACKOUT_TITLE = 'The stage shows the light of the show; Blackout keeps it from going out';
const BLIND_TITLE =
  'The stage and the FX Chain show the blind mix: what the blind groups would send; nothing of it goes out';

export function OverlayKeys() {
  const overlays = useUiStore((s) => s.stageOverlays);
  const setOverlays = useUiStore((s) => s.setStageOverlays);
  const latch = (name: 'names' | 'outlines', title: string) => (
    <Button
      className="printed-key"
      pressed={overlays[name]}
      title={title}
      onClick={() => setOverlays({ ...overlays, [name]: !overlays[name] })}
    >
      {name}
    </Button>
  );
  return (
    <>
      {latch('names', NAMES_TITLE)}
      {latch('outlines', OUTLINES_TITLE)}
    </>
  );
}

/**
 * Which mix the stage and the FX Chain show, the whole show (`live`) or the blind mix. It belongs to this
 * window and changes no group's Blind. Under Blackout it says `blackout`, because the light on this stage
 * does not go out.
 */
export function MixKey() {
  const live = useLiveStoreApi();
  const blind = useLiveStore((s) => s.shownMix === 'blind');
  const blackout = useLiveStore((s) => s.blackout) && !blind;
  return (
    <Button
      className={cx(
        'printed-key mix-key',
        blackout && 'is-blackout',
        (blind || blackout) && 'stands',
      )}
      pressed={blind}
      title={blind ? BLIND_TITLE : blackout ? BLACKOUT_TITLE : LIVE_TITLE}
      onClick={() => showMix(live, blind ? 'output' : 'blind')}
    >
      {blind ? 'blind' : blackout ? 'blackout' : 'live'}
    </Button>
  );
}

export function CornerViewKeys() {
  const shown = useUiStore((s) => s.cornerStageView);
  const show = useUiStore((s) => s.setCornerStageView);
  return CORNER_VIEWS.map((view) => (
    <Button key={view} className="printed-key" pressed={view === shown} onClick={() => show(view)}>
      {view}
    </Button>
  ));
}

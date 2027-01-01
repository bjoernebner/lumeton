import { useEffect, useMemo, useState } from 'react';
import { patchDragOf } from '../../hooks/patchDrag';
import { ContextMenu } from '../../molecules/ContextMenu';
import type { Group } from '../../protocol/wireTypes';
import { pickedFixture } from '../../show/lampPick';
import { commands } from '../../state/commands';
import { shownPreviews, type LiveState } from '../../state/liveStore';
import { fixtureIdOf, picksOf } from '../../state/selection';
import type { BigStageMode } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useSelection } from '../../state/useShowViews';
import { FixtureCapabilityMenu } from '../fx-chain/FixtureCapabilityMenu';
import type { StageCameraPose } from './stageCamera';
import { StageCanvas } from './StageCanvas';
import { useMarkedFixtureIds, useStageContent } from './stageContent';
import { stageInteractionOf } from './stageInteractionOf';
import { looksGrabbed } from './stagePick';
import { MixKey, OverlayKeys } from './StageKeys';
import type { StageScene } from './stageScene';
import { useAssignScene } from './useAssignScene';
import { useChosenGroupLamps } from './useChosenGroupLamps';
import { useStageLight } from './useStageLight';
import { useZoneGroupMenuItems } from './useZoneGroupMenuItems';
import { ZoneMenu } from './ZoneMenu';

/** Each mode builds its own scene, so the camera pose is kept here for the next one. */
let lastCameraPose: StageCameraPose | null = null;

/**
 * The big stage of all three modes. `patch` shows the light that goes out, `assign` shows which lights the
 * open group holds, and `monitor` shows the light of the show, also under Blackout, or the blind mix. A
 * fixture type dropped from the Browser becomes a fixture in every mode.
 */
export function StageView({
  mode,
  openGroup,
}: {
  mode: BigStageMode;
  /** The group that `assign` fills. */
  openGroup?: Group | undefined;
}) {
  const [scene, setScene] = useState<StageScene | null>(null);
  const view = useUiStore((s) => s.stageView);

  const content = useStageContent(useActiveStage());
  const selection = useSelection();
  const fixtureId = fixtureIdOf(selection);
  const groupLamps = useChosenGroupLamps();
  const lamps = useMemo(
    () => (mode === 'monitor' && groupLamps ? groupLamps : picksOf(selection)),
    [mode, selection, groupLamps],
  );
  const overlays = useUiStore((s) => s.stageOverlays);
  const markedFixtureIds = useMarkedFixtureIds();
  const [menu, setMenu] = useState<{ x: number; y: number; fixtureId: string } | null>(null);
  const [zoneMenu, setZoneMenu] = useState<{ x: number; y: number; zoneId: string } | null>(null);

  const interaction = useMemo(
    () =>
      stageInteractionOf(mode, {
        openFixtureMenu: (fixtureId, at) => setMenu({ ...at, fixtureId }),
        openZoneMenu: (zoneId, at) => setZoneMenu({ ...at, zoneId }),
      }),
    [mode],
  );

  useEffect(() => scene?.setView(view), [scene, view]);
  // After the view, because setting the view frames the stage anew.
  useEffect(() => {
    if (!scene) return;
    if (lastCameraPose) scene.standAt(lastCameraPose);
    return () => {
      lastCameraPose = scene.cameraPose();
    };
  }, [scene]);
  useAssignScene(mode === 'assign' ? scene : null, openGroup);
  useEffect(() => scene?.setOverlays(overlays), [scene, overlays]);
  useEffect(
    () => scene?.setSelection({ fixtureId, lamps, partId: null, markedFixtureIds }),
    [scene, fixtureId, lamps, markedFixtureIds],
  );
  // `patch` shows the light that goes out, so it is dark under Blackout like the lamps.
  useStageLight(
    mode === 'assign' ? null : scene,
    mode === 'monitor' ? shownPreviews : outputPreviews,
  );

  return (
    <aside className="stage panel">
      <StageCanvas
        content={content}
        interaction={interaction}
        onScene={setScene}
        onDragOver={(e) => {
          if (patchDragOf(e)?.kind !== 'fixtureType') return;
          e.preventDefault();
          e.dataTransfer.dropEffect = 'copy';
        }}
        onDrop={(e) => {
          const drag = patchDragOf(e);
          if (drag?.kind !== 'fixtureType') return;
          e.preventDefault();
          commands.patchFixtureAfterLast(drag.fixtureTypeId, scene?.hangingPlaceAt(e.nativeEvent));
        }}
        keys={
          <>
            {mode === 'monitor' ? <MixKey /> : null}
            <OverlayKeys />
          </>
        }
      />
      {menu && mode === 'monitor' ? (
        <FixtureCapabilityMenu {...menu} onClose={() => setMenu(null)} />
      ) : null}
      {menu && mode === 'assign' ? <ZoneGroupMenu {...menu} onClose={() => setMenu(null)} /> : null}
      {zoneMenu ? (
        <ZoneMenu zoneId={zoneMenu.zoneId} at={zoneMenu} onClose={() => setZoneMenu(null)} />
      ) : null}
    </aside>
  );
}

/** Shows nothing while the menu has no entry. */
function ZoneGroupMenu({
  x,
  y,
  fixtureId,
  onClose,
}: {
  x: number;
  y: number;
  fixtureId: string;
  onClose: () => void;
}) {
  const grabbed = useUiStore((s) => s.grabbed);
  const isGrabbed = looksGrabbed(grabbed, fixtureId);
  const items = useZoneGroupMenuItems()(isGrabbed ? grabbed : [pickedFixture(fixtureId)]);
  return items.length > 0 ? <ContextMenu x={x} y={y} items={items} onClose={onClose} /> : null;
}

const outputPreviews = (live: LiveState) => live.fixturePreviews;

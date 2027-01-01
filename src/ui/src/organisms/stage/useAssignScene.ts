import { useEffect } from 'react';
import type { Group } from '../../protocol/wireTypes';
import { fillOfStage } from '../../show/groupFill';
import { normalizedPicks, pickTreeOf } from '../../show/lampPick';
import { heldOnStage } from '../../show/showLookup';
import { zoneBoxOnStage, zoneName } from '../../show/zones';
import { useEngineStore } from '../../state/connectedStores';
import { zoneIdOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useSelection } from '../../state/useShowViews';
import { token } from './stageRoom';
import type { StageScene } from './stageScene';

/** `scene` is null outside of `assign`. While a zone is selected, the stage shows no group. */
export function useAssignScene(scene: StageScene | null, openGroup: Group | undefined) {
  const onZone = useSelection()?.kind === 'zone';
  const filledGroup = onZone ? undefined : openGroup;
  useGroupFill(scene, filledGroup);
  useShownZone(scene, filledGroup);
}

const colorOf = (group: Group) => token(document.documentElement, `--ui-accent-${group.color}`);

function useGroupFill(scene: StageScene | null, openGroup: Group | undefined) {
  const stage = useActiveStage();
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const grabbed = useUiStore((s) => s.grabbed);
  useEffect(() => {
    if (!scene) return;
    const held = new Set(openGroup ? heldOnStage(groupsOnStages, stage, openGroup) : []);
    scene.setFill({
      lights: fillOfStage(stage, openGroup, held),
      grabbed: normalizedPicks(pickTreeOf(stage), grabbed),
      color: openGroup ? colorOf(openGroup) : null,
    });
  }, [scene, stage, groupsOnStages, openGroup, grabbed]);
}

/**
 * The selected zone, else the zone of the open group with its mask. A zone without a box on this stage is as
 * large as the stage; a drag then stores a box.
 */
function useShownZone(scene: StageScene | null, openGroup: Group | undefined) {
  const stage = useActiveStage();
  const zones = useEngineStore((s) => s.show.zones);
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const selectedZoneId = zoneIdOf(useSelection());
  useEffect(() => {
    if (!scene) return;
    const held = openGroup?.holds.kind === 'zone' ? openGroup.holds : undefined;
    const zoneId = selectedZoneId === undefined ? held?.zoneId : selectedZoneId;
    const box = zoneId === undefined ? undefined : zoneBoxOnStage(groupsOnStages, stage, zoneId);
    if (zoneId === undefined || !box) {
      scene.setZone(null);
      return;
    }
    const mask = held?.zoneId === zoneId ? held.mask : undefined;
    scene.setZone({
      zoneId,
      name: zoneName(zones, zoneId),
      box,
      selected: selectedZoneId === zoneId,
      editable: zoneId !== null,
      groupColor: zoneId === null && openGroup ? colorOf(openGroup) : null,
      mask: openGroup && mask ? { mask, color: colorOf(openGroup) } : null,
    });
  }, [scene, stage, zones, groupsOnStages, selectedZoneId, openGroup]);
}

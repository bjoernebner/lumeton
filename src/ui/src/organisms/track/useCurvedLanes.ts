import type { Clip, Group } from '../../protocol/wireTypes';
import { clipParameterDefinitions, groupScenes } from '../../show/clipContent';
import { clipParameterLanes, shownCurve } from '../../show/clipCurves';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';

/** The curves of the clip and the one it shows. */
export function useCurvedLanes(clip: Clip | null, group: Group | undefined) {
  const effects = useEngineStore((s) => s.show.effects);
  const catalog = useEngineStore((s) => s.catalog);
  const chosenLaneId = useUiStore((s) => (clip ? s.chosenLaneIds[clip.id] : undefined));
  const lanes = clip
    ? clipParameterLanes(
        clip,
        clipParameterDefinitions(clip, effects, group),
        groupScenes(group),
        catalog,
      )
    : [];
  return {
    curved: lanes.filter((lane) => lane.active),
    shown: shownCurve(lanes, chosenLaneId),
  };
}

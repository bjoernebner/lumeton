import type { Clip } from '../../protocol/wireTypes';
import { sceneOfClip } from '../../show/clipContent';
import { useUiStore } from '../../state/uiStore';

/** For a clip with a curve it is the scene of the first key. */
export function openSceneInAssign(groupId: string, clip: Clip) {
  const setting = sceneOfClip(clip)?.sceneId;
  const sceneId = setting && ('value' in setting ? setting.value : setting.curve.keys[0]?.value);
  if (sceneId) openSceneOfGroup(groupId, sceneId);
  else useUiStore.getState().openGroup(groupId);
}

/** Also selects the scene. */
export function openSceneOfGroup(groupId: string, sceneId: string) {
  const { openGroup, select } = useUiStore.getState();
  openGroup(groupId);
  select({ kind: 'scene', groupId, sceneId });
}

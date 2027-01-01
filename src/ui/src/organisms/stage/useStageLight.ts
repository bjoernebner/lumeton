import { useEffect } from 'react';
import type { FixturePreview } from '../../protocol/wireTypes';
import { useLiveStoreApi } from '../../state/connectedStores';
import type { LiveState } from '../../state/liveStore';
import type { StageScene } from './stageScene';

/** Draws the chosen previews with every frame, without a render. */
export function useStageLight(
  scene: StageScene | null,
  previewsOf: (live: LiveState) => readonly FixturePreview[],
) {
  const live = useLiveStoreApi();
  useEffect(() => {
    if (!scene) return;
    scene.setPreviews(previewsOf(live.getState()));
    return live.subscribe((state, previous) => {
      const previews = previewsOf(state);
      if (previews !== previewsOf(previous)) scene.setPreviews(previews);
    });
  }, [scene, live, previewsOf]);
}

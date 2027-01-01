import { useEffect, useState } from 'react';
import type { FixturePreview } from '../../protocol/wireTypes';
import { shownPreviews } from '../../state/liveStore';
import type { StageOverlays } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';
import { StageCanvas } from './StageCanvas';
import { useStageContent } from './stageContent';
import type { StageInteraction } from './stageInteraction';
import { CornerViewKeys, MixKey } from './StageKeys';
import type { StageScene } from './stageScene';
import { useStageLight } from './useStageLight';

const WATCHING: StageInteraction = { kind: 'watch' };
const NO_OVERLAYS: StageOverlays = { names: false, outlines: false };
const NO_LIGHT: readonly FixturePreview[] = [];
const noLight = () => NO_LIGHT;

/**
 * The active stage under the Inspector, always the whole stage and only to look at. `hidden` keeps the scene
 * while something else is shown for a moment; without light it draws nothing.
 */
export function CornerStage({ hidden }: { hidden: boolean }) {
  const [scene, setScene] = useState<StageScene | null>(null);
  const view = useUiStore((s) => s.cornerStageView);
  const content = useStageContent(useActiveStage());
  useEffect(() => scene?.setView(view), [scene, view]);
  useEffect(() => scene?.setOverlays(NO_OVERLAYS), [scene]);
  useStageLight(scene, hidden ? noLight : shownPreviews);
  return (
    <div className="corner-stage" hidden={hidden}>
      <StageCanvas
        content={content}
        interaction={WATCHING}
        onScene={setScene}
        keys={
          <>
            <MixKey />
            <CornerViewKeys />
          </>
        }
      />
    </div>
  );
}

import { useEffect, useState } from 'react';
import type { Stage } from '../../protocol/wireTypes';
import { useUiStore } from '../../state/uiStore';
import { StageCanvas } from './StageCanvas';
import { useStageContent } from './stageContent';
import type { StageInteraction } from './stageInteraction';
import { OverlayKeys } from './StageKeys';
import type { StageScene } from './stageScene';

const NONE_MARKED: ReadonlySet<string> = new Set();

const READING: StageInteraction = {
  kind: 'showLight',
  playsShow: false,
  pickView: (picked) => useUiStore.getState().setStageView(picked),
  pickFixture: () => {},
  pickLamps: () => {},
  openFixtureMenu: () => {},
};

/**
 * A library stage, without light because nothing plays on it. Only the camera, the views and the keys `names`
 * and `outlines` work.
 */
export function LibraryStageView({ stage }: { stage: Stage }) {
  const [scene, setScene] = useState<StageScene | null>(null);
  const view = useUiStore((s) => s.stageView);
  const content = useStageContent(stage);
  const overlays = useUiStore((s) => s.stageOverlays);
  useEffect(() => scene?.setView(view), [scene, view]);
  useEffect(() => scene?.setOverlays(overlays), [scene, overlays]);
  useEffect(
    () =>
      scene?.setSelection({
        fixtureId: null,
        lamps: [],
        partId: null,
        markedFixtureIds: NONE_MARKED,
      }),
    [scene],
  );
  return (
    <aside className="stage panel">
      <StageCanvas
        content={content}
        interaction={READING}
        onScene={setScene}
        keys={<OverlayKeys />}
      />
    </aside>
  );
}

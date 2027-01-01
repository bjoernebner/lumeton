import { useEffect, useMemo, useState } from 'react';
import type { FixtureType } from '../../protocol/wireTypes';
import type { Picked } from '../../show/lampPick';
import { partIdOfNode } from '../../show/typeTree';
import { commands } from '../../state/commands';
import { useGoboPictures } from '../../state/useShowViews';
import { useUiStore } from '../../state/uiStore';
import { fixtureTypeContent } from '../stage/stageContent';
import { StageCanvas } from '../stage/StageCanvas';
import type { StageInteraction } from '../stage/stageInteraction';
import type { StageScene } from '../stage/stageScene';
import { useSelectedInType } from './useSelectedInType';

/** For a library type: a click selects a part, but nothing moves. */
const READING: StageInteraction = {
  kind: 'pickParts',
  pickView: (view) => useUiStore.getState().setFixtureTypeView(view),
  selectPart: (fixtureTypeId, partId) => {
    const { select, selectInFixtureType } = useUiStore.getState();
    if (partId === null) select(null);
    else selectInFixtureType(fixtureTypeId, { kind: 'part', partId });
  },
};

/** The gizmo moves and turns the selected part. */
const BUILDING: StageInteraction = { ...READING, placePart: commands.placePart };

const NONE_MARKED: ReadonlySet<string> = new Set();
const NONE_PICKED: readonly Picked[] = [];

/**
 * The fixture type alone on a grid, hanging unrotated. The camera works as on the big stage but has its own
 * view. A click selects a part, or the type itself beside the parts.
 */
export function FixtureTypeBody({
  fixtureType,
  readOnly = false,
}: {
  fixtureType: FixtureType;
  readOnly?: boolean;
}) {
  const [scene, setScene] = useState<StageScene | null>(null);
  const fixtureTypeId = fixtureType.id;
  const pictures = useGoboPictures(fixtureType);
  const content = useMemo(() => fixtureTypeContent(fixtureType, pictures), [fixtureType, pictures]);
  const view = useUiStore((s) => s.fixtureTypeView);
  const selected = useSelectedInType(fixtureType);
  const partId = selected ? partIdOfNode(fixtureType, selected) : null;
  useEffect(() => scene?.setView(view), [scene, view]);
  useEffect(
    () =>
      scene?.setSelection({
        fixtureId: fixtureTypeId,
        lamps: NONE_PICKED,
        partId,
        markedFixtureIds: NONE_MARKED,
      }),
    [scene, fixtureTypeId, partId],
  );
  return (
    <StageCanvas content={content} interaction={readOnly ? READING : BUILDING} onScene={setScene} />
  );
}

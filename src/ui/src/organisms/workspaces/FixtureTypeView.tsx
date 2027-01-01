import { useRef } from 'react';
import { SplitHandle } from '../../atoms/SplitHandle';
import { useElementSize } from '../../hooks/useElementSize';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { siblingNumbers } from '../../lib/siblingNames';
import type { FixtureType } from '../../protocol/wireTypes';
import { TYPE_TREE_PX } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';
import { FixtureTypeBody } from '../fixture-type/FixtureTypeBody';
import { FixtureTypeTree } from '../fixture-type/FixtureTypeTree';

/** Only `type` if the stage has none. */
export function TypeTitle({ fixtureType }: { fixtureType: FixtureType | undefined }) {
  const { fixtureTypes } = useActiveStage();
  return (
    <WorkspaceBarTitle
      kind="type"
      name={fixtureType?.name}
      number={fixtureType ? siblingNumbers(fixtureTypes).get(fixtureType.id) : undefined}
    />
  );
}

export function LibraryTypeTitle({ fixtureType }: { fixtureType: FixtureType }) {
  return (
    <>
      <WorkspaceBarTitle kind="type" name={fixtureType.name} />
      <span className="workspace-bar-state">library · read only</span>
    </>
  );
}

/** Per press of an arrow key. */
const TREE_KEY_STEP_PX = 16;
const LEAST_BODY_W = 240;

/**
 * The open fixture type as a tree beside its 3D body. A double-click on the edge between them resets the
 * width. `readOnly` is for library types.
 */
export function FixtureTypeView({
  fixtureType,
  readOnly,
}: {
  fixtureType: FixtureType;
  readOnly: boolean;
}) {
  const viewRef = useRef<HTMLDivElement>(null);
  const view = useElementSize(viewRef);
  const storedPx = useUiStore((s) => s.typeTreePx);
  const setTreePx = useUiStore((s) => s.setTypeTreePx);
  const grip = useRef<{ x: number; px: number } | null>(null);
  const mostPx = Math.max(TYPE_TREE_PX.min, view.width - LEAST_BODY_W);
  const treePx = Math.min(storedPx ?? TYPE_TREE_PX.standard, mostPx);
  const resize = (px: number) => setTreePx(Math.min(px, mostPx));
  return (
    <div className="fixture-type-view" ref={viewRef}>
      <FixtureTypeTree
        key={fixtureType.id}
        fixtureType={fixtureType}
        width={treePx}
        readOnly={readOnly}
      />
      <SplitHandle
        orientation="upright"
        value={treePx}
        min={TYPE_TREE_PX.min}
        max={mostPx}
        step={TREE_KEY_STEP_PX}
        ariaLabel="Width of the tree"
        onResize={resize}
        onDragStart={(e) => {
          grip.current = { x: e.clientX, px: treePx };
        }}
        onDrag={(e) => {
          const held = grip.current;
          if (held) resize(held.px + e.clientX - held.x);
        }}
        onReset={() => setTreePx(null)}
      />
      <FixtureTypeBody fixtureType={fixtureType} readOnly={readOnly} />
    </div>
  );
}

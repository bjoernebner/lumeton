import { useLayoutEffect, useRef } from 'react';
import { startPatchDrag } from '../../hooks/patchDrag';
import { BrowserRow } from '../../molecules/BrowserRow';
import { TreeNode } from '../../molecules/TreeNode';
import { isChecked, notInOrderReason } from '../../show/checkAnswers';
import { channelCountOf } from '../../show/fixtureParts';
import { patchAddressText, patchOf, patchProblemText } from '../../show/fixturePatch';
import { warningLines } from '../../show/fixtureWarnings';
import { pickedFixture } from '../../show/lampPick';
import { useEngineStore } from '../../state/connectedStores';
import { answersOn } from '../../state/fixtureCheck';
import { wholeFixtureIdsOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import { useDeleteBlockedReason, useSelection } from '../../state/useShowViews';
import { fixtureMenuItems } from '../stage/fixtureMenuItems';
import { fixtureListRows, type FixtureListRow, type FixtureListScope } from './fixtureListRows';
import type { RowPicking } from './listPick';
import { PartRows } from './PartRows';
import { useRowFold } from './rowFold';

interface FixtureRowProps {
  scope: FixtureListScope;
  row: FixtureListRow;
  picking: RowPicking;
}

export function FixtureRow({ scope, row, picking }: FixtureRowProps) {
  const { fixture, fixtureType } = row;
  const { tree } = scope;
  const typed = fixtureType && { fixture, fixtureType };
  const hasChildren = tree.contentOf(pickedFixture(fixture.id)).length > 0;
  const { open, toggle } = useRowFold(tree, pickedFixture(fixture.id), hasChildren);
  const { isPickedHere } = picking;
  const picked = picking.isFixtureTouched(fixture.id);
  const address = patchAddressText(fixture.startAddress);
  // Scrolls to a fixture that was picked elsewhere or has moved in the list. A click in the list must not move
  // the rows under the pointer.
  const rowRef = useRef<HTMLDivElement>(null);
  const lastAddress = useRef(address);
  useLayoutEffect(() => {
    const moved = lastAddress.current !== address;
    lastAddress.current = address;
    if (picked && (moved || !isPickedHere())) rowRef.current?.scrollIntoView({ block: 'nearest' });
  }, [picked, address, isPickedHere]);
  const Row = scope.use === 'build' ? BuiltFixture : ListedFixture;
  return (
    <TreeNode
      expanded={open}
      onToggle={toggle}
      toggleLabel="capabilities"
      row={
        <div ref={rowRef} className="tree-node-content">
          <Row scope={scope} row={row} picking={picking} />
        </div>
      }
    >
      {typed ? (
        <PartRows scope={scope} row={typed} part={typed.fixtureType} picking={picking} />
      ) : null}
    </TreeNode>
  );
}

/** The same in every workspace. */
function rowFace({ fixture, fixtureType }: FixtureListRow) {
  return {
    leading: <span className="fixture-list-address">{patchAddressText(fixture.startAddress)}</span>,
    label: fixtureType?.name ?? 'Fixture',
    figure: fixture.number,
  };
}

/** In `monitor`, `assign` and for a library stage. */
function ListedFixture({ scope: { use }, row, picking }: FixtureRowProps) {
  const { fixture } = row;
  const picked = pickedFixture(fixture.id);
  return (
    <BrowserRow
      {...rowFace(row)}
      selected={picking.isPicked(picked)}
      onSelect={use === 'read' ? undefined : (keys) => picking.click(picked, keys)}
      // A right-click must not pick the fixture up.
      rightClickSelects={false}
      menuItems={() => picking.menuItems(picked)}
      onCarryStart={use === 'fill' ? (e) => picking.press(e, picked) : undefined}
    />
  );
}

/** The answer of the check, which colors the row. The tooltip names what is not in order. */
function useCheckResult(stageId: string, { fixture, fixtureType }: FixtureListRow) {
  const answer = useUiStore((s) => answersOn(s.check, stageId)[fixture.id]);
  if (!answer || !fixtureType || !isChecked(fixtureType)) return {};
  if (answer === 'asOnStage') return { checkMark: 'ok' } as const;
  const reason = notInOrderReason(answer);
  return {
    checkMark: 'notInOrder',
    title: reason.charAt(0).toUpperCase() + reason.slice(1),
  } as const;
}

/** In `patch`. */
function BuiltFixture({ scope: { stage }, row, picking }: FixtureRowProps) {
  const { fixture, fixtureType } = row;
  const selection = useSelection();
  const checkResult = useCheckResult(stage.id, row);
  const problem = useEngineStore((s) => patchOf(s.fixturePatches, fixture.id)?.problem);
  const typeWarnings = useEngineStore((s) => s.fixtureTypeWarnings);
  const warnings = [
    problem ? patchProblemText(problem, stage) : null,
    fixtureType ? warningLines(fixtureType, typeWarnings) : null,
  ].filter((line) => line !== null);
  const openFixtureType = useUiStore((s) => s.openFixtureType);
  const deleteBlockedReason = useDeleteBlockedReason();
  const selected = picking.isPicked(pickedFixture(fixture.id));
  // On a selected row the menu and a drag act on all fixtures selected whole.
  const wholeIds = wholeFixtureIdsOf(selection);
  const actsOn = selected && wholeIds.includes(fixture.id) ? wholeIds : [fixture.id];
  const deleteBlockedBy = actsOn.map(deleteBlockedReason).find((reason) => reason !== null) ?? null;
  return (
    <BrowserRow
      {...rowFace(row)}
      selected={selected}
      // A right-click on a selected row keeps the selection.
      rightClickSelects={!selected}
      {...checkResult}
      warning={warnings.length > 0 ? warnings.join('\n') : null}
      onSelect={(keys) => picking.click(pickedFixture(fixture.id), keys)}
      open={
        fixtureType
          ? { label: 'Open in Type', onOpen: () => openFixtureType(fixtureType.id) }
          : undefined
      }
      menuItems={fixtureMenuItems(actsOn, deleteBlockedBy)}
      draggable
      onDragStart={(e) => {
        e.dataTransfer.effectAllowed = 'move';
        const dragged = fixtureListRows(stage, null).filter((item) =>
          actsOn.includes(item.fixture.id),
        );
        startPatchDrag(e, {
          kind: 'fixtures',
          fixtures: dragged.map((item) => ({
            fixtureId: item.fixture.id,
            channelCount: item.fixtureType ? channelCountOf(item.fixtureType) : 0,
          })),
        });
      }}
    />
  );
}

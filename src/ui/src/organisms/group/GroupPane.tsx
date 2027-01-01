import { isSceneGroup } from '../../show/groupTypes';
import { useState, type MouseEvent } from 'react';
import { EmptyState } from '../../atoms/EmptyState';
import { notSetUpOn } from '../../show/zones';
import { cx } from '../../lib/cx';
import { ContextMenu } from '../../molecules/ContextMenu';
import type { Group } from '../../protocol/wireTypes';
import type { Picked } from '../../show/lampPick';
import { fittingOnStage, pickedMembers, type GroupMember } from '../../show/groupFill';
import { groupGridOf } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';
import { GroupGrid } from './GroupGrid';
import { SceneTable } from './SceneTable';

/** Dropped fixtures that have several matching capabilities, so a menu has to ask. */
interface PendingDrop {
  readonly x: number;
  readonly y: number;
  readonly cell: number;
  readonly members: readonly GroupMember[];
}

const namesOf = (members: readonly GroupMember[]) => [
  ...new Set(members.map((member) => member.label)),
];

/** Whether a fixture brings several capabilities that were not picked by name. */
function bringsSeveralNames(members: readonly GroupMember[], picks: readonly Picked[]): boolean {
  const named = new Set(
    picks.flatMap((picked) => (picked.kind === 'capability' ? [picked.instanceId] : [])),
  );
  const unnamed = members.filter((member) => !named.has(member.id));
  return unnamed.some(
    ({ fixture }) => namesOf(unnamed.filter((member) => member.fixture === fixture)).length > 1,
  );
}

/**
 * The content of the open group. Fixtures, parts and capabilities are added by a drag or, once grabbed, by a
 * click into the grid: from an empty cell on, otherwise into the first gap. A group with a zone takes
 * nothing.
 */
export function GroupPane({ group }: { group: Group }) {
  const stage = useActiveStage();
  const offers = useUiStore((s) => s.grabbed.length > 0);
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const [over, setOver] = useState(false);
  const [pending, setPending] = useState<PendingDrop | null>(null);
  // A group with a zone cannot be filled by hand.
  const takesNone = group.holds.kind === 'zone';
  const members = fittingOnStage(stage, group);
  const leftOut =
    stage.showSetup.groupsLeftOut.includes(group.id) && notSetUpOn(groupsOnStages, stage, group.id);

  const place = (cell: number, placed: readonly GroupMember[]) => {
    const { grabbed, grabbedInOrder, grab } = useUiStore.getState();
    // One thing alone brings its own shape, such as the cells of a matrix.
    const inOrder = grabbedInOrder && grabbed.length > 1;
    commands.placeInGroup(
      group.id,
      cell,
      placed.map((member) => member.id),
      inOrder,
    );
    grab([]);
  };

  /** Returns false when nothing grabbed is new to the group. */
  const layDown = (e: MouseEvent): boolean => {
    const { grabbed } = useUiStore.getState();
    const held = new Set(groupGridOf(stage, group.id)?.cells);
    const added = pickedMembers(stage, group, grabbed).filter((member) => !held.has(member.id));
    if (takesNone || added.length === 0) return false;
    const under = e.target instanceof Element ? e.target.closest('[data-empty-cell]') : null;
    const cell = Number(under?.getAttribute('data-empty-cell') ?? 0);
    if (bringsSeveralNames(added, grabbed)) {
      setPending({ x: e.clientX, y: e.clientY, cell, members: added });
    } else {
      place(cell, added);
    }
    return true;
  };

  const onPointerUp = (e: MouseEvent) => {
    if (!useUiStore.getState().carrying) return;
    setOver(false);
    layDown(e);
  };

  // In the capture phase, so the click that adds what is grabbed does not select a cell.
  const onClickCapture = (e: MouseEvent) => {
    if (useUiStore.getState().carrying || !layDown(e)) return;
    e.stopPropagation();
    e.preventDefault();
  };

  return (
    <div
      className={cx(
        'group-pane',
        offers && !takesNone && over && 'is-drop',
        offers && takesNone && 'refuses-drop',
      )}
      onPointerEnter={() => setOver(true)}
      onPointerLeave={() => setOver(false)}
      onPointerUp={onPointerUp}
    >
      <div className="group-pane-body" onClickCapture={onClickCapture}>
        {leftOut ? (
          <EmptyState>{`left out on ${stage.name}`}</EmptyState>
        ) : isSceneGroup(group) ? (
          <SceneTable group={group} members={members} />
        ) : (
          <GroupGrid group={group} members={members} />
        )}
      </div>
      {pending ? (
        <ContextMenu
          x={pending.x}
          y={pending.y}
          onClose={() => setPending(null)}
          items={[
            { label: 'All', onSelect: () => place(pending.cell, pending.members) },
            ...namesOf(pending.members).map((name, index) => ({
              label: name,
              startsPart: index === 0,
              onSelect: () =>
                place(
                  pending.cell,
                  pending.members.filter((member) => member.label === name),
                ),
            })),
          ]}
        />
      ) : null}
    </div>
  );
}

import { useState, type MouseEvent } from 'react';
import { Button } from '../../atoms/Button';
import { FoldChevron } from '../../atoms/FoldChevron';
import { DisclosureButton } from '../../molecules/DisclosureButton';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { toggled } from '../../lib/toggled';
import { siblingNumbers } from '../../lib/siblingNames';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import { InlineEdit } from '../../molecules/InlineEdit';
import { fixtureTypeOf } from '../../show/fixtureDisplay';
import type { Capability, GroupGrid, Scene, Stage } from '../../protocol/wireTypes';
import type { SceneGroup } from '../../show/groupTypes';
import type { GroupMember } from '../../show/groupFill';
import { findCapability } from '../../show/fixtureParts';
import { sceneSettings, settingOfValue } from '../../show/sceneSettings';
import { groupGridOf } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useDeleteBlockedReason, useSelection } from '../../state/useShowViews';
import { EmptyState } from '../../atoms/EmptyState';
import { cx } from '../../lib/cx';
import { EMPTY_GROUP } from './GroupGrid';
import { fxChainItem } from '../fx-chain/showInFxChain';
import { SceneValueMenu } from './SceneValueMenu';

/** The same capability on all fixtures of a type, as one row that opens to the fixtures. */
interface CapabilityRow {
  readonly key: string;
  readonly label: string;
  readonly typeName: string;
  readonly members: GroupMember[];
}

interface EditedField {
  readonly x: number;
  readonly y: number;
  readonly sceneId: string;
  readonly members: readonly GroupMember[];
}

/**
 * What a Scene group sends: a row per capability, a column per scene. A value in the row of a type goes to
 * all of its fixtures; if they differ it reads `various`. An empty field sends nothing.
 */
export function SceneTable({
  group,
  members,
}: {
  group: SceneGroup;
  members: ReadonlyMap<string, GroupMember>;
}) {
  const stage = useActiveStage();
  const grid = groupGridOf(stage, group.id);
  const [openRows, setOpenRows] = useState<ReadonlySet<string>>(new Set());
  const [edited, setEdited] = useState<EditedField | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; items: ContextMenuItem[] } | null>(null);

  const rows = new Map<string, CapabilityRow>();
  for (const id of grid?.cells ?? []) {
    const member = id === null ? undefined : members.get(id);
    if (!member) continue;
    const fixtureType = fixtureTypeOf(stage.fixtureTypes, member.fixture);
    const key = `${fixtureType?.id}/${member.label}`;
    const row = rows.get(key);
    if (row) row.members.push(member);
    else {
      rows.set(key, {
        key,
        label: member.label,
        typeName: fixtureType?.name ?? '',
        members: [member],
      });
    }
  }

  const toggle = (key: string) => setOpenRows(toggled(openRows, key));

  const fields = (held: readonly GroupMember[]) =>
    group.content.scenes.map((scene) => (
      <td key={scene.id}>
        <SceneField
          grid={grid}
          capability={capabilityOf(stage, held[0])}
          scene={scene}
          members={held}
          onOpen={(x, y) => setEdited({ x, y, sceneId: scene.id, members: held })}
        />
      </td>
    ));
  const openMenu = (held: readonly GroupMember[], own: ContextMenuItem[]) => (e: MouseEvent) => {
    e.preventDefault();
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        ...own,
        {
          label: `Remove from ${group.name}`,
          deletes: true,
          onSelect: () =>
            commands.removeFromGroup(
              group.id,
              held.map((member) => member.id),
            ),
        },
      ],
    });
  };

  return (
    <>
      <div className={cx('scene-table-frame', rows.size === 0 && 'is-empty')}>
        <table className="scene-table">
          <thead>
            <tr>
              <th className="scene-table-channel">capability</th>
              {group.content.scenes.map((scene) => (
                <SceneHead key={scene.id} group={group} scene={scene} openMenu={setMenu} />
              ))}
            </tr>
          </thead>
          <tbody>
            {[...rows.values()].flatMap((row) => {
              const open = openRows.has(row.key);
              return [
                <tr key={row.key} onContextMenu={openMenu(row.members, [])}>
                  <td>
                    <span className="scene-table-name">
                      <DisclosureButton
                        className="tree-node-expand"
                        expanded={open}
                        label={open ? 'Hide the fixtures' : 'Show the fixtures'}
                        onToggle={() => toggle(row.key)}
                      >
                        <FoldChevron direction={open ? 'down' : 'right'} />
                      </DisclosureButton>
                      {row.label}
                      <small>
                        {row.typeName}{' '}
                        <span className="scene-table-count">{row.members.length}</span>
                      </small>
                    </span>
                  </td>
                  {fields(row.members)}
                </tr>,
                ...(open
                  ? row.members.map((member) => (
                      <tr
                        key={member.id}
                        onContextMenu={openMenu(
                          [member],
                          [fxChainItem(member.fixture.id, member.id)],
                        )}
                      >
                        <td>
                          <span className="scene-table-name is-fixture">
                            <b>{member.number}</b>
                            <small>{member.label}</small>
                          </span>
                        </td>
                        {fields([member])}
                      </tr>
                    ))
                  : []),
              ];
            })}
          </tbody>
        </table>
        {rows.size === 0 ? <EmptyState>{EMPTY_GROUP}</EmptyState> : null}
        <Button
          className="ghost-track scene-table-create"
          onClick={() => commands.addScene(group.id)}
        >
          <span className="ghost-track-label">+ scene</span>
        </Button>
      </div>
      {edited ? (
        <SceneValueMenu
          x={edited.x}
          y={edited.y}
          capability={capabilityOf(stage, edited.members[0])}
          onPick={(value) =>
            commands.setSceneValue(
              group.id,
              edited.members.map((member) => member.id),
              edited.sceneId,
              value,
            )
          }
          onClose={() => setEdited(null)}
        />
      ) : null}
      {menu ? <ContextMenu {...menu} onClose={() => setMenu(null)} /> : null}
    </>
  );
}

function capabilityOf(stage: Stage, member: GroupMember | undefined): Capability | null {
  const fixtureType = member && fixtureTypeOf(stage.fixtureTypes, member.fixture);
  return fixtureType ? findCapability(fixtureType, member.capabilityId) : null;
}

/** The head of a column. A click selects the scene, a double-click renames it. */
function SceneHead({
  group,
  scene,
  openMenu,
}: {
  group: SceneGroup;
  scene: Scene;
  openMenu: (menu: { x: number; y: number; items: ContextMenuItem[] }) => void;
}) {
  const renaming = useUiStore((s) => s.inlineRenameId === scene.id);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const blocked = useDeleteBlockedReason()(scene.id);
  const select = useUiStore((s) => s.select);
  const selected = useSelection();
  const isSelected = selected?.kind === 'scene' && selected.sceneId === scene.id;
  const number = siblingNumbers(group.content.scenes).get(scene.id);
  return (
    <th
      className={cx('scene-table-scene', isSelected && 'is-selected')}
      title={number === undefined ? scene.name : `${scene.name} ${number}`}
      onClick={() => select({ kind: 'scene', groupId: group.id, sceneId: scene.id })}
      onDoubleClick={() => startInlineRename(scene.id)}
      onContextMenu={(e) => {
        e.preventDefault();
        openMenu({
          x: e.clientX,
          y: e.clientY,
          items: [
            { label: 'Rename', onSelect: () => startInlineRename(scene.id) },
            {
              label: 'Delete',
              deletes: true,
              disabled: blocked !== null,
              title: blocked ?? undefined,
              onSelect: () => commands.removeScene(group.id, scene.id),
            },
          ],
        });
      }}
    >
      {renaming ? (
        <InlineEdit
          label={scene.name}
          onRename={(name) => commands.renameScene(group.id, scene.id, name)}
          onDone={clearInlineRename}
        />
      ) : (
        <NameWithSuffix name={scene.name} number={number} shortens />
      )}
    </th>
  );
}

/** A click opens the values. */
function SceneField({
  grid,
  capability,
  scene,
  members,
  onOpen,
}: {
  grid: GroupGrid | undefined;
  /** For the name of the setting that holds the value. */
  capability: Capability | null;
  scene: Scene;
  members: readonly GroupMember[];
  onOpen: (x: number, y: number) => void;
}) {
  const values = new Set(members.map((member) => grid?.sceneAssignments?.[member.id]?.[scene.id]));
  const [value] = values;
  // A value is shown as the setting that holds it.
  const setting =
    value !== undefined && capability
      ? settingOfValue(sceneSettings(capability), value)
      : undefined;
  const name = setting?.name;
  return (
    <button
      type="button"
      className="scene-field"
      data-empty={values.size === 1 && value === undefined ? '' : undefined}
      aria-label={`${scene.name}: ${values.size > 1 ? 'various' : (name ?? value ?? 'empty')}`}
      onClick={(e) => {
        const box = e.currentTarget.getBoundingClientRect();
        onOpen(box.left, box.bottom + 2);
      }}
    >
      {values.size > 1 ? (
        <span className="scene-field-various">various</span>
      ) : (
        <>
          <span className="scene-field-name shortens">
            {setting ? <NameWithSuffix name={setting.name} number={setting.number} /> : null}
          </span>
          <span className="scene-field-value">{value}</span>
        </>
      )}
    </button>
  );
}

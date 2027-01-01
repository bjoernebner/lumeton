import { useState, type CSSProperties, type MouseEvent } from 'react';
import { EmptyState } from '../../atoms/EmptyState';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { cx } from '../../lib/cx';
import { ContextMenu } from '../../molecules/ContextMenu';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import type { Group, Stage } from '../../protocol/wireTypes';
import {
  capabilityInstanceKind,
  capabilityInstanceLabel,
  capabilityNumber,
  findCapabilityInstance,
  fixtureTypeOf,
} from '../../show/fixtureDisplay';
import type { HeldBy } from '../../show/fixtureParts';
import { groupHeldBy } from '../../show/groupTypes';
import { groupsOnStageOf, zoneAssignmentOf, zoneName } from '../../show/zones';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';
import { accentColorCss } from '../../theme/colorPalette';
import { fxChainItem } from '../fx-chain/showInFxChain';
import { useAssignSubject } from './assignSubject';
import { GroupPane } from './GroupPane';

/**
 * The field of `assign`: the grid or scene table of the open group (`GroupPane`), or the capabilities in a
 * zone (`ZoneTiles`).
 */
export function AssignField() {
  const subject = useAssignSubject();
  const zones = useEngineStore((s) => s.show.zones);
  if (!subject) {
    return (
      <>
        <WorkspaceBar>
          <WorkspaceBarTitle kind="grid" />
        </WorkspaceBar>
        <EmptyState>no group in the show</EmptyState>
      </>
    );
  }
  if (subject.holds !== 'zone') {
    return (
      <>
        <WorkspaceBar>
          <WorkspaceBarTitle kind={subject.holds} name={subject.group.name} />
        </WorkspaceBar>
        <GroupPane key={subject.group.id} group={subject.group} />
      </>
    );
  }
  return (
    <>
      <WorkspaceBar>
        <WorkspaceBarTitle kind="zone" name={zoneName(zones, subject.zoneId)} />
      </WorkspaceBar>
      <ZoneTiles
        key={`${subject.group?.id ?? ''}/${subject.zoneId ?? ''}`}
        group={subject.group}
        zoneId={subject.zoneId}
      />
    </>
  );
}

interface ZoneTile {
  readonly id: string;
  readonly fixtureId: string;
  readonly number: string;
  readonly label: string;
  readonly kind: HeldBy | null;
}

/** From left to right. For a group only those of its kind. */
function zoneTiles(stage: Stage, instanceIds: readonly string[], group: Group | null): ZoneTile[] {
  const kind = group ? groupHeldBy(group.content.type) : null;
  return instanceIds.flatMap((id) => {
    const found = findCapabilityInstance(stage.fixtures, id);
    const fixtureType = found && fixtureTypeOf(stage.fixtureTypes, found.fixture);
    if (!found || !fixtureType) return [];
    const tileKind = capabilityInstanceKind(fixtureType, found.capability);
    if (kind !== null && tileKind !== kind) return [];
    return [
      {
        id,
        fixtureId: found.fixture.id,
        number: capabilityNumber({ ...found, fixtureType }),
        label: capabilityInstanceLabel(fixtureType, found.capability),
        kind: tileKind,
      },
    ];
  });
}

/**
 * The capabilities in the box of a zone, one tile each. For a group a click on a tile excludes it on this
 * stage or takes it back. What is dropped here grows the box, except for `All`.
 */
function ZoneTiles({ group, zoneId }: { group: Group | null; zoneId: string | null }) {
  const stage = useActiveStage();
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const zone = zoneName(
    useEngineStore((s) => s.show.zones),
    zoneId,
  );
  const offers = useUiStore((s) => s.grabbed.length > 0);
  const [over, setOver] = useState(false);
  const [menu, setMenu] = useState<{ x: number; y: number; tile: ZoneTile } | null>(null);
  const inZone = groupsOnStageOf(groupsOnStages, stage.id)?.zones.find(
    (item) => item.zoneId === zoneId,
  );
  const excluded = (group && zoneAssignmentOf(stage, group.id)?.excluded) ?? [];
  const tiles = inZone ? zoneTiles(stage, inZone.instanceIds, group) : [];

  // The zone `All` is the whole stage already.
  const growAroundGrabbed = () => {
    const { grabbed, grab } = useUiStore.getState();
    if (zoneId !== null) commands.growZone(zoneId, grabbed);
    grab([]);
  };
  const onPointerUp = () => {
    setOver(false);
    if (useUiStore.getState().carrying) growAroundGrabbed();
  };
  // In the capture phase, so the click that adds what is grabbed does not reach a tile.
  const onClickCapture = (e: MouseEvent) => {
    const { carrying, grabbed } = useUiStore.getState();
    if (carrying || grabbed.length === 0) return;
    growAroundGrabbed();
    e.stopPropagation();
    e.preventDefault();
  };

  const openMenu = (e: MouseEvent, tile: ZoneTile) => {
    e.preventDefault();
    setMenu({ x: e.clientX, y: e.clientY, tile });
  };

  return (
    <div
      className={cx('group-pane', offers && over && 'is-drop')}
      onPointerEnter={() => setOver(true)}
      onPointerLeave={() => setOver(false)}
      onPointerUp={onPointerUp}
    >
      <div className="group-pane-body" onClickCapture={onClickCapture}>
        {tiles.length === 0 ? (
          <EmptyState>{`nothing in ${zone} on ${stage.name}`}</EmptyState>
        ) : (
          <div
            className="group-cells"
            role="group"
            aria-label={`Capabilities in ${zone}`}
            style={group ? ({ '--group-color': accentColorCss(group.color) } as CSSProperties) : {}}
          >
            {tiles.map((tile) => {
              const out = excluded.includes(tile.id);
              return (
                <button
                  type="button"
                  key={tile.id}
                  className={cx(
                    'group-cell',
                    'is-in-zone',
                    !group && 'is-any-kind',
                    out && 'is-left-out',
                  )}
                  title={tileTitle(tile, out, group, stage)}
                  onClick={
                    group
                      ? () => commands.setExcludedFromGroup(group.id, [tile.id], !out)
                      : undefined
                  }
                  onContextMenu={(e) => openMenu(e, tile)}
                >
                  <b>{tile.number}</b>
                  <span className="group-cell-label">
                    {!group && tile.kind ? <TypeSymbol type={tile.kind} decorative /> : null}
                    <span className="shortens">{tile.label}</span>
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={[fxChainItem(menu.tile.fixtureId, menu.tile.id)]}
        />
      ) : null}
    </div>
  );
}

function tileTitle(tile: ZoneTile, out: boolean, group: Group | null, stage: Stage): string {
  const name = `${tile.number} ${tile.label}`;
  if (group && out) return `${name}: left out of ${group.name} on ${stage.name}`;
  if (group) return `${name}: plays in ${group.name} on ${stage.name}`;
  return name;
}

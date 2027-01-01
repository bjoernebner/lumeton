import { type DragEvent, useMemo, useState, type MouseEvent as ReactMouseEvent } from 'react';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { cx } from '../../lib/cx';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { RowOrDropdown } from '../../molecules/RowOrDropdown';
import { SelectInput } from '../../molecules/SelectInput';
import { shownMapUniverse } from '../../show/fixturePatch';
import { patchDragOf, startPatchDrag, type PatchDrag } from '../../hooks/patchDrag';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useActiveStage, useSelection, useStageFixtures } from '../../state/useShowViews';
import { useUiStore } from '../../state/uiStore';
import { fixtureIdOf } from '../../state/selection';
import {
  ADDRESS_COUNT,
  MAP_GAP_PX,
  MAP_TILE_PX,
  addressAt,
  freeAddresses,
  gridArea,
  landingsFrom,
  mapFixtures,
  mapSegments,
  rowSpans,
  type MapSegment,
} from './dmxMapLayout';
import { useMapColumns } from './useMapColumns';
import type { Stage, StageUniverses, UniverseNumber } from '../../protocol/wireTypes';
import { CommitField } from '../../atoms/CommitField';
import { AddButton } from '../../molecules/AddButton';
import { ContextMenu } from '../../molecules/ContextMenu';
import { rowMenu } from '../../molecules/rowMenu';
import { newUniverseFieldId, proposedUniverse } from '../../show/fixturePatch';

/** A narrower row shows only the address. */
const NAMED_BLOCK_TILES = 3;

/** `overlaps` when fixtures that stay listen there. `fits` is false when one goes past address 512. */
type DropTarget = {
  first: number;
  last: number;
  fits: boolean;
  landings: readonly { first: number; last: number; overlaps: boolean }[];
};

/** A free address. */
function DmxCell({ address, columns }: { address: number; columns: number }) {
  return (
    <span
      data-address={address}
      className="dmx-map-cell"
      style={gridArea(address, address, columns)}
      title={`ch ${address} · free`}
    >
      {address}
    </span>
  );
}

/** The part of a fixture in one row. */
function DmxBlock({
  segment,
  columns,
  selected,
}: {
  segment: MapSegment;
  columns: number;
  selected: boolean;
}) {
  const selectFixture = useUiStore((s) => s.selectFixture);
  const { fixture, first, last, opensFixture, continues } = segment;
  const addresses = Array.from({ length: last - first + 1 }, (_, i) => first + i);
  return (
    <div
      className={cx(
        'dmx-block',
        !opensFixture && 'continued',
        continues && 'continues',
        selected && 'selected',
        fixture.problem && 'problem',
      )}
      style={gridArea(first, last, columns)}
      title={fixture.problem ? `${fixture.label} · ${fixture.problem}` : fixture.label}
      draggable
      onDragStart={(e) => {
        selectFixture(fixture.fixtureId);
        e.dataTransfer.effectAllowed = 'move';
        startPatchDrag(e, { kind: 'fixtures', fixtures: [fixture] });
      }}
      onClick={() => selectFixture(fixture.fixtureId)}
    >
      {addresses.map((address) => (
        <span key={address} className="dmx-block-channel" />
      ))}
      <span className="dmx-block-label">
        <span className={cx('dmx-block-start', !opensFixture && 'is-continued')}>
          {fixture.first}
        </span>
        {opensFixture && last - first + 1 >= NAMED_BLOCK_TILES ? (
          <span className="dmx-block-name shortens">{fixture.typeName}</span>
        ) : null}
      </span>
    </div>
  );
}

/**
 * The 512 addresses of a universe with a block per fixture. Dropping a type patches a new fixture, dragging a
 * block or rows of the fixture list moves them. Overlaps are allowed and marked. It shows no levels.
 */
export function DmxMapPanel() {
  const stageFixtures = useStageFixtures();
  const universes = useActiveStage().universes;
  const universe = shownMapUniverse(
    useUiStore((s) => s.dmxMapUniverse),
    universes,
  );
  const setUniverse = useUiStore((s) => s.setDmxMapUniverse);
  const fixturePatches = useEngineStore((s) => s.fixturePatches);
  const selectedFixtureId = fixtureIdOf(useSelection());
  const [dropTarget, setDropTarget] = useState<DropTarget | null>(null);
  const { gridRef, columns } = useMapColumns();

  const fixtures = useMemo(
    () => mapFixtures(stageFixtures, fixturePatches, universe),
    [stageFixtures, fixturePatches, universe],
  );
  const segments = useMemo(
    () => (columns > 0 ? mapSegments(fixtures, columns) : []),
    [fixtures, columns],
  );
  const free = useMemo(() => freeAddresses(fixtures), [fixtures]);

  const dropTargetOf = (e: DragEvent<HTMLDivElement>, drag: PatchDrag): DropTarget | null => {
    const first = addressAt(e.currentTarget, columns, e.clientX, e.clientY);
    if (first === null) return null;
    const moved = drag.kind === 'fixtures' ? drag.fixtures : [];
    const dropped: readonly { channelCount: number }[] =
      drag.kind === 'fixtures' ? drag.fixtures : [drag];
    const staying = fixtures.filter(
      ({ fixtureId }) => !moved.some((item) => item.fixtureId === fixtureId),
    );
    const landings = landingsFrom(first, dropped).map((landing) => ({
      first: landing.first,
      last: landing.last,
      overlaps: staying.some(
        (fixture) => fixture.first <= landing.last && landing.first <= fixture.last,
      ),
    }));
    const last = landings.at(-1)?.last ?? first;
    return { first, last, fits: last <= ADDRESS_COUNT, landings };
  };

  const onGridDragOver = (e: DragEvent<HTMLDivElement>) => {
    const drag = patchDragOf(e);
    if (!drag) return;
    const target = dropTargetOf(e, drag);
    if (target?.first !== dropTarget?.first || target?.last !== dropTarget?.last) {
      setDropTarget(target);
    }
    if (!target?.fits) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = drag.kind === 'fixtures' ? 'move' : 'copy';
  };

  const onGridDragLeave = (e: DragEvent<HTMLDivElement>) => {
    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropTarget(null);
  };

  const onGridDrop = (e: DragEvent<HTMLDivElement>) => {
    setDropTarget(null);
    const drag = patchDragOf(e);
    const target = drag ? dropTargetOf(e, drag) : null;
    if (!drag || !target?.fits) return;
    e.preventDefault();
    if (drag.kind === 'fixtureType') {
      const address = { universe, address: target.first };
      commands.patchFixture(drag.fixtureTypeId, { kind: 'at', address });
      return;
    }
    commands.moveFixturesTo(
      landingsFrom(target.first, drag.fixtures).map(({ fixtureId, first }) => ({
        fixtureId,
        startAddress: { universe, address: first },
      })),
    );
  };

  return (
    <section className="dmx-map-pane" aria-label="DMX map">
      <WorkspaceBar>
        <WorkspaceBarTitle kind="dmx" />
        <UniverseTabs universes={universes} shown={universe} onSelect={setUniverse} />
        <NewUniverse />
      </WorkspaceBar>
      <div className="dmx-map-scroll">
        <div
          ref={gridRef}
          className="dmx-map-grid"
          style={{
            gridTemplateColumns: `repeat(${columns}, ${MAP_TILE_PX}px)`,
            gridAutoRows: `${MAP_TILE_PX}px`,
            gap: `${MAP_GAP_PX}px`,
          }}
          onDragOver={onGridDragOver}
          onDragLeave={onGridDragLeave}
          onDrop={onGridDrop}
        >
          {columns > 0 &&
            free.map((address) => <DmxCell key={address} address={address} columns={columns} />)}
          {segments.map((segment) => (
            <DmxBlock
              key={`${segment.fixture.fixtureId}-${segment.first}`}
              segment={segment}
              columns={columns}
              selected={segment.fixture.fixtureId === selectedFixtureId}
            />
          ))}
          {dropTarget ? <DropMarks target={dropTarget} columns={columns} /> : null}
        </div>
      </div>
    </section>
  );
}

/**
 * A tab per universe, or a dropdown if they do not fit. The menu can delete an empty universe, but not the
 * last one.
 */
function UniverseTabs({
  universes,
  shown,
  onSelect,
}: {
  universes: StageUniverses;
  shown: number;
  onSelect: (universe: number) => void;
}) {
  const options = useMemo(
    () =>
      universes.map((universe) => ({
        value: String(universe),
        label: `universe ${universe}`,
      })),
    [universes],
  );
  const stage = useActiveStage();
  const [menu, setMenu] = useState<{ x: number; y: number; universe: number } | null>(null);
  const openMenu = (universe: number, e: ReactMouseEvent) => {
    e.preventDefault();
    setMenu({ x: e.clientX, y: e.clientY, universe });
  };
  const blocked = menu
    ? universes.length === 1
      ? 'A stage keeps at least one universe'
      : universeTakenBy(stage, menu.universe)
    : null;
  return (
    <>
      <RowOrDropdown
        className="dmx-map-tabs"
        renderRow={() => (
          <SegmentedControl
            options={options}
            selected={String(shown)}
            ariaLabel="Universe the DMX map shows"
            onSelect={(value) => onSelect(Number(value))}
            onOptionContextMenu={(value, e) => openMenu(Number(value), e)}
          />
        )}
        dropdown={
          <span className="dmx-map-tabs-dropdown" onContextMenu={(e) => openMenu(shown, e)}>
            <SelectInput
              form="key"
              steadyWidth
              value={String(shown)}
              options={options}
              ariaLabel="Universe the DMX map shows"
              onChange={(value) => onSelect(Number(value))}
            />
          </span>
        }
      />
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={rowMenu({
            remove: () => commands.removeUniverse(menu.universe),
            removeBlockedBy: blocked,
          })}
        />
      ) : null}
    </>
  );
}

/** "Fixture 3", "Fixture 3 and 6", "Fixture 1, 2 and 3". */
function fixtureList(numbers: readonly number[]): string {
  const listed =
    numbers.length === 1
      ? String(numbers[0])
      : `${numbers.slice(0, -1).join(', ')} and ${numbers[numbers.length - 1]}`;
  return `Fixture ${listed}`;
}

/** Why the universe cannot be deleted, or null. */
function universeTakenBy(stage: Stage, universe: UniverseNumber): string | null {
  const numbers = stage.fixtures
    .filter((fixture) => fixture.startAddress.universe === universe)
    .map((fixture) => fixture.number)
    .toSorted((a, b) => a - b);
  if (numbers.length === 0) return null;
  return `${fixtureList(numbers)} ${numbers.length === 1 ? 'is' : 'are'} patched here`;
}

const UNIVERSE_CHECK = {
  field: 'Universe',
  refusal: (text: string) => (/^\d+$/.test(text.trim()) ? null : 'write a whole number, like 7.'),
};

/**
 * `+` opens a field with the next number. The universe is added when the field is confirmed; Escape takes the
 * proposed number.
 */
function NewUniverse() {
  const stage = useActiveStage();
  const naming = useUiStore((s) => s.inlineRenameId === newUniverseFieldId(stage.id));
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const proposal = proposedUniverse(stage.universes);
  if (!naming) {
    return <AddButton title="New universe" action={{ add: commands.proposeUniverse }} />;
  }
  return (
    <span className="dmx-map-new-universe">
      universe
      <CommitField
        value={String(proposal)}
        className="value-field dmx-map-universe-field"
        ariaLabel="Universe number"
        check={UNIVERSE_CHECK}
        autoFocus
        selectOnMount
        commitUnchanged
        onCommit={(typed) => commands.addUniverse(Number(typed))}
        onEscape={() => {
          clearInlineRename();
          commands.addUniverse(proposal);
        }}
        onBlurDone={clearInlineRename}
      />
    </span>
  );
}

/** One mark per fixture. Hatched where it is taken, all of them when one goes past 512. */
function DropMarks({ target, columns }: { target: DropTarget; columns: number }) {
  return target.landings.flatMap(({ first, last, overlaps }) =>
    rowSpans(first, Math.min(last, ADDRESS_COUNT), columns).map((row) => (
      <span
        key={row.first}
        className={cx('dmx-drop-mark', (overlaps || !target.fits) && 'taken')}
        style={gridArea(row.first, row.last, columns)}
      />
    )),
  );
}

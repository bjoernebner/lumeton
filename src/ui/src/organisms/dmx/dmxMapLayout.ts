import { fixtureLabel, fixtureTypeOf, type StageFixtures } from '../../show/fixtureDisplay';
import { channelCountOf } from '../../show/fixtureParts';
import { patchProblemText } from '../../show/fixturePatch';
import type { FixturePatch } from '../../protocol/wireTypes';

export const ADDRESS_COUNT = 512;
/** A tile is an address. The width of the panel decides how many fit into a row. */
export const MAP_TILE_PX = 24;
export const MAP_GAP_PX = 2;

export function mapColumns(gridWidth: number): number {
  return Math.max(1, Math.floor((gridWidth + MAP_GAP_PX) / (MAP_TILE_PX + MAP_GAP_PX)));
}

export type MapFixture = {
  fixtureId: string;
  label: string;
  typeName: string;
  first: number;
  last: number;
  /** Also counts channels past 512. */
  channelCount: number;
  problem: string | null;
};

/** A fixture continues in the next row, like text. */
export type MapSegment = {
  fixture: MapFixture;
  first: number;
  last: number;
  opensFixture: boolean;
  continues: boolean;
};

/** A fixture past 512 is drawn up to 512, so it can be dragged back. */
export function mapFixtures(
  stageFixtures: StageFixtures,
  patches: readonly FixturePatch[],
  universe: number,
): MapFixture[] {
  return patches.flatMap((patch) => {
    const fixture = stageFixtures.fixtures.find((item) => item.id === patch.fixtureId);
    if (!fixture || fixture.startAddress.universe !== universe) return [];
    const range =
      patch.addresses ??
      (patch.problem?.kind === 'pastUniverseEnd'
        ? { first: fixture.startAddress.address, last: ADDRESS_COUNT }
        : null);
    if (!range) return [];
    const fixtureType = fixtureTypeOf(stageFixtures.fixtureTypes, fixture);
    return [
      {
        fixtureId: fixture.id,
        label: fixtureLabel(fixture, stageFixtures.fixtureTypes),
        typeName: fixtureType?.name ?? 'Fixture',
        first: range.first,
        last: range.last,
        channelCount: fixtureType ? channelCountOf(fixtureType) : 0,
        problem: patch.problem ? patchProblemText(patch.problem, stageFixtures) : null,
      },
    ];
  });
}

/** Split at the ends of the rows. */
export function rowSpans(
  first: number,
  last: number,
  columns: number,
): { first: number; last: number }[] {
  const spans = [];
  for (let start = first; start <= last;) {
    const end = Math.min(last, Math.ceil(start / columns) * columns);
    spans.push({ first: start, last: end });
    start = end + 1;
  }
  return spans;
}

export function mapSegments(fixtures: readonly MapFixture[], columns: number): MapSegment[] {
  return fixtures.flatMap((fixture) =>
    rowSpans(fixture.first, fixture.last, columns).map(({ first, last }) => ({
      fixture,
      first,
      last,
      opensFixture: first === fixture.first,
      continues: last < fixture.last,
    })),
  );
}

export function freeAddresses(fixtures: readonly MapFixture[]): number[] {
  const taken = new Set(
    fixtures.flatMap((fixture) =>
      Array.from({ length: fixture.last - fixture.first + 1 }, (_, i) => fixture.first + i),
    ),
  );
  return Array.from({ length: ADDRESS_COUNT }, (_, i) => i + 1).filter(
    (address) => !taken.has(address),
  );
}

/** Both must lie in one row. */
export function gridArea(first: number, last: number, columns: number) {
  return {
    gridRow: Math.ceil(first / columns),
    gridColumn: `${((first - 1) % columns) + 1} / span ${last - first + 1}`,
  };
}

/** Where dropped things land: the first at `first`, each other one right behind the one before. */
export function landingsFrom<T extends { readonly channelCount: number }>(
  first: number,
  dropped: readonly T[],
): (T & { first: number; last: number })[] {
  let next = first;
  return dropped.map((item) => {
    const start = next;
    next += Math.max(item.channelCount, 1);
    return { ...item, first: start, last: next - 1 };
  });
}

/** Computed from the grid, because blocks cover the tiles. */
export function addressAt(
  grid: HTMLElement,
  columns: number,
  clientX: number,
  clientY: number,
): number | null {
  const box = grid.getBoundingClientRect();
  const column = Math.floor((clientX - box.left) / (MAP_TILE_PX + MAP_GAP_PX));
  const row = Math.floor((clientY - box.top) / (MAP_TILE_PX + MAP_GAP_PX));
  if (column < 0 || column >= columns || row < 0) return null;
  const address = row * columns + column + 1;
  return address <= ADDRESS_COUNT ? address : null;
}

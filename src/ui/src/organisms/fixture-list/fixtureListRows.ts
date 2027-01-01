import type { Fixture, FixtureType, Stage } from '../../protocol/wireTypes';
import { fixtureTypeOf } from '../../show/fixtureDisplay';
import { partIdsUnder } from '../../show/fixtureParts';
import { byPatchOrder } from '../../show/fixturePatch';
import {
  pickedFixture,
  pickedPart,
  pickKey,
  type Picked,
  type PickTree,
} from '../../show/lampPick';

/**
 * What the list is for. A click does the same as on the stage beside it.
 *
 * - `explain` (`monitor`): chooses what the FX Chain explains.
 * - `build` (`patch`): selects and edits fixtures.
 * - `fill` (`assign`): grabs what a drag or a click into the grid of the group then adds. Lists only what
 *   fits the group (`OpenGroupFill`).
 * - `read` (`patch`, a library stage): only opens and closes rows.
 */
export type FixtureListUse = 'explain' | 'build' | 'fill' | 'read';

export interface FixtureListScope {
  readonly use: FixtureListUse;
  /** The active stage or a library stage. */
  readonly stage: Stage;
  /** Null unless the list fills a group. */
  readonly fill: OpenGroupFill | null;
  /** Of the listed capabilities. */
  readonly tree: PickTree;
}

/** By instance id. */
export interface OpenGroupFill {
  /** `no Dim on Club Stage`, for an empty list. */
  readonly none: string;
  readonly color: string;
  readonly held: ReadonlySet<string>;
  readonly fitting: ReadonlySet<string>;
}

export interface FixtureListRow {
  readonly fixture: Fixture;
  readonly fixtureType: FixtureType | null;
}

export interface TypedFixtureRow extends FixtureListRow {
  readonly fixtureType: FixtureType;
}

/** In patch order. */
export function fixtureListRows(
  stage: Stage,
  fill: OpenGroupFill | null,
): readonly FixtureListRow[] {
  return stage.fixtures
    .filter((fixture) => !fill || fixture.capabilityInstances.some((i) => fill.fitting.has(i.id)))
    .toSorted(byPatchOrder)
    .map((fixture) => ({ fixture, fixtureType: fixtureTypeOf(stage.fixtureTypes, fixture) }));
}

/** The rows on the screen from top to bottom. */
export function rowsOnScreen(
  rows: readonly FixtureListRow[],
  tree: PickTree,
  open: ReadonlySet<string>,
): Picked[] {
  const downFrom = (row: Picked): Picked[] => [
    row,
    ...(open.has(pickKey(row)) ? tree.contentOf(row).flatMap(downFrom) : []),
  ];
  return rows.flatMap(({ fixture }) => downFrom(pickedFixture(fixture.id)));
}

/** The fixture and all of its parts. */
export function rowKeysOf({ fixture, fixtureType }: FixtureListRow): string[] {
  if (!fixtureType) return [];
  const partIds = fixtureType.parts.flatMap((part) => [...partIdsUnder(part)]);
  return [fixture.id, ...partIds.map((partId) => pickKey(pickedPart(fixture.id, partId)))];
}

/** The rows that must be open to show this one. */
export const rowKeysAbove = (tree: PickTree, row: Picked): string[] =>
  tree.pathTo(row).slice(0, -1).map(pickKey);

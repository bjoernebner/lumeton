import type {
  Fixture,
  FixturePatch,
  PatchAddress,
  PatchProblem,
  StageUniverses,
  UniverseNumber,
} from '../protocol/wireTypes';
import { fixtureLabelById, type StageFixtures } from './fixtureDisplay';

/** By universe and address, fixtures at the same address by number. */
export const byPatchOrder = (a: Fixture, b: Fixture) =>
  a.startAddress.universe - b.startAddress.universe ||
  a.startAddress.address - b.startAddress.address ||
  a.number - b.number;

/** `2.101`: universe and address. */
export function patchAddressText(at: PatchAddress): string {
  return `${at.universe}.${at.address}`;
}

/**
 * The index of an address over all universes of the stage, so a number field steps from `1.512` to the first
 * address of the next universe.
 */
export function patchAddressPlace(
  at: PatchAddress,
  universes: StageUniverses,
  addressesPerUniverse: number,
): number {
  return Math.max(0, universes.indexOf(at.universe)) * addressesPerUniverse + at.address;
}

export function patchAddressAtPlace(
  place: number,
  universes: StageUniverses,
  addressesPerUniverse: number,
): PatchAddress {
  const index = Math.round(place) - 1;
  const position = Math.min(Math.floor(index / addressesPerUniverse), universes.length - 1);
  return {
    universe: universes[position] ?? 1,
    address: (index % addressesPerUniverse) + 1,
  };
}

/** Null when the text is no address. The universe may be missing on the stage; typing it adds it. */
export function typedPatchAddress(text: string, addressesPerUniverse: number): PatchAddress | null {
  const typed = /^(\d+)\.(\d+)$/.exec(text.trim());
  if (!typed) return null;
  const universe = Number(typed[1]);
  const address = Number(typed[2]);
  return address >= 1 && address <= addressesPerUniverse ? { universe, address } : null;
}

/** Sorted. */
export function withUniverse(universes: StageUniverses, universe: UniverseNumber): StageUniverses {
  return [...universes, universe].sort((a, b) => a - b);
}

/** The id of the number field for a new universe, before it exists. */
export function newUniverseFieldId(stageId: string): string {
  return `${stageId}/new-universe`;
}

/** One after the highest. */
export function proposedUniverse(universes: StageUniverses): UniverseNumber {
  return Math.max(0, ...universes) + 1;
}

/** The chosen one, or if the stage lacks it the next lower one, else the first. */
export function shownMapUniverse(
  chosen: UniverseNumber,
  universes: StageUniverses,
): UniverseNumber {
  const lower = universes.filter((universe) => universe <= chosen);
  return lower[lower.length - 1] ?? universes[0] ?? 1;
}

/** Looks for a free start address in steps of `step` channels, `tries` times at most. Null without one. */
export function freeAddressBeside(
  patches: readonly FixturePatch[],
  fixture: Pick<Fixture, 'id' | 'startAddress'>,
  channelCount: number,
  { step, tries, lastAddress }: { step: number; tries: number; lastAddress: number },
): PatchAddress | null {
  const { universe, address } = fixture.startAddress;
  const taken = patches.flatMap((patch) =>
    patch.fixtureId !== fixture.id && patch.addresses?.universe === universe
      ? [patch.addresses]
      : [],
  );
  for (let count = 1; count <= tries; count++) {
    const first = address + count * step;
    const last = first + channelCount - 1;
    if (first < 1 || last > lastAddress) return null;
    if (taken.every((range) => range.last < first || range.first > last)) {
      return { universe, address: first };
    }
  }
  return null;
}

export function patchOf(
  patches: readonly FixturePatch[],
  fixtureId: string,
): FixturePatch | undefined {
  return patches.find((patch) => patch.fixtureId === fixtureId);
}

export function patchProblemText(problem: PatchProblem, stageFixtures: StageFixtures): string {
  switch (problem.kind) {
    case 'noFixtureType':
      return 'No fixture type yet';
    case 'noChannels':
      return 'Fixture type has no channels yet';
    case 'pastUniverseEnd':
      return `Channels run to ${problem.lastAddress}, past 512; the fixture sends nothing`;
    case 'overlap':
      return `Shares channels from ${problem.firstAddress} with ${problem.fixtureIds
        .map((id) => fixtureLabelById(stageFixtures, id))
        .join(', ')}`;
  }
}

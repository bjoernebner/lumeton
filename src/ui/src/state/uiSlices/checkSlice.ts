import type { CheckAnswers } from '../../show/checkAnswers';
import type { BeamWay } from '../../show/mountingFinder';
import type { UiSlice } from '../uiStore';

/**
 * The follow-up questions for a head that moves otherwise: the beam at rest, the beam after a tilt, and the
 * direction of the pan. Null until answered; a new answer clears those after it.
 */
export interface MountingAnswers {
  readonly home: BeamWay | null;
  readonly tilted: BeamWay | null;
  readonly pansAsTyped: boolean | null;
}

/**
 * The check of the real lights before the show. The answers are kept per stage until the app closes, never in
 * the show.
 */
export interface FixtureCheck {
  /** By stage id. */
  readonly answers: Readonly<Record<string, CheckAnswers>>;
  /** The fixture that is lit and asked about. Null while no check runs. */
  readonly fixtureId: string | null;
  /** The fixtures asked before, for `‹`, the last one at the end. */
  readonly back: readonly string[];
  readonly mounting: MountingAnswers;
  /** Counts the moves of the head, so `again` repeats one. */
  readonly sweep: number;
}

export const NO_MOUNTING: MountingAnswers = { home: null, tilted: null, pansAsTyped: null };

export const NO_CHECK: FixtureCheck = {
  answers: {},
  fixtureId: null,
  back: [],
  mounting: NO_MOUNTING,
  sweep: 0,
};

export interface CheckSlice {
  check: FixtureCheck;
  /** Used by `state/fixtureCheck.ts`. */
  setCheck: (check: FixtureCheck) => void;
}

export const createCheckSlice: UiSlice<CheckSlice> = (set) => ({
  check: NO_CHECK,
  setCheck: (check) => set({ check }),
});

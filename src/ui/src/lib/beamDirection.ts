import type { Fixture } from '../protocol/wireTypes';

export type StageOrthoView = 'top' | 'front' | 'side';

/** In degrees as in MVR. Unrotated, the fixture hangs and beams down. */
export type FixtureOrientation = Pick<Fixture, 'rotationXDeg' | 'rotationYDeg' | 'rotationZDeg'>;

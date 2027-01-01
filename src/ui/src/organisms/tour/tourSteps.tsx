import type { ReactNode } from 'react';
import type { TourStep } from '../../state/uiSlices/tourSlice';

/** An effect of the factory library, by its place there. */
interface TourEffect {
  readonly folder: 'dim' | 'color';
  readonly name: string;
}

interface StepCard {
  /** How many of the five bars are lit. */
  readonly bars: number;
  readonly title: string;
  readonly text: ReactNode;
  /** The effect to drag. */
  readonly effect?: TourEffect;
}

export const TOUR_BARS = [1, 2, 3, 4, 5];

export const TOUR_STEPS: Readonly<Record<TourStep, StepCard>> = {
  drag: {
    bars: 1,
    title: 'Drag Breathe onto this pad',
    text: 'Breathe is an effect: it says how the light moves.',
    effect: { folder: 'dim', name: 'Breathe' },
  },
  start: {
    bars: 2,
    title: 'Click its left edge',
    text: 'That starts the pad. The stop key under the column ends it.',
  },
  light: {
    bars: 2,
    title: 'There is your light',
    text: 'The preview shows the stage as your lamps would light it.',
  },
  color: {
    bars: 3,
    title: 'Now give it color',
    text: 'Drag Neon onto the pad beside it and start it the same way.',
    effect: { folder: 'color', name: 'Neon' },
  },
  speed: {
    bars: 4,
    title: 'Turn speed',
    text: 'Every column has its own knobs. The light follows at once.',
  },
  outlook: {
    bars: 5,
    title: 'That is how Lumeton works',
    text: (
      <>
        In <b>arrange</b> you lay the same effects out on a timeline, with or without music. In{' '}
        <b>patch</b> you put in your own lamps.
      </>
    ),
  },
};

export interface TourFacts {
  readonly dimPlaced: boolean;
  readonly dimPlays: boolean;
  readonly colorPlays: boolean;
  readonly speedTurned: boolean;
}

/**
 * The step to show, by what the user has done, however they did it. Until color plays it also goes
 * back: after an undo or a stop the stage is dark, and color without dim stays dark.
 */
export function stepDue(step: TourStep, facts: TourFacts): TourStep {
  if (step === 'outlook') return step;
  if (step !== 'speed') {
    if (!facts.dimPlaced) return 'drag';
    if (!facts.dimPlays) return 'start';
    if (!facts.colorPlays) return step === 'color' ? 'color' : 'light';
  }
  return facts.speedTurned ? 'outlook' : 'speed';
}

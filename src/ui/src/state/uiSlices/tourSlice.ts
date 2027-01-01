import { fieldPlaceOf } from '../uiLayout';
import type { UiSlice } from '../uiStore';

/** In their order. */
export type TourStep = 'drag' | 'start' | 'light' | 'color' | 'speed' | 'outlook';

type TourState =
  | { readonly kind: 'offered' }
  | { readonly kind: 'running'; readonly showId: string; readonly step: TourStep };

export interface TourSlice {
  tour: TourState | null;

  /** Shows the start picture. */
  offerTour: () => void;
  /** Shows `perform` with everything the steps point at in view. */
  runTour: (showId: string) => void;
  goToTourStep: (step: TourStep) => void;
  endTour: () => void;
}

export const createTourSlice: UiSlice<TourSlice> = (set) => ({
  tour: null,

  offerTour: () => set({ tour: { kind: 'offered' } }),
  runTour: (showId) =>
    set((s) => ({
      tour: { kind: 'running', showId, step: 'drag' },
      workspace: 'perform',
      fields: { ...s.fields, [fieldPlaceOf('perform')]: null },
      mixerFull: true,
      trackWindowStart: 0,
      padWindowStart: 0,
    })),
  goToTourStep: (step) =>
    set((s) => (s.tour?.kind === 'running' ? { tour: { ...s.tour, step } } : {})),
  endTour: () => set({ tour: null }),
});

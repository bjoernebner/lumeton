import { create, type StateCreator } from 'zustand';
import { isDesktopApp } from '../lib/desktopApp';
import { shareSelectionAcrossWindows } from './otherWindows';
import type { Selection } from './selection';
import { startLayout, type UiLayout } from './uiLayout';
import { createBrowserSlice, type BrowserSlice } from './uiSlices/browserSlice';
import { createCheckSlice, type CheckSlice } from './uiSlices/checkSlice';
import { createCurvesSlice, type CurvesSlice } from './uiSlices/curvesSlice';
import { createGraphSlice, type GraphSlice } from './uiSlices/graphSlice';
import {
  createSelectionSlice,
  selectionShownBy,
  type SelectionSlice,
} from './uiSlices/selectionSlice';
import { createSettingsSlice, type SettingsSlice } from './uiSlices/settingsSlice';
import { createShellSlice, type ShellSlice } from './uiSlices/shellSlice';
import { createProgramSlice, type ProgramSlice } from './uiSlices/programSlice';
import { createStageSlice, type StageSlice } from './uiSlices/stageSlice';
import { createTourSlice, type TourSlice } from './uiSlices/tourSlice';

/**
 * The state of the UI, a slice per area (`uiSlices/`). It is neither sent to the engine nor saved, so Lumeton
 * always opens with the default views. The selection is shared between windows (`otherWindows.ts`).
 */
export type UiState = UiLayout &
  SelectionSlice &
  ShellSlice &
  BrowserSlice &
  ProgramSlice &
  CurvesSlice &
  GraphSlice &
  StageSlice &
  CheckSlice &
  SettingsSlice &
  TourSlice;

/** The actions of a slice may set any field of the store. */
export type UiSlice<Slice> = StateCreator<UiState, [], [], Slice>;

export const useUiStore = create<UiState>()((...store) => ({
  ...startLayout(),
  ...createSelectionSlice(...store),
  ...createShellSlice(...store),
  ...createBrowserSlice(...store),
  ...createProgramSlice(...store),
  ...createCurvesSlice(...store),
  ...createGraphSlice(...store),
  ...createStageSlice(...store),
  ...createCheckSlice(...store),
  ...createSettingsSlice(...store),
  ...createTourSlice(...store),
}));

/** For code outside React. */
export const selectionNow = (): Selection | null => selectionShownBy(useUiStore.getState());

if (isDesktopApp) shareSelectionAcrossWindows(useUiStore);

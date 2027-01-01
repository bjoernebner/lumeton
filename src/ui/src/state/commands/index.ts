import { liveCommands } from './live';
import { prefsCommands } from './prefs';
import { showCommands } from './show';
import { programsCommands } from './programs';
import { programMarkersCommands } from './programMarkers';
import { mixerCommands } from './mixer';
import { clipCurvesCommands } from './clipCurves';
import { clipsCommands } from './clips';
import { performCommands } from './perform';
import { clipboardCommands } from './clipboard';
import { effectsCommands } from './effects';
import { libraryCommands } from './library';
import { fixtureTypesCommands } from './fixtureTypes';
import { fixturesCommands } from './fixtures';
import { groupsCommands } from './groups';
import { stageCommands } from './stage';
import { zonesCommands } from './zones';

/**
 * Everything the UI asks of the engine: whole documents for edits, console messages for knobs and the
 * transport.
 */
export const commands = {
  ...liveCommands,
  ...prefsCommands,
  ...showCommands,
  ...programsCommands,
  ...programMarkersCommands,
  ...mixerCommands,
  ...clipCurvesCommands,
  ...clipsCommands,
  ...performCommands,
  ...clipboardCommands,
  ...effectsCommands,
  ...libraryCommands,
  ...fixtureTypesCommands,
  ...fixturesCommands,
  ...groupsCommands,
  ...stageCommands,
  ...zonesCommands,
};

import { sendCommand } from '../connection';
import { blankProgram, uuid } from '../../show/blank';
import { allGroups } from '../../show/showLookup';
import { connectedStores } from '../connectedStores';
import { activeProgram, commitProgram, show, startInlineRename, withProgram } from './context';

/** The new program becomes active, unless the show plays. */
function openAddedProgram(programId: string) {
  if (!connectedStores()?.live.getState().playing) programsCommands.setActiveProgram(programId);
}

/** For tempo and meter see `programMarkers`. */
export const programsCommands = {
  addProgram: () => {
    const current = show();
    if (!current) return;
    const program = blankProgram(uuid(), allGroups(current));
    commitProgram(program);
    openAddedProgram(program.id);
    startInlineRename(program.id);
  },
  /** With new ids, at the end of the list. */
  duplicateProgram: (programId: string) => {
    const stored = show()?.programs.find((item) => item.id === programId);
    if (!stored) return;
    const copy = structuredClone(stored);
    copy.id = uuid();
    for (const marker of copy.markers) marker.id = uuid();
    for (const track of copy.tracks) {
      track.id = uuid();
      for (const { clip } of track.arrangementClips) clip.id = uuid();
      for (const placed of track.performClips) if (placed) placed.clip.id = uuid();
    }
    commitProgram(copy);
    openAddedProgram(copy.id);
  },
  moveProgram: (programId: string, index: number) =>
    sendCommand('program.move', { id: programId, index }),
  /** While playing, the engine starts the program from bar 1. */
  setActiveProgram: (programId: string) => {
    if (activeProgram()?.id !== programId) sendCommand('session.setActiveProgram', { programId });
  },
  renameProgram: (programId: string, name: string) =>
    withProgram(programId, (program) => {
      program.name = name;
    }),
  removeProgram: (programId: string) => sendCommand('program.remove', { id: programId }),
  setProgramAudioPath: (programId: string, audioPath: string | null) => {
    const stored = show()?.programs.find((program) => program.id === programId);
    // The same path is sent too, because a missing file may be back and the engine only looks for it then.
    if (stored?.audioPath === audioPath) commitProgram(stored);
    else
      withProgram(programId, (program) => {
        program.audioPath = audioPath;
      });
  },
  setProgramAudioOffsetMs: (programId: string, offsetMs: number) =>
    withProgram(programId, (program) => {
      program.audioOffsetMs = Math.round(offsetMs);
    }),
};

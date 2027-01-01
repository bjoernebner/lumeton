import type { Program } from '../protocol/wireTypes';
import { commands } from './commands';
import { reportDesktop } from './reportDesktop';

export function missingAudioTitle(program: Program): string {
  return `Audio file missing: ${program.audioPath ?? ''}`;
}

/** With the file dialog of the desktop app. */
export async function chooseProgramAudio(programId: string): Promise<void> {
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    const linked = await api.pickProgramAudio();
    if (linked == null) return;
    commands.setProgramAudioPath(programId, linked);
  } catch (err) {
    reportDesktop('Could not link audio', err);
  }
}

/** For a dropped file. It is only linked, not copied. */
export async function linkProgramAudioFile(programId: string, absolutePath: string): Promise<void> {
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    const linked = await api.linkProgramAudioPath(absolutePath);
    commands.setProgramAudioPath(programId, linked);
  } catch (err) {
    reportDesktop('Could not link audio', err);
  }
}

export function clearProgramAudio(programId: string): void {
  commands.setProgramAudioPath(programId, null);
}

export async function showProgramAudioInFolder(audioPath: string): Promise<void> {
  const api = window.lumetonDesktop;
  // In a browser these actions are disabled (`desktopOnly`).
  if (!api) return;
  try {
    await api.showAudioInFolder(audioPath);
  } catch (err) {
    reportDesktop('Could not open folder', err);
  }
}

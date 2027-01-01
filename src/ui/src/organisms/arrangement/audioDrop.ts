import type { DragEvent } from 'react';
import { linkProgramAudioFile } from '../../state/programAudio';
import { isDesktopApp } from '../../lib/desktopApp';
import { reportDesktop } from '../../state/reportDesktop';

/** Only in the desktop app, because a browser does not reveal the path. */
export function isAudioFileDrag(e: DragEvent): boolean {
  return isDesktopApp && Array.from(e.dataTransfer.types).includes('Files');
}

/** Links the first dropped file. */
export async function linkDroppedAudio(programId: string, e: DragEvent): Promise<void> {
  const file = e.dataTransfer.files?.[0];
  if (!file) return;
  const api = window.lumetonDesktop;
  // See `isAudioFileDrag`.
  if (!api) return;
  const abs = api.pathForFile(file);
  if (!abs) {
    reportDesktop('Could not read the dropped file path.');
    return;
  }
  await linkProgramAudioFile(programId, abs);
}

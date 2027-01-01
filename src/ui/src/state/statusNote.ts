import { create } from 'zustand';

const NOTE_MS = 8000;

/**
 * A side effect of an edit, in the status bar (`Deleted "Pars Dim" with 14 clips in 5 programs`). It
 * disappears by itself.
 */
export const useStatusNote = create<{ text: string | null }>(() => ({ text: null }));

let timer = 0;

export function showStatusNote(text: string) {
  window.clearTimeout(timer);
  useStatusNote.setState({ text });
  timer = window.setTimeout(() => useStatusNote.setState({ text: null }), NOTE_MS);
}

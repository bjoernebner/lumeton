import { clamp } from '../../lib/clamp';
import {
  FIELD_PX,
  fieldPlaceOf,
  shownFieldContent,
  type FieldContent,
  type PreviewCornerView,
} from '../uiLayout';
import type { UiSlice } from '../uiStore';

/** The docks, the field, the lock and the open name field. */
export interface ShellSlice {
  /** The only open name field. */
  inlineRenameId: string | null;
  /** The line that the Log marks once it is opened (`revealLogLine`). */
  revealedLogSeq: number | null;
  /** The newest line the user has seen. A later error puts a warning on `log` in the status bar. */
  logSeenSeq: number;
  /**
   * A copy of the lock state (`state/lock.ts`), so the lock works at once and does not wait for the engine.
   */
  locked: boolean;
  /** Each press that the lock stopped makes the lock key blink. */
  lockedPresses: number;

  /** In every workspace. */
  setInspectorOpen: (open: boolean) => void;
  /** In every workspace. */
  setBrowserOpen: (open: boolean) => void;
  /** Closes the field if it already shows this content. */
  toggleField: (content: FieldContent) => void;
  openField: (content: FieldContent) => void;
  setFieldPx: (px: number) => void;
  setPreviewCornerView: (view: PreviewCornerView) => void;
  startInlineRename: (id: string) => void;
  clearInlineRename: () => void;
  /** For a failed file action. The Log does not open by itself. */
  revealLogLine: (seq: number) => void;
  seeLog: (seq: number) => void;
  setLocked: (locked: boolean) => void;
  noteLockedPress: () => void;
}

export const createShellSlice: UiSlice<ShellSlice> = (set) => ({
  inlineRenameId: null,
  revealedLogSeq: null,
  logSeenSeq: 0,
  locked: false,
  lockedPresses: 0,

  setInspectorOpen: (open) => set((s) => ({ docks: { ...s.docks, inspector: open } })),
  setBrowserOpen: (open) => set((s) => ({ docks: { ...s.docks, browser: open } })),
  toggleField: (content) =>
    set((s) => {
      const open = shownFieldContent(s) === content;
      return {
        fields: { ...s.fields, [fieldPlaceOf(s.workspace)]: open ? null : content },
        // Closing the Log clears the marked line.
        ...(content === 'log' && open ? { revealedLogSeq: null } : {}),
      };
    }),
  openField: (content) =>
    set((s) => ({ fields: { ...s.fields, [fieldPlaceOf(s.workspace)]: content } })),
  setFieldPx: (px) => set({ fieldPx: clamp(Math.round(px), FIELD_PX.min, FIELD_PX.max) }),
  setPreviewCornerView: (view) => set({ previewCornerView: view }),
  startInlineRename: (id) => set({ inlineRenameId: id }),
  clearInlineRename: () => set({ inlineRenameId: null }),
  revealLogLine: (seq) => set({ revealedLogSeq: seq }),
  seeLog: (seq) => set((s) => (seq > s.logSeenSeq ? { logSeenSeq: seq } : {})),
  setLocked: (locked) => set({ locked }),
  noteLockedPress: () => set((s) => ({ lockedPresses: s.lockedPresses + 1 })),
});

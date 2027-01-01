import { inspectorNameId } from '../../lib/inspectorNameId';
import { EDIT_KEYS } from '../../lib/keyCommands';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import type { Clip } from '../../protocol/wireTypes';
import { clipEffectId } from '../../show/clipContent';
import { commands } from '../../state/commands';
import { shownFieldContent } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { openSceneInAssign } from '../group/openSceneInAssign';

/** The reason while `Paste` is disabled. */
export const PASTE_NEEDS = 'Paste needs a copied clip of the kind of this track';

/**
 * The menu of a clip, the same everywhere. Only `duplicate` depends on the place, because a pad copies into
 * the next free row.
 */
export function clipMenuItems({
  trackId,
  groupId,
  clip,
  duplicate,
}: {
  trackId: string;
  groupId: string;
  clip: Clip;
  duplicate: () => void;
}): ContextMenuItem[] {
  const effectId = clipEffectId(clip);
  const open: ContextMenuItem =
    effectId === null
      ? { label: 'Open in Assign', onSelect: () => openSceneInAssign(groupId, clip) }
      : { label: 'Open in Effect', onSelect: () => useUiStore.getState().openEffect(effectId) };
  const ui = useUiStore.getState();
  return [
    ...(shownFieldContent(ui) === 'curves'
      ? []
      : [{ label: 'Open Curves', onSelect: () => ui.openField('curves') }]),
    open,
    {
      label: 'Rename',
      onSelect: () => useUiStore.getState().startInlineRename(inspectorNameId(clip.id)),
    },
    {
      label: 'Copy',
      shortcut: EDIT_KEYS.copy,
      startsPart: true,
      onSelect: () => commands.copyClip(trackId, clip.id),
    },
    {
      label: 'Cut',
      shortcut: EDIT_KEYS.cut,
      onSelect: () => commands.cutClip(trackId, clip.id),
    },
    { label: 'Duplicate', shortcut: EDIT_KEYS.duplicate, onSelect: duplicate },
    {
      label: 'Delete',
      deletes: true,
      shortcut: EDIT_KEYS.delete,
      onSelect: () => commands.removeClip(trackId, clip.id),
    },
  ];
}

import type { EffectType, NewClipContent } from '../protocol/wireTypes';
import type { SourceType } from '../show/clipContent';
import { EFFECT_MIME, SOURCE_TYPE_MIME_PREFIX } from './dragTypes';

/** React or DOM. */
type DragEvent = { dataTransfer: DataTransfer };

const SOURCE_TYPES: readonly SourceType[] = ['dim', 'color', 'motion', 'generic'];

/** Null for any other drag. */
export function clipContentFromDrag(e: DragEvent): NewClipContent | null {
  const effectId = e.dataTransfer.getData(EFFECT_MIME);
  return effectId ? { effect: effectId } : null;
}

/** Whether an effect is dragged. */
export function isClipContentDrag(e: DragEvent): boolean {
  return Array.from(e.dataTransfer.types).includes(EFFECT_MIME);
}

/**
 * The type of the dragged effect. During a drag the browser shows only the types of the data, not the data
 * itself, so this is sent as a data type of its own.
 */
export function draggedSourceType(e: DragEvent): SourceType | null {
  const types = Array.from(e.dataTransfer.types);
  return SOURCE_TYPES.find((type) => types.includes(SOURCE_TYPE_MIME_PREFIX + type)) ?? null;
}

export function setEffectDragData(e: DragEvent, effectId: string, type: EffectType): void {
  e.dataTransfer.setData(EFFECT_MIME, effectId);
  e.dataTransfer.setData(SOURCE_TYPE_MIME_PREFIX + type, type);
  e.dataTransfer.effectAllowed = 'copy';
}

/**
 * The effects that `openLibraryEffect` has asked for. The engine's answer does not say whether an effect was
 * asked for to open it or only to read it (`selectLibraryEffect`).
 */
const openingEffectIds = new Set<string>();

export function willOpenLibraryEffect(effectId: string) {
  openingEffectIds.add(effectId);
}

export function opensLibraryEffect(effectId: string): boolean {
  return openingEffectIds.delete(effectId);
}

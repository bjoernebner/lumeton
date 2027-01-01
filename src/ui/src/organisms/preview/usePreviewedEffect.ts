import { useEffect, useMemo, useRef } from 'react';
import type { EffectPreviewSource } from '../../protocol/wireTypes';
import { libraryEffects } from '../../lib/libraryTrees';
import { modeTitle } from '../../lib/modeAxes';
import { clipEffectId, clipMode } from '../../show/clipContent';
import { trackClips } from '../../show/trackClips';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStoreApi } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import {
  useActiveProgram,
  useOpenEffect,
  useOpenLibraryEffect,
  useSelection,
} from '../../state/useShowViews';

/** A string, so a new show with the same effect sends nothing. */
type SourceKey = `show:${string}` | `library:${string}` | `clip:${string}`;

export const previewSourceKey = (source: EffectPreviewSource): SourceKey => {
  if ('show' in source) return `show:${source.show}`;
  if ('library' in source) return `library:${source.library}`;
  return `clip:${source.clip}`;
};

const sourceOf = (key: SourceKey): EffectPreviewSource => {
  const [kind, id] = [key.slice(0, key.indexOf(':')), key.slice(key.indexOf(':') + 1)];
  if (kind === 'show') return { show: id };
  if (kind === 'library') return { library: id };
  return { clip: id };
};

/**
 * The effect for the preview: the hovered one, else the open one in Effect, else that of the selected clip in
 * the mode of the clip. Null if there is none.
 */
export function usePreviewedEffect(
  hovered: EffectPreviewSource | null,
): EffectPreviewSource | null {
  const inEffect = useUiStore((s) => s.workspace === 'effect');
  const openEffectId = useOpenEffect()?.id ?? null;
  const openLibraryEffectId = useOpenLibraryEffect()?.id ?? null;
  const selection = useSelection();
  const { tracks } = useActiveProgram();
  const libraryFactory = useEngineStore((s) => s.libraryFactory);
  const libraryUser = useEngineStore((s) => s.libraryUser);
  const effects = useEngineStore((s) => s.show.effects);

  const requested = useMemo((): SourceKey | null => {
    const clipId = selection?.kind === 'clip' ? selection.clipId : null;
    const clip = tracks.flatMap(trackClips).find((item) => item.id === clipId);
    const clipEffect = clip ? clipEffectId(clip) : null;
    const graphEffect: EffectPreviewSource | null =
      openLibraryEffectId !== null
        ? { library: openLibraryEffectId }
        : openEffectId !== null
          ? { show: openEffectId }
          : null;
    const own: EffectPreviewSource | null = inEffect
      ? graphEffect
      : clip && clipEffect !== null
        ? { clip: clip.id }
        : null;
    const source = hovered ?? own;
    if (!source) return null;
    const showEffectId = 'show' in source ? source.show : 'clip' in source ? clipEffect : null;
    const previewed =
      'library' in source
        ? libraryEffects({ libraryFactory, libraryUser }).some(({ id }) => id === source.library)
        : effects.some((effect) => effect.id === showEffectId);
    return previewed ? previewSourceKey(source) : null;
  }, [
    hovered,
    inEffect,
    openEffectId,
    openLibraryEffectId,
    selection,
    tracks,
    effects,
    libraryFactory,
    libraryUser,
  ]);

  const sent = useRef<SourceKey | null>(null);
  useEffect(() => {
    if (requested === sent.current) return;
    sent.current = requested;
    commands.previewEffect(requested === null ? null : sourceOf(requested));
  }, [requested]);
  // All windows share one preview, so when another window drops it, this one asks again.
  const live = useLiveStoreApi();
  useEffect(
    () =>
      live.subscribe((state, before) => {
        if (
          sent.current !== null &&
          before.effectPreview !== null &&
          state.effectPreview === null
        ) {
          commands.previewEffect(sourceOf(sent.current));
        }
      }),
    [live],
  );
  useEffect(
    () => () => {
      if (sent.current !== null) commands.previewEffect(null);
    },
    [],
  );
  return useMemo(() => (requested === null ? null : sourceOf(requested)), [requested]);
}

/**
 * The mode of the clip (`row · center out`), because `column` and `width` can look the same. Undefined for a
 * point or without a clip.
 */
export function useClipPreviewTitle(previewed: EffectPreviewSource | null): string | undefined {
  const catalog = useEngineStore((s) => s.catalog);
  const { tracks } = useActiveProgram();
  return useMemo(() => {
    if (!previewed || !('clip' in previewed)) return undefined;
    const clip = tracks.flatMap(trackClips).find((item) => item.id === previewed.clip);
    const mode = clip ? clipMode(clip) : null;
    return (mode && modeTitle(catalog, mode)) ?? undefined;
  }, [previewed, tracks, catalog]);
}

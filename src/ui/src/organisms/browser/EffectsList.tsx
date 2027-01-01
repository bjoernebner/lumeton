import { useMemo } from 'react';
import { setEffectDragData } from '../../lib/clipContentDrag';
import { BrowserRow } from '../../molecules/BrowserRow';
import { missingText } from '../../show/missingPins';
import { commands } from '../../state/commands';
import { exportToFile } from '../../state/fileDialogs';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { effectIdOf } from '../../state/selection';
import {
  useDeleteBlockedReason,
  useOpenEffect,
  useOpenLibraryEffect,
  useSelection,
} from '../../state/useShowViews';
import { EffectGlyphs, EffectRowList } from './EffectRowList';
import { rowMenu } from '../../molecules/rowMenu';
import type { ShowEffectRow } from './effectRows';

/**
 * The effects of the show. A drag makes a clip, a click selects the effect, a double-click opens it in the
 * graph.
 */
export function EffectsList({
  rows,
  numbers,
  onHover,
}: {
  rows: readonly ShowEffectRow[];
  onHover: (row: ShowEffectRow | null) => void;
  /** `siblingNumbers` */
  numbers: ReadonlyMap<string, number>;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const opensEffects = useUiStore((s) => s.workspace === 'effect');
  const showEffectId = useOpenEffect()?.id;
  // While a library effect is open, no effect of the show is.
  const openEffectId = useOpenLibraryEffect() ? undefined : showEffectId;
  const selectedEffectId = effectIdOf(useSelection());
  const select = useUiStore((s) => s.select);
  const openEffect = useUiStore((s) => s.openEffect);
  const inlineRenameId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const missingPins = useEngineStore((s) => s.missingPins);
  const deleteBlockedReason = useDeleteBlockedReason();
  const missing = useMemo(
    () =>
      new Map(
        rows.flatMap(({ effect }) => {
          const first = missingPins.find((item) => item.effectId === effect.id);
          return first ? [[effect.id, missingText(effect, first, catalog)] as const] : [];
        }),
      ),
    [rows, missingPins, catalog],
  );

  return (
    <EffectRowList
      rows={rows}
      onHover={onHover}
      row={(row) => {
        const { effect } = row;
        return (
          <BrowserRow
            selected={selectedEffectId === effect.id}
            isPlace={opensEffects && openEffectId === effect.id}
            leading={<EffectGlyphs row={row} />}
            label={effect.name}
            labelNumber={numbers.get(effect.id)}
            title={effect.description}
            missing={missing.get(effect.id) ?? null}
            onSelect={() => select({ kind: 'effect', effectId: effect.id })}
            open={
              opensEffects
                ? undefined
                : { label: 'Open in Effect', onOpen: () => openEffect(effect.id) }
            }
            onRename={(name) => commands.renameEffect(effect.id, name)}
            menuItems={rowMenu({
              exportToLibrary: () => commands.exportEffectToLibrary(effect.id),
              exportToFile: () => void exportToFile('effect', effect, 'show'),
              remove: () => commands.removeEffect(effect.id),
              removeBlockedBy: deleteBlockedReason(effect.id),
            })}
            renaming={inlineRenameId === effect.id}
            onRenameStart={() => startInlineRename(effect.id)}
            onRenameDone={clearInlineRename}
            draggable
            onDragStart={(e) => setEffectDragData(e, effect.id, effect.type)}
          />
        );
      }}
    />
  );
}

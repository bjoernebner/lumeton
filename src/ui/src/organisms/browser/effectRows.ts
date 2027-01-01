import { useMemo } from 'react';
import { siblingNumbers } from '../../lib/siblingNames';
import { libraryEffects } from '../../lib/libraryTrees';
import type { Effect, Form, LibraryEntry } from '../../protocol/wireTypes';
import type { SourceType } from '../../show/clipContent';
import { effectForm } from '../../show/effectGraph';
import { useEngineStore } from '../../state/connectedStores';
import type { EffectFilter } from '../../state/uiSlices/browserSlice';
import { textMatches } from '../../lib/textMatches';

/** In the order of the Browser and its filter. */
export const EFFECT_KINDS: readonly SourceType[] = ['dim', 'color', 'motion', 'generic'];

export interface EffectRowFacts {
  id: string;
  name: string;
  kind: SourceType;
  form: Form;
}

export type ShowEffectRow = EffectRowFacts & { effect: Effect };

/** By kind, form and name. */
function sortEffectRows<T extends EffectRowFacts>(rows: readonly T[], forms: readonly Form[]): T[] {
  const formRank = (form: Form) => forms.indexOf(form);
  return rows.toSorted(
    (a, b) =>
      EFFECT_KINDS.indexOf(a.kind) - EFFECT_KINDS.indexOf(b.kind) ||
      formRank(a.form) - formRank(b.form) ||
      a.name.localeCompare(b.name),
  );
}

/** Null for an entry of another kind. */
export function libraryEffectFacts(entry: LibraryEntry): EffectRowFacts | null {
  return entry.kind === 'effect'
    ? { id: entry.id, name: entry.name, kind: entry.type, form: entry.form }
    : null;
}

export function passesFilter(row: EffectRowFacts, filter: EffectFilter): boolean {
  return passesKind(row, filter) && passesForm(row, filter);
}

/** Whether anything is ticked. */
export function filterNarrows(filter: EffectFilter): boolean {
  return filter.kinds.length > 0 || filter.forms.length > 0;
}

function passesKind(row: EffectRowFacts, filter: EffectFilter): boolean {
  return filter.kinds.length === 0 || filter.kinds.includes(row.kind);
}

function passesForm(row: EffectRowFacts, filter: EffectFilter): boolean {
  return filter.forms.length === 0 || (row.form !== null && filter.forms.includes(row.form));
}

/** The kinds and forms that leave something together with the other ticks; the rest is disabled. */
export function filterLeavingRows(
  rows: readonly EffectRowFacts[],
  filter: EffectFilter,
): { kinds: ReadonlySet<SourceType>; forms: ReadonlySet<Form> } {
  const kinds = new Set<SourceType>();
  const forms = new Set<Form>();
  for (const row of rows) {
    if (passesForm(row, filter)) kinds.add(row.kind);
    if (row.form !== null && passesKind(row, filter)) forms.add(row.form);
  }
  return { kinds, forms };
}

/**
 * The effects of the show after search and filter. `all` also has those of the libraries, for the filter. The
 * sibling numbers count the whole list, so they do not change during a search.
 */
export function useEffectRows(search: string, filter: EffectFilter) {
  const effects = useEngineStore((s) => s.show.effects);
  const forms = useEngineStore((s) => s.catalog.place.forms);
  const libraryFactory = useEngineStore((s) => s.libraryFactory);
  const libraryUser = useEngineStore((s) => s.libraryUser);
  const lists = useMemo(() => {
    const formOrder = forms.map((item) => item.form);
    const show = sortEffectRows<ShowEffectRow>(
      effects.map((effect) => ({
        id: effect.id,
        name: effect.name,
        kind: effect.type,
        form: effectForm(effect) ?? 'point',
        effect,
      })),
      formOrder,
    );
    const library = libraryEffects({ libraryFactory, libraryUser }).flatMap((entry) => {
      const facts = libraryEffectFacts(entry);
      return facts ? [facts] : [];
    });
    const numbers = siblingNumbers(show, (row) => row.kind);
    return { show, numbers, all: [...show, ...library] };
  }, [effects, forms, libraryFactory, libraryUser]);
  const shown = (row: EffectRowFacts) => passesFilter(row, filter) && textMatches(search, row.name);
  return { ...lists, show: lists.show.filter(shown) };
}

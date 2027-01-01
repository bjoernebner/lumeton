import { useCallback, useEffect } from 'react';
import { BrowserSection } from '../../molecules/BrowserSection';
import { FormIcon } from '../../atoms/FormIcon';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { EFFECT_TYPE_LABELS, menuWords } from '../../lib/labels';
import type { AddAction } from '../../molecules/AddButton';
import { FilterButton } from '../../molecules/FilterButton';
import type { Form, LibraryEntry } from '../../protocol/wireTypes';
import type { SourceType } from '../../show/clipContent';
import { commands } from '../../state/commands';
import { desktopOnly } from '../../lib/desktopApp';
import { importFromFile } from '../../state/fileDialogs';
import { useEngineStore } from '../../state/connectedStores';
import { NO_FILTER, type EffectFilter } from '../../state/uiSlices/browserSlice';
import { useUiStore } from '../../state/uiStore';
import { BrowserLayout } from './BrowserLayout';
import {
  EFFECT_KINDS,
  filterLeavingRows,
  filterNarrows,
  libraryEffectFacts,
  passesFilter,
  useEffectRows,
  type EffectRowFacts,
} from './effectRows';
import { EffectsList } from './EffectsList';
import { LibraryList } from './LibraryList';
import { userLibraryAdd } from './userLibraryAdd';
import { useBrowserSearch } from './useBrowserSearch';
import { useNameFieldInView } from './useNameFieldInView';

/** The effects of the show or of a library, for Arrange, Perform and Effect. */
export function EffectsBrowser() {
  const [search, setSearch] = useBrowserSearch();
  const setHovered = useUiStore((s) => s.setHoveredEffect);
  // No row stays hovered when the Browser goes.
  useEffect(() => () => setHovered(null), [setHovered]);
  const folded = useUiStore((s) => s.foldedBrowserSections.has('effects'));
  const toggleSection = useUiStore((s) => s.toggleBrowserSection);
  const filter = useUiStore((s) => s.effectFilter);
  const setFilter = useUiStore((s) => s.setEffectFilter);
  const list = useUiStore((s) => s.browserLists.effects);
  const setBrowserList = useUiStore((s) => s.setBrowserList);
  const outputTypes = useEngineStore((s) => s.catalog.output.types);
  const effects = useEngineStore((s) => s.show.effects);
  const { show, numbers, all } = useEffectRows(search, filter);
  const passes = useCallback(
    (entry: LibraryEntry) => {
      const facts = libraryEffectFacts(entry);
      return facts !== null && passesFilter(facts, filter);
    },
    [filter],
  );
  const clear = useCallback(() => {
    setSearch('');
    setFilter(NO_FILTER);
  }, [setSearch, setFilter]);
  useNameFieldInView('effect', {
    inShow: (id) =>
      effects.some((effect) => effect.id === id)
        ? show.some((row) => row.id === id)
          ? 'shown'
          : 'hidden'
        : null,
    passes,
    search,
    narrowed: filterNarrows(filter),
    clear,
  });

  const addToShow: AddAction = {
    items: [
      ...outputTypes.map(({ type }) => ({
        label: EFFECT_TYPE_LABELS[type],
        icon: <TypeSymbol type={type} decorative />,
        onSelect: () => commands.addEffect(type),
      })),
      {
        label: 'From File…',
        startsPart: true,
        disabled: desktopOnly !== undefined,
        title: desktopOnly,
        onSelect: () => void importFromFile('effect', 'show'),
      },
    ],
  };
  const action = list === 'show' ? addToShow : list === 'user' ? userLibraryAdd('effect') : null;

  return (
    <BrowserLayout
      name="effects"
      source={{
        shown: list,
        sources: ['factory', 'user', 'show'],
        onSwitch: (next) => setBrowserList('effects', next),
      }}
      search={search}
      onSearch={setSearch}
      filter={<EffectFilterButton rows={all} filter={filter} onChange={setFilter} />}
    >
      <BrowserSection
        name="effects"
        open={!folded}
        onToggle={() => toggleSection('effects')}
        add={action ? { title: 'New effect', action } : undefined}
      >
        {list === 'show' ? (
          <EffectsList
            rows={show}
            numbers={numbers}
            onHover={(row) => setHovered(row ? { show: row.id } : null)}
          />
        ) : (
          <LibraryList
            source={list}
            kind="effect"
            search={search}
            passes={passes}
            narrowed={filterNarrows(filter)}
            onHover={(entry) => setHovered(entry ? { library: entry.id } : null)}
          />
        )}
      </BrowserSection>
    </BrowserLayout>
  );
}

function toggled<T>(checked: readonly T[], value: T): readonly T[] {
  return checked.includes(value) ? checked.filter((item) => item !== value) : [...checked, value];
}

/** By kind and form. Entries that would leave nothing are disabled. */
function EffectFilterButton({
  rows,
  filter,
  onChange,
}: {
  /** Before search and filter. */
  rows: readonly EffectRowFacts[];
  filter: EffectFilter;
  onChange: (filter: EffectFilter) => void;
}) {
  const forms = useEngineStore((s) => s.catalog.place.forms);
  const leaving = filterLeavingRows(rows, filter);
  return (
    <FilterButton
      ariaLabel="Filter effects"
      onClear={() => onChange(NO_FILTER)}
      sorts={[
        {
          label: 'kind',
          entries: EFFECT_KINDS.map((kind) => ({
            value: kind,
            label: menuWords(kind),
            glyph: <TypeSymbol type={kind} />,
            checked: filter.kinds.includes(kind),
            unavailable: !leaving.kinds.has(kind),
          })),
          onToggle: (value) => {
            const kind = EFFECT_KINDS.find((item) => item === value);
            if (kind) onChange({ ...filter, kinds: toggled<SourceType>(filter.kinds, kind) });
          },
        },
        {
          label: 'form',
          entries: forms.map(({ form }) => ({
            value: form,
            label: menuWords(form),
            glyph: <FormIcon form={form} />,
            checked: filter.forms.includes(form),
            unavailable: !leaving.forms.has(form),
          })),
          onToggle: (value) => {
            const form = forms.find((item) => item.form === value)?.form;
            if (form) onChange({ ...filter, forms: toggled<Form>(filter.forms, form) });
          },
        },
      ]}
    />
  );
}

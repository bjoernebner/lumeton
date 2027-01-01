import { useMemo } from 'react';
import { factoryTypeRows, searchedDevices, type FactoryTypeRow } from '../../lib/factoryTypes';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';

/**
 * The rows from `factoryTypeRows` with their open state, which is separate for the Browser and the settings
 * (`place`).
 */
export function useFactoryTypeRows(
  place: 'browser' | 'settings',
  search: string,
): { rows: readonly FactoryTypeRow[]; toggle: (key: string) => void } {
  const manufacturers = useEngineStore((s) => s.libraryFactory.fixtureTypes);
  const openRows = useUiStore((s) => s.browserExpandedRows);
  const toggleRow = useUiStore((s) => s.toggleBrowserRow);
  const devices = useMemo(() => searchedDevices(manufacturers), [manufacturers]);
  const rows = useMemo(
    () => factoryTypeRows(manufacturers, devices, search, (key) => openRows.has(`${place}/${key}`)),
    [manufacturers, devices, search, openRows, place],
  );
  return { rows, toggle: (key) => toggleRow(`${place}/${key}`) };
}

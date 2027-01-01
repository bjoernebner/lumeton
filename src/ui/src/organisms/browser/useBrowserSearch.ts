import { useCallback, useState } from 'react';
import { useUiStore } from '../../state/uiStore';

/** An import clears the search (`showImportInBrowser`). */
export function useBrowserSearch(): [string, (text: string) => void] {
  const importsShown = useUiStore((s) => s.importsShown);
  const [typed, setTyped] = useState({ text: '', importsShown });
  const setSearch = useCallback(
    (text: string) => setTyped({ text, importsShown: useUiStore.getState().importsShown }),
    [],
  );
  return [typed.importsShown === importsShown ? typed.text : '', setSearch];
}

import type { AddChoice } from '../../molecules/AddButton';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';

function fileName(path: string): string {
  return path.split(/[\\/]/).at(-1) ?? path;
}

/**
 * The menu for the DMX mode of a fixture file that goes to the show or to the library. Null while no file waits
 * for a choice.
 */
export function useFileModeChoice(to: 'show' | 'library'): AddChoice | null {
  const choice = useUiStore((s) => s.fileModeChoice);
  const askFileMode = useUiStore((s) => s.askFileMode);
  if (choice?.to !== to) return null;
  const { path, modes } = choice;
  return {
    heading: fileName(path),
    items: modes.map((mode) => ({
      label: mode.name,
      detail: `${mode.channels}ch`,
      onSelect: () =>
        to === 'show'
          ? commands.importFixtureTypeMode(path, mode.name)
          : commands.importFixtureTypeModeToLibrary(path, mode.name),
    })),
    onClose: () => askFileMode(null),
  };
}

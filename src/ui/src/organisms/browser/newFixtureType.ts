import { desktopOnly } from '../../lib/desktopApp';
import type { AddAction } from '../../molecules/AddButton';
import { commands } from '../../state/commands';
import { importFromFile } from '../../state/fileDialogs';

/** An empty type, or one from a file. */
export function newFixtureType(): AddAction {
  return {
    items: [
      { label: 'Type', onSelect: () => commands.addFixtureType() },
      {
        label: 'From File…',
        startsPart: true,
        disabled: desktopOnly !== undefined,
        title: desktopOnly,
        onSelect: () => void importFromFile('fixtureType', 'show'),
      },
    ],
  };
}

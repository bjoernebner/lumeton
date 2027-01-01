import { useState } from 'react';
import { ContextMenu } from '../../molecules/ContextMenu';
import { useEngineStore } from '../../state/connectedStores';
import { newGroupItems } from './newGroupItems';

/**
 * The reason why no group can be added, or null. Every group is a track in every program, and a program has a
 * maximum of tracks.
 */
export function useNoRoomForGroup(): string | null {
  const max = useEngineStore((s) => s.catalog.program.maxTracks);
  const full = useEngineStore(
    (s) => s.show.groups.length + s.show.sceneGroups.length >= s.catalog.program.maxTracks,
  );
  return full ? `A show has at most ${max} groups` : null;
}

export function useNewGroupMenu() {
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  return {
    open: (x: number, y: number) => setMenu({ x, y }),
    element: menu ? (
      <ContextMenu {...menu} items={newGroupItems()} onClose={() => setMenu(null)} />
    ) : null,
  };
}

import { useLayoutEffect } from 'react';
import { useUiStore } from '../state/uiStore';
import { useActiveStage } from '../state/useShowViews';

/**
 * Goes from `patch › type` back to the stage when the stage has no type. Only checks when the stage changes,
 * because the view opens a moment before a new type has arrived. A library type stays open.
 */
export function useLeaveMissingType() {
  const stage = useActiveStage();
  const hasTypes = stage.fixtureTypes.length > 0;
  useLayoutEffect(() => {
    const { patchMode, openLibraryFixtureTypeId, setPatchMode } = useUiStore.getState();
    if (!hasTypes && patchMode === 'type' && openLibraryFixtureTypeId === null) {
      setPatchMode('patch');
    }
  }, [stage.id, hasTypes]);
}

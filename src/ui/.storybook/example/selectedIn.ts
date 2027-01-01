import type { Selection } from '../../src/state/selection';
import type { SelectingWorkspace } from '../../src/state/uiLayout';
import type { UiState } from '../../src/state/uiStore';

/** The workspace with this one thing selected. */
export function selectedIn(
  workspace: SelectingWorkspace,
  selection: Selection,
): Pick<UiState, 'workspace' | 'selections'> {
  const nothing = {
    arrange: null,
    perform: null,
    monitor: null,
    effect: null,
    patch: null,
    assign: null,
  };
  return { workspace, selections: { ...nothing, [workspace]: selection } };
}

import { DockRail } from '../../molecules/DockRail';
import { stageModeOf } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { CheckCorner } from '../check/CheckCorner';
import { InspectorPanel } from '../inspector/InspectorPanel';
import { PreviewCorner } from '../preview/PreviewCorner';

/**
 * The dock on the right. Its bottom corner shows the preview, or the check on the stage of `patch`; the
 * other views have none.
 */
export function InspectorDock() {
  const open = useUiStore((s) => s.docks.inspector);
  const setInspectorOpen = useUiStore((s) => s.setInspectorOpen);
  const previews = useUiStore(
    (s) => s.workspace === 'arrange' || s.workspace === 'perform' || s.workspace === 'effect',
  );
  const checks = useUiStore((s) => stageModeOf(s) === 'patch');
  if (!open) {
    return <DockRail side="right" name="inspector" onOpen={() => setInspectorOpen(true)} />;
  }
  return (
    <aside className="inspector-dock" aria-label="Inspector">
      <InspectorPanel />
      {previews ? <PreviewCorner /> : null}
      {checks ? <CheckCorner /> : null}
    </aside>
  );
}

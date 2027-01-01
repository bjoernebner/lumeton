import { SegmentedControl } from '../../atoms/SegmentedControl';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { useUiStore } from '../../state/uiStore';
import { CornerStage } from '../stage/CornerStage';
import { EffectPreview } from './EffectPreview';

/**
 * The preview below the Inspector: the stage or an effect. In Arrange and Perform the user can switch; an
 * effect hovered in the Browser takes over meanwhile. In Effect it always shows the effect.
 */
export function PreviewCorner() {
  const inEffect = useUiStore((s) => s.workspace === 'effect');
  const chosen = useUiStore((s) => s.previewCornerView);
  const choose = useUiStore((s) => s.setPreviewCornerView);
  const pointsAtEffect = useUiStore((s) => s.hoveredEffect !== null);
  const holdsStage = !inEffect && chosen === 'monitor';
  const showsStage = holdsStage && !pointsAtEffect;
  return (
    <section className="preview-corner" aria-label="Preview" data-tour="preview">
      <WorkspaceBar
        end={
          inEffect ? undefined : (
            <SegmentedControl
              options={[
                { value: 'monitor', label: 'monitor' },
                { value: 'effect', label: 'effect' },
              ]}
              selected={showsStage ? 'monitor' : 'effect'}
              ariaLabel="What the preview shows"
              onSelect={choose}
            />
          )
        }
      >
        <WorkspaceBarTitle kind="preview" />
      </WorkspaceBar>
      {holdsStage ? <CornerStage hidden={!showsStage} /> : null}
      {showsStage ? null : <EffectPreview />}
    </section>
  );
}

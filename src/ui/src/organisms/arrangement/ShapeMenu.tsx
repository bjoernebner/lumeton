import { Button } from '../../atoms/Button';
import { AUTOMATION_SHAPES, type AutomationShape } from '../../lib/automationShapes';
import { SelectInput } from '../../molecules/SelectInput';

/** The shapes for a stretch of a curve. */
export function ShapeMenu({
  left,
  onInsert,
  onClose,
}: {
  /** The middle of the stretch, in pixels of the curve. */
  left: number;
  onInsert: (shape: AutomationShape) => void;
  onClose: () => void;
}) {
  return (
    <div
      className="automation-shape-menu"
      style={{ left }}
      onClick={(e) => e.stopPropagation()}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <SelectInput
        ariaLabel="Insert automation shape"
        value=""
        options={[
          { value: '', label: 'Insert Shape…' },
          ...AUTOMATION_SHAPES.map((shape) => ({ value: shape.id, label: shape.label })),
        ]}
        onChange={(id) => {
          const shape = AUTOMATION_SHAPES.find((item) => item.id === id);
          if (!shape) return;
          onInsert(shape.id);
          onClose();
        }}
      />
      <Button look="tiny" title="Cancel" onClick={onClose}>
        ×
      </Button>
    </div>
  );
}

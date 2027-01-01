import { NameField } from './NameField';

/**
 * A name field in place of a name. Enter or blur commits, Escape resets, and an empty name is refused. With
 * `onTab`, Tab commits and goes on, e.g. to the name of the next knob.
 */
export function InlineEdit({
  label,
  onRename,
  onDone,
  onTab,
  pinnedAcross,
}: {
  label: string;
  onRename: (name: string) => void;
  onDone: () => void;
  onTab?: () => void;
  /** See `CommitField`. */
  pinnedAcross?: boolean;
}) {
  return (
    <div
      className="inline-edit"
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      // In the capture phase, because the field stops every key press.
      onKeyDownCapture={(e) => {
        if (e.key !== 'Tab' || e.shiftKey || !onTab) return;
        e.preventDefault();
        // Blur commits the text, then the next field opens.
        if (e.target instanceof HTMLElement) e.target.blur();
        onTab();
      }}
    >
      <NameField
        value={label}
        className="inline-edit-field"
        ariaLabel="Name"
        autoFocus
        selectOnMount
        onCommit={onRename}
        onEscape={onDone}
        onBlurDone={onDone}
        pinnedAcross={pinnedAcross}
      />
    </div>
  );
}

import type { ReactNode } from 'react';
import { FoldChevron } from '../atoms/FoldChevron';
import { AddButton, type AddAction, type AddChoice } from './AddButton';
import { DisclosureButton } from './DisclosureButton';

/**
 * One kind of object in the Browser (`effects`, `stages`): a head that folds the rows, with `+` to add one.
 */
export function BrowserSection({
  name,
  open,
  onToggle,
  add,
  children,
}: {
  name: string;
  open: boolean;
  onToggle: () => void;
  /**
   * `choice` is a second question after its menu, `blockedBy` the reason why nothing can be added now. Leave
   * it out where nothing can be made.
   */
  add?: {
    title: string;
    action: AddAction;
    choice?: AddChoice | null;
    blockedBy?: string | null;
  };
  children?: ReactNode;
}) {
  return (
    <section className="browser-section" aria-label={name}>
      <div className="browser-section-head">
        <DisclosureButton
          className="browser-section-fold"
          expanded={open}
          title={`${open ? 'Fold' : 'Unfold'} ${name}`}
          onToggle={onToggle}
        >
          <FoldChevron direction={open ? 'down' : 'right'} />
          <span className="shortens">{name}</span>
        </DisclosureButton>
        {add ? (
          <AddButton
            title={add.blockedBy ?? add.title}
            action={add.action}
            choice={add.choice}
            disabled={(add.blockedBy ?? null) !== null}
          />
        ) : null}
      </div>
      {open ? children : null}
    </section>
  );
}

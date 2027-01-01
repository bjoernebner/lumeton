import type { ReactNode } from 'react';
import { FormIcon } from '../../atoms/FormIcon';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import type { EffectRowFacts } from './effectRows';

/** The symbols of type and form. */
export function EffectGlyphs({ row }: { row: EffectRowFacts }) {
  return (
    <>
      <TypeSymbol type={row.kind} />
      <FormIcon form={row.form} />
    </>
  );
}

/**
 * Sorted by kind, form and name, with a small gap between kinds. Reports the row under the pointer for the
 * preview.
 */
export function EffectRowList<T extends EffectRowFacts>({
  rows,
  row,
  onHover,
}: {
  rows: readonly T[];
  row: (effect: T) => ReactNode;
  onHover: (effect: T | null) => void;
}) {
  return (
    <ul className="tree-list" onPointerLeave={() => onHover(null)}>
      {rows.map((effect) => (
        <li key={effect.id} onPointerEnter={() => onHover(effect)}>
          {row(effect)}
        </li>
      ))}
    </ul>
  );
}

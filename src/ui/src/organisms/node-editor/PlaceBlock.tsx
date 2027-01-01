import type { PointerEvent as ReactPointerEvent } from 'react';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { cx } from '../../lib/cx';
import type { Form, PaletteForm, PaletteResult } from '../../protocol/wireTypes';
import { kindWord } from '../../show/catalog/pins';
import type { GraphCard } from '../../show/effectGraph';
import { RailSocket, type RailWiring } from './RailSocket';

/** Pairs of a place and its index, `x` before `y`. */
function numberPairs(results: readonly PaletteResult[]): PaletteResult[][] {
  const pairs: PaletteResult[][] = [];
  for (let first = 0; first < results.length; first += 2) {
    pairs.push(results.slice(first, first + 2));
  }
  return pairs;
}

/**
 * The Place at the top of the rail: the form of the effect and a row per result. It cannot be renamed or
 * deleted. The axes are chosen per clip, so they are not here.
 */
export function PlaceBlock({
  card,
  forms,
  selected,
  wiring,
  readOnly,
  onPress,
  onSetForm,
}: {
  card: GraphCard;
  forms: readonly PaletteForm[];
  selected: boolean;
  wiring: RailWiring;
  readOnly: boolean;
  onPress: (e: ReactPointerEvent) => void;
  onSetForm: (form: Form) => void;
}) {
  const place = card.place;
  if (!place) return null;
  return (
    <div
      className={cx('graph-place', selected && 'selected')}
      title={card.description}
      onPointerDown={(e) => {
        e.stopPropagation();
        if (e.button === 0) onPress(e);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {readOnly ? (
        <span className="graph-place-form">{place.form}</span>
      ) : (
        <SegmentedControl
          ariaLabel="Form"
          options={forms.map(({ form }) => ({ value: form, label: form }))}
          selected={place.form}
          onSelect={(value) => {
            const picked = forms.find((item) => item.form === value);
            if (picked && picked.form !== place.form) onSetForm(picked.form);
          }}
        />
      )}
      {numberPairs(card.results).map((pair) => (
        <div key={pair[0]?.name} className="graph-place-pair">
          {pair.map((result) => (
            <div key={result.name} className="graph-rail-result">
              <span className="graph-rail-result-name">{result.label}</span>
              <RailSocket
                cardId={card.id}
                result={result}
                title={`${result.label} · ${kindWord(result.kind)}`}
                wiring={wiring}
              />
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

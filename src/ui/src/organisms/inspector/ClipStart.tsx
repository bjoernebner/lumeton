import { CommitField } from '../../atoms/CommitField';
import {
  barPositionError,
  formatBarPosition,
  parseBarPosition,
  type TempoMap,
} from '../../show/tempoMap';
import type { ArrangedClip } from '../../protocol/wireTypes';

/** As bar.beat.quarter from 1, in the bars of the program. */
export function ClipStart({
  placed,
  map,
  onChange,
}: {
  placed: ArrangedClip;
  map: TempoMap;
  onChange: (placed: ArrangedClip) => void;
}) {
  return (
    <CommitField
      className="value-field"
      value={formatBarPosition(map, placed.start)}
      ariaLabel="Clip start as bar.beat.quarter"
      check={{ field: 'Position', refusal: (text) => barPositionError(map, text) }}
      onCommit={(text) => {
        const start = parseBarPosition(map, text);
        if (start !== null) onChange({ ...placed, start });
      }}
    />
  );
}

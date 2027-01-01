import type { PointerEvent as ReactPointerEvent } from 'react';
import { PinGlyph } from '../../atoms/PinGlyph';
import { cx } from '../../lib/cx';
import type { PaletteResult } from '../../protocol/wireTypes';
import type { PinEnd } from '../../show/effectGraph';
import type { WireInHand } from './graphWiring';
import { pinKey } from './pinKey';

export interface RailWiring {
  wire: WireInHand;
  /** Results with a wire, keyed `cardId:result`. */
  pluggedResults: ReadonlySet<string>;
  onResultPointerDown: (from: PinEnd, e: ReactPointerEvent) => void;
}

export function RailSocket({
  cardId,
  result,
  title,
  wiring: { wire, pluggedResults, onResultPointerDown },
}: {
  cardId: string;
  result: PaletteResult;
  title: string;
  wiring: RailWiring;
}) {
  const end = { nodeId: cardId, pin: result.name };
  return (
    <button
      type="button"
      className={cx(
        'graph-rail-socket',
        wire.from?.nodeId === cardId && wire.from.pin === result.name && 'active',
        wire.comesFrom(end) && 'accepts',
      )}
      title={title}
      onPointerDown={(e) => {
        e.stopPropagation();
        onResultPointerDown(end, e);
      }}
    >
      <span data-pin-key={pinKey(end, 'out')} className="graph-pin-socket">
        <PinGlyph kind={result.kind} plugged={pluggedResults.has(`${cardId}:${result.name}`)} />
      </span>
    </button>
  );
}

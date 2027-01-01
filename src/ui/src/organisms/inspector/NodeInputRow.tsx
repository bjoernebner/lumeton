import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { PinGlyph } from '../../atoms/PinGlyph';
import { kindWord } from '../../show/catalog/pins';
import type { Catalog, Effect, PalettePin, PinValue, Wire } from '../../protocol/wireTypes';
import {
  graphCard,
  resultSourceName,
  resultsAreParameters,
  type GraphCard,
} from '../../show/effectGraph';
import { findPin, pinWire } from '../../show/effectPins';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { inputValue } from '../node-editor/graphInputStates';
import { nodeValueText } from '../../lib/nodeValueEditing';
import { PinValueRows } from './PinValueRows';

/** The value of an input, or the node it is wired to. */
export function NodeInputRow({
  effect,
  card,
  pin,
  readOnly = false,
  ofHue,
  onEdit,
}: {
  effect: Effect;
  card: GraphCard;
  pin: PalettePin;
  /** For a library effect. */
  readOnly?: boolean;
  /** For a saturation: the share of its hue. */
  ofHue?: number | undefined;
  onEdit?: (value: PinValue) => void;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const source = findPin(effect, card.id, pin.name);
  const wire = pinWire(source);
  const value = inputValue(effect, card, pin);
  const setValue = (next: PinValue) => {
    onEdit?.(next);
    commands.setPinValue(effect.id, card.id, pin.name, next);
  };

  const glyph = <PinGlyph kind={pin.kind} plugged={Boolean(wire)} />;
  const title = `${pin.label} · ${kindWord(pin.kind)}`;
  // A hue is shown in degrees.
  const reading = pin.hue ? 'hue' : 'level';

  if (value && !wire && readOnly) {
    return (
      <SettingRow
        label={pin.label}
        glyph={glyph}
        title={title}
        value={<SettingText figure>{nodeValueText(value, catalog, reading)}</SettingText>}
      />
    );
  }
  if (value && !wire) {
    return (
      <PinValueRows
        label={pin.label}
        glyph={glyph}
        title={title}
        value={value}
        reading={reading}
        ofHue={ofHue}
        {...(pin.assign ? { standard: pin.assign } : {})}
        onChange={setValue}
        onChangeEnd={commands.endGesture}
      />
    );
  }

  return (
    <SettingRow label={pin.label} glyph={glyph} title={title}>
      <SettingText>
        {wire ? `from ${wireSourceName(effect, wire, catalog)}` : 'not wired'}
      </SettingText>
    </SettingRow>
  );
}

/** With the name of the result if the node has several. */
function wireSourceName(effect: Effect, wire: Wire, catalog: Catalog): string {
  const from = graphCard(effect, wire.node, catalog);
  if (!from) return wire.node;
  const name = resultSourceName(from, wire.result);
  const result = from.results.find((item) => item.name === wire.result);
  const named = from.results.length > 1 && !resultsAreParameters(from);
  return named && result ? `${name} · ${result.label}` : name;
}

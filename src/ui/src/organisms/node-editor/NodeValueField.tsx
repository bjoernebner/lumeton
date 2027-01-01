import { nodeValueNumber } from '../../lib/nodeValueEditing';
import { temperatureShortText } from '../../lib/temperatureText';
import type { ShareReading } from '../../lib/readUnits';
import type { NodeValue } from '../../lib/valueWidgets';
import { NumberField, type NumberFieldForm } from '../../molecules/NumberField';
import { useEngineStore } from '../../state/connectedStores';
import { useValueDraft } from '../../state/useValueDraft';

/**
 * The number field for a value of a node, on the cards and in the Inspector. Every change is sent as part of
 * one gesture.
 */
export function NodeValueField<V extends NodeValue>({
  value: stored,
  reading,
  ofHue,
  ariaLabel,
  title,
  form = 'small',
  readOnly = false,
  onChange,
  onChangeEnd,
}: {
  value: V;
  /** Default `level`. */
  reading?: ShareReading;
  /** For a saturation: the share of its hue. The swatch shows both. */
  ofHue?: number | undefined;
  ariaLabel: string;
  /** A tooltip, where no label names the value. */
  title?: string;
  form?: NumberFieldForm;
  /** For a library effect. */
  readOnly?: boolean;
  onChange: (value: V) => void;
  onChangeEnd: () => void;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  // The engine only publishes the show at the end of a gesture.
  const [value, setDraft] = useValueDraft(stored);
  const { number, toValue, swatch, ...field } = nodeValueNumber(value, catalog, reading, ofHue);
  // The Inspector has a slider beside it, so the short form is enough.
  const inWell = form === 'well' && reading === 'temperature';
  return (
    <NumberField
      {...field}
      {...(inWell ? { format: temperatureShortText } : swatch ? { swatch } : {})}
      form={form}
      value={number}
      live
      locked={readOnly}
      className={readOnly ? 'is-read-only' : undefined}
      ariaLabel={ariaLabel}
      title={title}
      // The kind of the value never changes here.
      onChange={(next) => {
        const edited = toValue(next) as V;
        setDraft(edited);
        onChange(edited);
      }}
      onChangeEnd={onChangeEnd}
    />
  );
}

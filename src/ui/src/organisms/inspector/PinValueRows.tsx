import type { ReactNode } from 'react';
import { PercentSlider } from '../../atoms/PercentSlider';
import { SettingRow } from '../../atoms/SettingRow';
import { controlScalarRange } from '../../lib/controlScalars';
import { scaleShare, valueOfScaleShare } from '../../lib/curveScale';
import { hueGradientCss, saturationGradientCss } from '../../lib/hsCss';
import { temperatureGradientCss } from '../../lib/temperatureCss';
import {
  noteValueChoiceId,
  noteValueFromChoiceId,
  noteValueSelectOptions,
} from '../../lib/noteValueChoices';
import type { NodeValue } from '../../lib/valueWidgets';
import { isSignedReading, type ShareReading } from '../../lib/readUnits';
import { ResetMenu } from '../../molecules/ResetMenu';
import { SelectInput } from '../../molecules/SelectInput';
import { useEngineStore } from '../../state/connectedStores';
import { useValueDraft } from '../../state/useValueDraft';
import { NodeValueField } from '../node-editor/NodeValueField';

/** The control for a fixed value, by its kind. Every change is part of a gesture. `standard` adds `Reset`. */
export function PinValueRows<V extends NodeValue>({
  label,
  glyph,
  title,
  value: stored,
  reading = 'level',
  ofHue,
  standard,
  onChange,
  onChangeEnd,
}: {
  label: string;
  glyph?: ReactNode;
  title?: string;
  value: V;
  /** From the Control or the pin. */
  reading?: ShareReading;
  /** For a saturation: the share of its hue. */
  ofHue?: number | undefined;
  standard?: V;
  onChange: (value: V) => void;
  onChangeEnd: () => void;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const [value, setDraft] = useValueDraft(stored);
  // The kind of the value never changes here.
  const change = (edited: NodeValue) => {
    const next = edited as V;
    setDraft(next);
    onChange(next);
  };
  const field = (
    <NodeValueField
      form="well"
      value={value}
      reading={reading}
      ofHue={ofHue}
      ariaLabel={label}
      onChange={change}
      onChangeEnd={onChangeEnd}
    />
  );
  const reset = standard
    ? () => {
        change(standard);
        onChangeEnd();
      }
    : undefined;
  const resettable = (gesture: 'double-click' | undefined, content: ReactNode) =>
    standard ? (
      <ResetMenu
        onReset={() => reset?.()}
        atStandard={JSON.stringify(value) === JSON.stringify(standard)}
        {...(gesture ? { gesture } : {})}
      >
        {content}
      </ResetMenu>
    ) : (
      content
    );
  const row = (control: ReactNode, shown: ReactNode) =>
    resettable(
      control ? 'double-click' : undefined,
      <SettingRow label={label} glyph={glyph} title={title} value={shown}>
        {control}
      </SettingRow>,
    );

  if ('noteValue' in value) {
    return resettable(
      undefined,
      <SettingRow label={label} glyph={glyph} title={title}>
        <SelectInput
          value={noteValueChoiceId(value.noteValue)}
          ariaLabel={label}
          options={noteValueSelectOptions(value.noteValue)}
          onChange={(id) => {
            const noteValue = noteValueFromChoiceId(id);
            if (!noteValue) return;
            change({ noteValue });
            onChangeEnd();
          }}
        />
      </SettingRow>,
    );
  }
  if ('percent' in value) {
    return row(
      <PercentSlider
        value={value.percent}
        ariaLabel={label}
        {...(reading === 'hue' ? { track: hueGradientCss(1) } : {})}
        {...(ofHue === undefined ? {} : { track: saturationGradientCss(ofHue, 'to right') })}
        {...(reading === 'temperature' ? { track: temperatureGradientCss() } : {})}
        centered={isSignedReading(reading)}
        onChange={(percent) => change({ percent })}
        onChangeEnd={onChangeEnd}
        {...(reset ? { onReset: reset } : {})}
      />,
      field,
    );
  }
  if ('milliseconds' in value) {
    const range = controlScalarRange(catalog, 'milliseconds');
    return row(
      <PercentSlider
        value={scaleShare(value.milliseconds, range, true)}
        ariaLabel={label}
        onChange={(share) => change({ milliseconds: valueOfScaleShare(share, range, true) })}
        onChangeEnd={onChangeEnd}
        {...(reset ? { onReset: reset } : {})}
      />,
      field,
    );
  }
  return row(null, field);
}

import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { SettingRow } from '../atoms/SettingRow';
import { NumberField } from './NumberField';
import { NumberFieldGroup, NumberFieldPartText } from './NumberFieldGroup';

const meta = {
  title: 'Molecules/Controls/NumberFieldGroup',
  component: NumberFieldGroup,
  args: { ariaLabel: 'Position', children: null },
} satisfies Meta<typeof NumberFieldGroup>;

export default meta;
type Story = StoryObj<typeof meta>;

function Position() {
  const [at, setAt] = useState({ x: -3.3, y: 3.8, z: 4 });
  return (
    <div style={{ width: 252 }}>
      <SettingRow label="position">
        <NumberFieldGroup ariaLabel="Position">
          {(['x', 'y', 'z'] as const).map((axis) => (
            <NumberField
              key={axis}
              form="part"
              value={at[axis]}
              decimals={2}
              step={0.1}
              ariaLabel={`Position ${axis}`}
              title={axis}
              onChange={(value) => setAt({ ...at, [axis]: value })}
            />
          ))}
        </NumberFieldGroup>
      </SettingRow>
    </div>
  );
}

function Span() {
  const [span, setSpan] = useState({ from: 0, to: 100 });
  return (
    <div style={{ width: 252 }}>
      <SettingRow label="width">
        <NumberFieldGroup ariaLabel="Width">
          {(['from', 'to'] as const).map((edge) => (
            <NumberField
              key={edge}
              form="part"
              value={span[edge]}
              unit="%"
              ariaLabel={`Width ${edge}`}
              title={edge}
              onChange={(value) => setSpan({ ...span, [edge]: value })}
            />
          ))}
        </NumberFieldGroup>
      </SettingRow>
    </div>
  );
}

function DmxRange() {
  const [from, setFrom] = useState(0);
  return (
    <div style={{ width: 252 }}>
      <SettingRow label="dmx">
        <NumberFieldGroup ariaLabel="DMX range" fromTo>
          <NumberField
            form="part"
            partName="from"
            value={from}
            min={0}
            max={7}
            ariaLabel="DMX from"
            onChange={setFrom}
          />
          <NumberFieldPartText partName="to">7</NumberFieldPartText>
        </NumberFieldGroup>
      </SettingRow>
    </div>
  );
}

export const ThreeAxes: Story = { render: () => <Position /> };
export const PairWithUnits: Story = { render: () => <Span /> };

/** The second part follows from the first. */
export const PairWithReadOnlyPart: Story = { render: () => <DmxRange /> };

/** The rotation that the check found, before it is applied. */
export const Found: Story = {
  render: () => (
    <div style={{ width: 252 }}>
      <SettingRow label="rotation" stacked>
        <NumberFieldGroup ariaLabel="Rotation" found>
          <NumberFieldPartText partName="x">180°</NumberFieldPartText>
          <NumberFieldPartText partName="y">0°</NumberFieldPartText>
          <NumberFieldPartText partName="z">90°</NumberFieldPartText>
        </NumberFieldGroup>
      </SettingRow>
    </div>
  ),
};

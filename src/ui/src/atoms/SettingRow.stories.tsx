import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from './Button';
import { CurveGlyph } from './CurveGlyph';
import { OnOffSwitch } from './OnOffSwitch';
import { PercentSlider } from './PercentSlider';
import { SegmentedControl } from './SegmentedControl';
import { SettingRow } from './SettingRow';
import { SettingText } from './SettingText';

const meta = {
  title: 'Atoms/Layout/SettingRow',
  component: SettingRow,
  args: { label: 'label' },
  decorators: [
    (Story) => (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SettingRow>;
export default meta;
type Story = StoryObj<typeof meta>;

/** With a number field in the value column. */
export const Slider: Story = {
  args: {
    label: 'blend',
    children: <PercentSlider value={1} fill="var(--ui-accent-indigo)" ariaLabel="Blend" />,
    value: null,
  },
};

export const Shown: Story = {
  args: { label: 'fixture', children: <SettingText>7 Moving Head Wash</SettingText> },
};

/** Up to three options use both columns. */
export const Segments: Story = {
  args: {
    label: 'plane',
    children: (
      <SegmentedControl
        ariaLabel="Plane"
        selected="top"
        options={[
          { value: 'top', label: 'top' },
          { value: 'front', label: 'front' },
          { value: 'side', label: 'side' },
        ]}
        onSelect={() => {}}
      />
    ),
  },
};

export const Switch: Story = {
  args: {
    label: 'reverse',
    children: <OnOffSwitch on={false} ariaLabel="Reverse" onChange={() => {}} />,
  },
};

/** The field gets narrower, not the row wider. */
export const WithFieldKey: Story = {
  args: {
    label: 'Width',
    children: <PercentSlider value={1} fill="var(--ui-accent-violet)" ariaLabel="Width" />,
    value: (
      <span className="number-field">
        <span className="shortens">100</span>
        <span className="number-field-unit">%</span>
      </span>
    ),
    fieldKey: (
      <Button look="field" title="Follow a curve" onClick={() => {}}>
        <CurveGlyph />
      </Button>
    ),
  },
};

export const Action: Story = {
  args: {
    label: 'head',
    children: (
      <Button look="text" title="The head moves again" onClick={() => {}}>
        again
      </Button>
    ),
  },
};

/** Three numbers in a row of their own under the label. */
export const Stacked: Story = {
  args: {
    label: 'rotation',
    stacked: true,
    children: (
      <div className="number-field-group" role="group" aria-label="Rotation">
        {['x', 'y', 'z'].map((axis) => (
          <span key={axis} className="number-field number-field--part">
            <span className="number-field-part-name">{axis}</span>
            <span className="shortens">0°</span>
          </span>
        ))}
      </div>
    ),
  },
};

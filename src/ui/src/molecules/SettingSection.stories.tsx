import type { Meta, StoryObj } from '@storybook/react-vite';
import { PercentSlider } from '../atoms/PercentSlider';
import { SettingRow } from '../atoms/SettingRow';
import { SettingText } from '../atoms/SettingText';
import { NumberField } from './NumberField';
import { SelectInput } from './SelectInput';
import { SettingSection } from './SettingSection';

const meta = {
  title: 'Molecules/Layout/SettingSection',
  component: SettingSection,
  decorators: [
    (Story) => (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SettingSection>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Numbers line up in the value column, lists use both columns. */
export const Patch: Story = {
  args: {
    head: 'patch',
    children: (
      <>
        <SettingRow label="type">
          <SelectInput
            ariaLabel="Type"
            value="par"
            options={[{ value: 'par', label: 'RGBW PAR' }]}
            onChange={() => {}}
          />
        </SettingRow>
        <SettingRow label="ch" value={<SettingText figure>2-5</SettingText>} />
        <SettingRow
          label="blend"
          value={<NumberField value={100} unit="%" ariaLabel="Blend" onChange={() => {}} />}
        >
          <PercentSlider value={1} fill="var(--ui-accent-indigo)" ariaLabel="Blend" />
        </SettingRow>
        <SettingRow
          label="tempo"
          value={
            <NumberField
              value={112}
              decimals={2}
              unit="bpm"
              ariaLabel="Tempo"
              onChange={() => {}}
            />
          }
        />
      </>
    ),
  },
};

import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { SPOT } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import { settingsOf } from '../../show/fixtureParts';
import { SettingsTable } from './SettingsTable';

function tableOf(capabilityId: string, coarse: number) {
  const capability = SPOT.capabilities.find((item) => item.id === capabilityId);
  if (!capability) throw new Error(`Moving Head Spot has no "${capabilityId}".`);
  return { capability, settings: settingsOf(capability), ch: { coarse } };
}

const meta = {
  title: 'Organisms/Inspector/SettingsTable',
  component: SettingsTable,
  parameters: { layout: 'centered', ...ownFrame(220) },
  args: {
    ...tableOf('spot-gobo', 8),
    fixtureType: SPOT,
    mark: 'image',
    pictures: {},
    warning: null,
    onChange: () => {},
  },
  render: function Render(args) {
    const [settings, setSettings] = useState(args.settings);
    return (
      <div style={{ width: 272 }}>
        <SettingsTable {...args} settings={settings} onChange={setSettings} />
      </div>
    );
  },
} satisfies Meta<typeof SettingsTable>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Gobos: Story = { decorators: [inExampleShow()] };

/** The last one is dark. */
export const Colors: Story = {
  decorators: [inExampleShow()],
  args: {
    ...tableOf('spot-color', 7),
    settings: [
      ...tableOf('spot-color', 7).settings,
      { name: 'Blackout', dmxFrom: 64, dmxTo: 79, dark: true },
    ],
    mark: 'color',
  },
};

/** The hatched setting is dark. */
export const Dark: Story = {
  decorators: [inExampleShow()],
  args: { ...tableOf('spot-strobe', 6), mark: 'dark' },
};

/** The tooltip names the reason. */
export const Overlap: Story = {
  decorators: [inExampleShow()],
  args: {
    settings: [
      { name: 'Closed', dmxFrom: 0, dmxTo: 9, dark: true },
      { name: 'Open', dmxFrom: 8, dmxTo: 15 },
    ],
    mark: 'dark',
    warning: 'Two settings of Strobe share 8 to 9. It does not play until they lie apart.',
  },
};

export const ReadOnly: Story = { decorators: [inExampleShow()], args: { readOnly: true } };

export const Empty: Story = { decorators: [inExampleShow()], args: { settings: [] } };

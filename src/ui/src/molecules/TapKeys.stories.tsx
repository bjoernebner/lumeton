import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import type { Nudge } from '../protocol/wireTypes';
import { TapKeys } from './TapKeys';

const meta = {
  title: 'Molecules/Hardware/TapKeys',
  component: TapKeys,
  parameters: { layout: 'centered' },
  args: { steps: false, onTap: () => {}, onNudge: () => {} },
} satisfies Meta<typeof TapKeys>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Each press counts as a tap; a nudge lasts while its key is held. */
export const TapAndNudge: Story = {
  render: function Render() {
    const [taps, setTaps] = useState(0);
    const [nudge, setNudge] = useState<Nudge | null>(null);
    return (
      <>
        <TapKeys steps={false} onTap={() => setTaps((count) => count + 1)} onNudge={setNudge} />
        <output style={{ marginLeft: 8 }}>{nudge ?? taps}</output>
      </>
    );
  },
};

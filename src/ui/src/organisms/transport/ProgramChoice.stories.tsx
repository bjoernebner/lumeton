import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { pressFirstButton } from '../../../.storybook/play';
import { ProgramChoice } from './ProgramChoice';

const meta = {
  title: 'Organisms/Transport/ProgramChoice',
  component: ProgramChoice,
  parameters: { layout: 'padded', ...ownFrame(220) },
  render: () => (
    <div style={{ display: 'grid', width: 140 }}>
      <ProgramChoice />
    </div>
  ),
} satisfies Meta<typeof ProgramChoice>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Closed: Story = { decorators: [inExampleShow()] };

export const Open: Story = { decorators: [inExampleShow()], play: pressFirstButton };

export const AudioMissing: Story = {
  decorators: [
    inExampleShow({
      show: (message) => ({ ...message, programsWithoutAudioFile: ['sports-rock'] }),
    }),
  ],
  play: pressFirstButton,
};

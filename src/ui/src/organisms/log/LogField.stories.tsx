import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { appendLog } from '../../state/log';
import { LogField } from './LogField';

const meta = {
  title: 'Organisms/Status/LogField',
  component: LogField,
  parameters: { layout: 'fullscreen', ...ownFrame(200) },
  render: () => (
    <div style={{ display: 'flex', flexDirection: 'column', height: 176 }}>
      <LogField />
    </div>
  ),
} satisfies Meta<typeof LogField>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Errors in red, hints in plain text. */
export const Lines: Story = {
  decorators: [inExampleShow()],
  play: () => {
    appendLog('dmx', 'Enttec DMX USB Pro 02191437 sends universe 1.', 'hint');
    appendLog('audio', 'Audio file of "Sports Rock" is missing: audio/sports-rock.mp3');
    appendLog('edit', 'Meter "7": write numerator/denominator, like 7/8.');
  },
};

export const Empty: Story = { decorators: [inExampleShow()] };

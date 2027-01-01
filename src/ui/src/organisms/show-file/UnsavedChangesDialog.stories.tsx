import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { useUnsavedQuestion } from '../../state/unsavedChanges';
import { UnsavedChangesDialog } from './UnsavedChangesDialog';

const meta = {
  title: 'Organisms/Dialogs/UnsavedChangesDialog',
  component: UnsavedChangesDialog,
  parameters: { layout: 'fullscreen', ...ownFrame(260) },
} satisfies Meta<typeof UnsavedChangesDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Closing: Story = {
  decorators: [inExampleShow()],
  play: () => useUnsavedQuestion.setState({ question: { leaving: 'close', proceed: () => {} } }),
};

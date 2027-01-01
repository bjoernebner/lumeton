import type { Meta, StoryObj } from '@storybook/react-vite';
import { RemoteCodeField } from './RemoteCodeField';

const meta = {
  title: 'Molecules/RemoteCodeField',
  component: RemoteCodeField,
} satisfies Meta<typeof RemoteCodeField>;
export default meta;
type Story = StoryObj<typeof meta>;

export const WrongCode: Story = { args: { onCode: () => Promise.resolve('wrong') } };

export const TooSoon: Story = { args: { onCode: () => Promise.resolve('tooSoon') } };

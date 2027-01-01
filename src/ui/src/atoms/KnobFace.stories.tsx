import type { Meta, StoryObj } from '@storybook/react-vite';
import { KnobFace } from './KnobFace';

const meta = {
  title: 'Atoms/Hardware/KnobFace',
  component: KnobFace,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span className="knob" style={{ ['--knob-accent' as string]: 'var(--ui-accent-violet)' }}>
        <Story />
      </span>
    ),
  ],
  args: { face: { kind: 'center', share: 0.5 } },
} satisfies Meta<typeof KnobFace>;
export default meta;
type Story = StoryObj<typeof meta>;

/** At its middle, without a band. */
export const Neutral: Story = {};
/** The band fills from the middle. */
export const Center: Story = { args: { face: { kind: 'center', share: 0.35 } } };
/** Every step fills one field: `speed` at `4x`. */
export const Detents: Story = { args: { face: { kind: 'detents', count: 5, index: 4 } } };
/** The band fills from the start. */
export const Level: Story = { args: { face: { kind: 'level', share: 0.7 } } };
/** In the compact mixer. */
export const Small: Story = { args: { face: { kind: 'level', share: 0.7 }, small: true } };

import type { Decorator } from '@storybook/react-vite';

/** Renders a story in the 56px knob box of a mixer strip. */
export const inMixerPlace: Decorator = (Story) => (
  <div className="mixer-place">
    <div className="mixer-place-box">
      <Story />
    </div>
  </div>
);

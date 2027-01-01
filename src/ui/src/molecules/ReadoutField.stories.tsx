import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { NumberField } from './NumberField';
import { ReadoutField } from './ReadoutField';

function TempoField() {
  const [bpm, setBpm] = useState(97);
  return (
    <div className="transport-display">
      <ReadoutField
        value={bpm.toFixed(1)}
        unit="bpm"
        title="Tempo"
        className="transport-tempo"
        editor={(close) => (
          <NumberField
            value={bpm}
            min={20}
            max={300}
            decimals={1}
            ariaLabel="Tempo in bpm"
            typing
            onTypingEnd={close}
            onChange={setBpm}
          />
        )}
      />
    </div>
  );
}

const meta = {
  title: 'Molecules/Controls/ReadoutField',
  component: TempoField,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof TempoField>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A click on the tempo opens the editor. */
export const Tempo: Story = {};

/** Read-only; the tooltip names the input. */
export const FromMidiClock: Story = {
  render: () => (
    <div className="transport-display">
      <ReadoutField
        value="126.0"
        unit="midi"
        title="Tempo from MIDI clock, loopMIDI Port"
        className="transport-tempo"
      />
    </div>
  ),
};

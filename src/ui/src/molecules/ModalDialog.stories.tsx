import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ownFrame } from '../../.storybook/ownFrame';
import { Button } from '../atoms/Button';
import { everyKeyCommand } from '../lib/keyCommands';
import { ModalDialog } from './ModalDialog';

const meta = {
  title: 'Molecules/Menus/ModalDialog',
  component: ModalDialog,
  parameters: { layout: 'fullscreen', ...ownFrame(420) },
  args: {
    title: 'Unsaved Changes',
    onClose: () => {},
    actions: null,
    children: null,
  },
} satisfies Meta<typeof ModalDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

/** For a long list. The body scrolls. */
export const Wide: Story = {
  args: {
    title: 'Keyboard Shortcuts',
    wide: true,
    actions: (
      <Button look="text" onClick={() => {}}>
        Close
      </Button>
    ),
    children: (
      <div>
        {everyKeyCommand().map(({ cap, does }) => (
          <p key={`${cap}/${does}`} className="modal-dialog-text">
            {does}: {cap}
          </p>
        ))}
      </div>
    ),
  },
};

/** The last action has the focus, so Enter confirms it. */
export const Default: Story = {
  render: function Render(args) {
    const [open, setOpen] = useState(true);
    return (
      <div style={{ height: '100vh', background: 'var(--ui-panel-deep)', padding: 16 }}>
        <Button look="text" title="Open the dialog" onClick={() => setOpen(true)}>
          Open
        </Button>
        {open ? (
          <ModalDialog
            {...args}
            onClose={() => setOpen(false)}
            actions={
              <>
                <Button look="text" onClick={() => setOpen(false)}>
                  Discard
                </Button>
                <Button look="text" onClick={() => setOpen(false)}>
                  Cancel
                </Button>
                <Button look="text" className="is-main" onClick={() => setOpen(false)}>
                  Save
                </Button>
              </>
            }
          >
            <p className="modal-dialog-text">
              Save the changes to Summer Tour before closing Lumeton?
            </p>
          </ModalDialog>
        ) : null}
      </div>
    );
  },
};

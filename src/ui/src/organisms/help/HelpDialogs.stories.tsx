import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { HelpDialogs } from './HelpDialogs';

const ABOUT: LumetonAbout = {
  version: '0.1.0',
  licenseTexts: ['GNU AFFERO GENERAL PUBLIC LICENSE\nVersion 3, 19 November 2007'],
  engine: [
    { name: 'serde', version: '1.0.228', license: 'MIT OR Apache-2.0', licenseTexts: [] },
    { name: 'tungstenite', version: '0.28.0', license: 'MIT OR Apache-2.0', licenseTexts: [] },
  ],
  ui: [
    { name: 'react', version: '19.2.8', license: 'MIT', licenseTexts: [] },
    { name: 'three', version: '0.187.0', license: 'MIT', licenseTexts: [] },
  ],
  library: [{ name: 'Open Fixture Library', version: '110fae0', license: 'MIT', licenseTexts: [] }],
};

const meta = {
  title: 'Organisms/Dialogs/HelpDialogs',
  component: HelpDialogs,
  parameters: { layout: 'fullscreen', ...ownFrame(520) },
} satisfies Meta<typeof HelpDialogs>;
export default meta;
type Story = StoryObj<typeof meta>;

export const KeyboardShortcuts: Story = {
  decorators: [inExampleShow({ ui: { helpDialog: 'keyboardShortcuts' } })],
};

/** The desktop shell reads the data from the build. */
export const About: Story = {
  decorators: [inExampleShow({ ui: { helpDialog: 'about' } })],
  beforeEach: () => {
    // Storybook has no desktop shell, so this replaces the part the dialog needs.
    const shell: Pick<LumetonDesktop, 'aboutLumeton'> = { aboutLumeton: async () => ABOUT };
    window.lumetonDesktop = shell as LumetonDesktop;
    return () => {
      delete window.lumetonDesktop;
    };
  },
};

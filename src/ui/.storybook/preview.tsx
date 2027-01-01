import type { Preview } from '@storybook/react-vite';
import { themes } from 'storybook/theming';

import '@fontsource-variable/chivo';
import '@fontsource-variable/chivo-mono';
import '../src/styles/index.css';

const preview: Preview = {
  tags: ['autodocs'],
  parameters: {
    layout: 'centered',
    // Open the canvas, not the Docs page.
    viewMode: 'story',
    options: { storySort: { order: ['Foundations', 'Atoms', 'Molecules', 'Organisms'] } },
    docs: {
      theme: themes.dark,
    },
  },
};

export default preview;

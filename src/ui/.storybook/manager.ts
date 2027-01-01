import { addons } from 'storybook/manager-api';
import { themes } from 'storybook/theming';

/** The dark theme of Storybook itself. */
addons.setConfig({
  theme: themes.dark,
  initialActive: 'canvas',
});

import type { StorybookConfig } from '@storybook/react-vite';

/**
 * Atoms use no other component except `Tooltip`, molecules combine them and never read a store, organisms
 * read the stores. `.oxlintrc.json` checks the imports of each layer. Organisms play in the example show
 * (`example/inExampleShow.tsx`), with the catalog that the engine's tests generate (`engineCatalog.ts`).
 */
const config: StorybookConfig = {
  stories: [
    './foundations/*.stories.tsx',
    '../src/atoms/**/*.stories.@(ts|tsx)',
    '../src/molecules/**/*.stories.@(ts|tsx)',
    '../src/organisms/**/*.stories.@(ts|tsx)',
  ],
  addons: ['@storybook/addon-docs'],
  framework: '@storybook/react-vite',
  staticDirs: ['../public'],
  // The production CSP (vite.config.ts) would block Storybook's inline script.
  viteFinal: (cfg) => ({
    ...cfg,
    plugins: (cfg.plugins ?? [])
      .flat()
      .filter(
        (p) => !(p && typeof p === 'object' && 'name' in p && p.name === 'lumeton-production-csp'),
      ),
  }),
};

export default config;

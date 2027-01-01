import react from '@vitejs/plugin-react';
import { defineConfig, type Plugin } from 'vite';
import { HOST_WS_URL } from './src/protocol/hostAddress.ts';
import { aboutFile } from './aboutFile.ts';

// The production page may only load its own files and connect to the host. Not in development, because the
// Vite server needs inline scripts for hot reload.
const PRODUCTION_CSP = [
  "default-src 'none'",
  "script-src 'self'",
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' data:",
  "font-src 'self' data:",
  `connect-src 'self' ${HOST_WS_URL}`,
  "base-uri 'none'",
  "object-src 'none'",
  "form-action 'none'",
].join('; ');

function productionCsp(): Plugin {
  return {
    name: 'lumeton-production-csp',
    apply: 'build',
    transformIndexHtml: () => [
      {
        tag: 'meta',
        attrs: { 'http-equiv': 'Content-Security-Policy', content: PRODUCTION_CSP },
        injectTo: 'head-prepend',
      },
    ],
  };
}

/**
 * Moves the letters of Chivo and Chivo Mono down by 3 %. Chromium rounds the baseline up to a whole pixel, so
 * words would stand 1px above the symbols beside them. The line height stays the same.
 */
function centeredFonts(): Plugin {
  return {
    name: 'lumeton-centered-fonts',
    enforce: 'pre',
    transform(code, id) {
      if (!id.includes('/@fontsource-variable/') || !id.endsWith('.css')) return null;
      const metrics = 'ascent-override: 97%;\n  descent-override: 21%;\n  ';
      return { code: code.replaceAll('src: url(', `${metrics}src: url(`), map: null };
    },
  };
}

// Relative asset URLs, so the build also loads from file:// (Electron).
export default defineConfig({
  plugins: [react(), centeredFonts(), productionCsp(), aboutFile()],
  base: './',
  // The bundle loads from disk, so its size does not matter.
  build: { chunkSizeWarningLimit: 2048 },
});

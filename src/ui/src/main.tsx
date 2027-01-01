import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource-variable/chivo';
import '@fontsource-variable/chivo-mono';
import App from './app/App';
import { pageFailed } from './app/pageFailure';
import './styles/index.css';

createRoot(document.getElementById('root')!, { onUncaughtError: pageFailed }).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

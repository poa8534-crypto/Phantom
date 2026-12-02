import {createRoot} from 'react-dom/client';
import App from './App.tsx';
import { AuthGate } from './auth/AuthGate';
import { ErrorBoundary } from './components/ErrorBoundary';
import { OverlayApp } from './components/OverlayApp';
import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/600.css';
import '@fontsource/jetbrains-mono/700.css';
import '@fontsource/plus-jakarta-sans/400.css';
import '@fontsource/plus-jakarta-sans/500.css';
import '@fontsource/plus-jakarta-sans/600.css';
import '@fontsource/plus-jakarta-sans/700.css';
import './index.css';

createRoot(document.getElementById('root')!).render(
  <ErrorBoundary label="app">{location.hash === '#overlay' ? <OverlayApp /> : <AuthGate><App /></AuthGate>}</ErrorBoundary>,
);

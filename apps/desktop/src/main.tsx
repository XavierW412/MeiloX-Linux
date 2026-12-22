import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/liquid-glass.css';
import { App } from './App';
import { DesktopLyricsWindow } from './windows/DesktopLyricsWindow';

const isDesktopLyrics = window.location.hash === '#desktop-lyrics';

createRoot(document.getElementById('root')!).render(
  <StrictMode>{isDesktopLyrics ? <DesktopLyricsWindow /> : <App />}</StrictMode>,
);

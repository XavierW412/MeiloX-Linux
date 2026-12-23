import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/liquid-glass.css';
import { App } from './App';
import { DesktopLyricsWindow } from './windows/DesktopLyricsWindow';
import { MiniPlayerWindow } from './windows/MiniPlayerWindow';

const hash = window.location.hash;
if (hash === '#desktop-lyrics' || hash === '#mini-player') {
  document.documentElement.classList.add('window-transparent');
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {hash === '#desktop-lyrics' ? (
      <DesktopLyricsWindow />
    ) : hash === '#mini-player' ? (
      <MiniPlayerWindow />
    ) : (
      <App />
    )}
  </StrictMode>,
);

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from './App';

describe('MeiloX-Linux Desktop Shell', () => {
  it('renders Apple Music Liquid Glass sidebar and mini player', () => {
    render(<App />);
    expect(screen.getByText('MeiloX')).toBeInTheDocument();
    expect(screen.getByRole('navigation', { name: '主导航' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '播放' })).toBeInTheDocument();
  });

  it('opens fullscreen dynamic player with word-by-word lyrics', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: '展开逐字歌词' }));
    expect(screen.getByRole('dialog', { name: '全屏播放器' })).toBeInTheDocument();
    expect(screen.getByText('遥かティルナノーグ')).toBeInTheDocument();
  });
});

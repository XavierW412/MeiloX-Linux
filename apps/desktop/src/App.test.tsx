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

  it('opens fullscreen dynamic player with lyrics and volume controls', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: '展开逐字歌词' }));
    expect(screen.getByRole('dialog', { name: '全屏播放器' })).toBeInTheDocument();
    expect(screen.getByText('遥かティルナノーグ')).toBeInTheDocument();
    expect(screen.getByLabelText('音量')).toBeInTheDocument();
  });

  it('switches to Local Music scanner and 10-band Equalizer settings', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: '本地音乐' }));
    expect(screen.getByText('本地音乐目录扫描')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    expect(screen.getByText('10 段参量均衡器 (Rust Biquad DSP)')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '音源插件' }));
    expect(screen.getByText('MeiloX 官方插件市场 (MeiloX-Source-Registry)')).toBeInTheDocument();
  });
});

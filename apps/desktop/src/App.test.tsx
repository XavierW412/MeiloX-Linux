import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from './App';
import { DesktopLyricsWindow } from './windows/DesktopLyricsWindow';

describe('MeiloX-Linux Desktop Shell', () => {
  it('renders Apple Music Liquid Glass sidebar and mini player', () => {
    render(<App />);
    expect(screen.getByText('MeiloX')).toBeInTheDocument();
    expect(screen.getByRole('navigation', { name: '主导航' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '播放' })).toBeInTheDocument();
  });

  it('opens fullscreen dynamic player with word-by-word karaoke lyrics and controls', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: '展开逐字歌词' }));
    expect(screen.getByRole('dialog', { name: '全屏播放器' })).toBeInTheDocument();
    expect(screen.getByText('ティル')).toBeInTheDocument();
    expect(screen.getByLabelText('音量')).toBeInTheDocument();

    // Test translation toggle & lyric timing offset adjustment
    expect(screen.getByText('遥远的梦幻岛')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '切换翻译歌词' }));
    expect(screen.queryByText('遥远的梦幻岛')).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '歌词延后 100ms' }));
    expect(screen.getByText('+100ms')).toBeInTheDocument();
  });

  it('switches to Local Music scanner, 10-band Equalizer settings, and Sources Marketplace', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: '本地音乐' }));
    expect(screen.getByText('本地音乐目录扫描')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    expect(screen.getByText('10 段参量均衡器 (Rust Biquad DSP)')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '音源插件' }));
    expect(screen.getByText('MeiloX 官方插件市场 (MeiloX-Source-Registry)')).toBeInTheDocument();
  });

  it('renders Desktop Floating Lyrics window with lock toggle', () => {
    render(<DesktopLyricsWindow />);
    expect(screen.getByText('遥かティルナノーグ')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '锁定悬浮歌词' }));
    expect(screen.getByRole('button', { name: '解锁悬浮歌词' })).toBeInTheDocument();
  });
});

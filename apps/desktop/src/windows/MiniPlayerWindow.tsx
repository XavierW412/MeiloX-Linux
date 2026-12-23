import { type MouseEvent, useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  Heart,
  Maximize2,
  Music2,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  X,
} from 'lucide-react';
import {
  focusMainWindowIpc,
  isTauriRuntime,
  toggleMiniPlayerIpc,
} from '../api/bridge';
import { LiquidSlider } from '../design-system/Controls';
import { usePlayerStore } from '../stores/usePlayerStore';

function formatTime(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${(s % 60).toString().padStart(2, '0')}`;
}

export function MiniPlayerWindow() {
  const {
    tracks,
    currentIndex,
    isPlaying,
    positionMs,
    likedTrackMap,
    hydrateFromCore,
    togglePlayPause,
    toggleTrackLike,
    nextTrack,
    prevTrack,
    seek,
  } = usePlayerStore();
  const [previewMs, setPreviewMs] = useState<number | null>(null);

  useEffect(() => {
    document.documentElement.classList.add('window-transparent');
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void hydrateFromCore().then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, [hydrateFromCore]);

  const track = tracks[currentIndex];
  const duration = Math.max(1, track?.durationMs ?? 1);
  const displayPos = previewMs ?? positionMs;
  const isLiked = track ? Boolean(likedTrackMap[track.id]) : false;

  const handleStartDrag = (e: MouseEvent) => {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest('button, input')) return;
    if (isTauriRuntime()) {
      void getCurrentWindow().startDragging().catch(() => {});
    }
  };

  return (
    <div
      onMouseDown={handleStartDrag}
      data-tauri-drag-region
      className="relative flex h-full w-full flex-col justify-between overflow-hidden rounded-[20px] border border-white/22 bg-[#16161c]/82 p-3.5 text-[#f5f5f7] shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.28),0_14px_34px_rgba(0,0,0,0.48)] backdrop-blur-2xl select-none"
    >
      {/* 真实专辑封面液态模糊底光 */}
      {track?.artworkUri && (
        <img
          src={track.artworkUri}
          alt=""
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 h-full w-full scale-125 object-cover opacity-40 blur-[26px] saturate-[1.8]"
        />
      )}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 bg-gradient-to-b from-white/[0.08] via-black/25 to-black/50"
      />

      {/* 顶行：封面 + 曲名艺人 + 展开主窗/关闭 */}
      <div className="relative z-10 flex items-center gap-3">
        <div className="flex h-[44px] w-[44px] shrink-0 items-center justify-center overflow-hidden rounded-[10px] bg-white/12 shadow-md ring-1 ring-white/15">
          {track?.artworkUri ? (
            <img src={track.artworkUri} alt="" className="h-full w-full object-cover" />
          ) : (
            <Music2 size={18} className="text-white/65" />
          )}
        </div>
        <div className="min-w-0 flex-1">
          <div className="truncate text-[13.5px] font-semibold leading-tight">
            {track?.title ?? '未在播放'}
          </div>
          <div className="mt-0.5 truncate text-[11.5px] text-white/70">
            {track?.artist ?? '网易云音乐'}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            aria-label="回到主窗口"
            title="回到主窗口"
            onClick={() => void focusMainWindowIpc()}
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/70 transition hover:bg-white/16 hover:text-white"
          >
            <Maximize2 size={13} />
          </button>
          <button
            type="button"
            aria-label="关闭迷你窗口"
            title="关闭迷你窗"
            onClick={() => void toggleMiniPlayerIpc()}
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/70 transition hover:bg-white/16 hover:text-white"
          >
            <X size={14} />
          </button>
        </div>
      </div>

      {/* 进度条：本地拖拽防回弹 + 时间预览 */}
      <div className="relative z-10 flex items-center gap-2">
        <span className="tabular-nums w-8 text-[10.5px] text-white/65">{formatTime(displayPos)}</span>
        <LiquidSlider
          ariaLabel="迷你窗进度"
          min={0}
          max={duration}
          step={250}
          value={Math.min(positionMs, duration)}
          commitOnRelease
          onPreviewChange={setPreviewMs}
          onChange={seek}
          tone="light"
          className="flex-1"
        />
        <span className="tabular-nums w-8 text-right text-[10.5px] text-white/65">
          {formatTime(track?.durationMs ?? 0)}
        </span>
      </div>

      {/* 播控行：红心 + 上一首 + 液态播放钮 + 下一首 */}
      <div className="relative z-10 flex items-center justify-between px-2">
        <button
          type="button"
          disabled={!track || track.providerId === 'local'}
          aria-label={isLiked ? '取消喜欢' : '喜欢'}
          onClick={() => {
            if (track) void toggleTrackLike(track);
          }}
          className={`flex h-7 w-7 items-center justify-center rounded-full transition hover:bg-white/14 ${
            isLiked ? 'text-[#ff3b30]' : 'text-white/75'
          }`}
        >
          <Heart size={14} fill={isLiked ? 'currentColor' : 'none'} />
        </button>

        <div className="flex items-center gap-4">
          <button
            type="button"
            aria-label="上一首"
            onClick={prevTrack}
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/85 transition hover:bg-white/14 hover:text-white"
          >
            <SkipBack size={16} fill="currentColor" />
          </button>
          <button
            type="button"
            aria-label={isPlaying ? '暂停' : '播放'}
            onClick={togglePlayPause}
            className="liquid-hud-pill flex h-9 w-9 items-center justify-center rounded-full text-white transition hover:scale-105 active:scale-95"
          >
            {isPlaying ? (
              <Pause size={16} fill="currentColor" />
            ) : (
              <Play size={16} fill="currentColor" className="translate-x-0.5" />
            )}
          </button>
          <button
            type="button"
            aria-label="下一首"
            onClick={nextTrack}
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/85 transition hover:bg-white/14 hover:text-white"
          >
            <SkipForward size={16} fill="currentColor" />
          </button>
        </div>

        <span className="tabular-nums rounded-full bg-white/12 px-2 py-0.5 text-[10px] font-medium text-white/80">
          {track?.quality ?? '极高'}
        </span>
      </div>
    </div>
  );
}

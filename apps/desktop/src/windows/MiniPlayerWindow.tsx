import { useEffect } from 'react';
import { Music2, Pause, Play, SkipBack, SkipForward, X } from 'lucide-react';
import { toggleMiniPlayerIpc } from '../api/bridge';
import { usePlayerStore } from '../stores/usePlayerStore';

export function MiniPlayerWindow() {
  const {
    tracks,
    currentIndex,
    isPlaying,
    positionMs,
    hydrateFromCore,
    togglePlayPause,
    nextTrack,
    prevTrack,
    seek,
  } = usePlayerStore();

  useEffect(() => {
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
  const progress = Math.min(100, Math.max(0, (positionMs / duration) * 100));

  return (
    <div className="flex h-full w-full flex-col justify-between rounded-[14px] border border-white/15 bg-[#1c1c1e]/92 p-3 text-[#f5f5f7] shadow-xl">
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center overflow-hidden rounded-[7px] bg-white/10">
          {track?.artworkUri ? (
            <img src={track.artworkUri} alt="" className="h-full w-full object-cover" />
          ) : (
            <Music2 size={16} className="text-white/60" />
          )}
        </div>
        <div className="min-w-0 flex-1">
          <div className="truncate text-[13px] font-semibold">{track?.title ?? '未在播放'}</div>
          <div className="truncate text-[11px] text-white/65">{track?.artist ?? 'MeiloX-Linux'}</div>
        </div>
        <button
          type="button"
          aria-label="关闭迷你窗口"
          onClick={() => void toggleMiniPlayerIpc()}
          className="rounded-full p-1 text-white/60 hover:bg-white/10 hover:text-white"
        >
          <X size={14} />
        </button>
      </div>

      <div className="relative h-1.5 w-full overflow-hidden rounded-full bg-white/15">
        <div className="h-full rounded-full bg-[#ff3b30]" style={{ width: `${progress}%` }} />
        <input
          type="range"
          aria-label="迷你窗进度"
          min={0}
          max={duration}
          value={Math.min(positionMs, duration)}
          onChange={(e) => seek(Number(e.target.value))}
          className="absolute inset-0 cursor-pointer opacity-0"
        />
      </div>

      <div className="flex items-center justify-center gap-5">
        <button type="button" aria-label="上一首" onClick={prevTrack} className="text-white/80 hover:text-white">
          <SkipBack size={16} fill="currentColor" />
        </button>
        <button
          type="button"
          aria-label={isPlaying ? '暂停' : '播放'}
          onClick={togglePlayPause}
          className="flex h-8 w-8 items-center justify-center rounded-full bg-white/15 hover:bg-white/25"
        >
          {isPlaying ? <Pause size={16} fill="currentColor" /> : <Play size={16} fill="currentColor" />}
        </button>
        <button type="button" aria-label="下一首" onClick={nextTrack} className="text-white/80 hover:text-white">
          <SkipForward size={16} fill="currentColor" />
        </button>
      </div>
    </div>
  );
}

import { useState } from 'react';
import {
  ListMusic,
  MessageSquareQuote,
  Music2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
  X,
} from 'lucide-react';
import { LiquidSlider } from '../../design-system/Controls';
import { usePlayerStore } from '../../stores/usePlayerStore';

function formatTime(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function MiniPlayerCapsule() {
  const {
    tracks,
    currentIndex,
    isPlaying,
    isLoading,
    positionMs,
    volume,
    seek,
    setVolume,
    shuffle,
    repeatMode,
    sidePanel,
    error,
    clearError,
    togglePlayPause,
    nextTrack,
    prevTrack,
    toggleShuffle,
    cycleRepeat,
    toggleSidePanel,
    setFullscreenOpen,
  } = usePlayerStore();

  const [volumeOpen, setVolumeOpen] = useState(false);
  const [scrubMs, setScrubMs] = useState<number | null>(null);

  const track = tracks[currentIndex];
  // 原版规格：无当前歌曲时不显示底栏且不留空。
  if (!track) return null;

  const duration = Math.max(1, track.durationMs);
  const displayPosMs = scrubMs ?? positionMs;
  const progressRatio = Math.min(1, Math.max(0, displayPosMs / duration));

  return (
    <div className="pointer-events-none absolute inset-x-0 bottom-[10px] z-30 flex flex-col items-center gap-1.5 px-6">
      {error && (
        <div
          role="alert"
          className="error-banner pointer-events-auto flex w-full max-w-[700px] items-center justify-between gap-2 rounded-full px-4 py-1.5 text-[12px]"
        >
          <span className="truncate">{error}</span>
          <button
            type="button"
            aria-label="关闭错误提示"
            onClick={clearError}
            className="shrink-0 rounded-full p-0.5 hover:bg-black/10"
          >
            <X size={14} />
          </button>
        </div>
      )}

      <div className="melox-bottom-capsule glass-capsule pointer-events-auto relative flex w-full items-center gap-[9px]">
        {/* 左控制区：宽度 148px */}
        <div className="flex w-[148px] shrink-0 items-center justify-between">
          <button
            type="button"
            onClick={toggleShuffle}
            aria-label="随机播放"
            className={`flex h-7 w-7 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)] ${
              shuffle ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
            }`}
          >
            <Shuffle size={14} />
          </button>
          <button
            type="button"
            onClick={prevTrack}
            aria-label="上一首"
            className="flex h-7 w-7 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)]"
          >
            <SkipBack size={15} fill="currentColor" />
          </button>
          <button
            type="button"
            onClick={togglePlayPause}
            aria-label={isPlaying || isLoading ? '暂停' : '播放'}
            className={`flex h-8 w-8 items-center justify-center rounded-full text-[var(--mx-text)] transition hover:bg-[var(--mx-pill-hover)] active:scale-95 ${
              isLoading ? 'animate-pulse text-[var(--mx-accent)]' : ''
            }`}
          >
            {isPlaying || isLoading ? (
              <Pause size={17} fill="currentColor" />
            ) : (
              <Play size={17} fill="currentColor" />
            )}
          </button>
          <button
            type="button"
            onClick={nextTrack}
            aria-label="下一首"
            className="flex h-7 w-7 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)]"
          >
            <SkipForward size={15} fill="currentColor" />
          </button>
          <button
            type="button"
            onClick={cycleRepeat}
            aria-label="循环模式"
            className={`flex h-7 w-7 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)] ${
              repeatMode !== 'off' ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
            }`}
          >
            {repeatMode === 'one' ? <Repeat1 size={14} /> : <Repeat size={14} />}
          </button>
        </div>

        {/* 中部曲目槽与底部可展开进度轨 */}
        <div className="relative flex min-w-0 flex-1 flex-col justify-center">
          <button
            type="button"
            onClick={() => setFullscreenOpen(true)}
            aria-label="打开沉浸播放页"
            className="flex min-w-0 items-center gap-2.5 rounded-xl px-1.5 py-1 text-left transition hover:bg-[var(--mx-pill-hover)]"
          >
            {track.artworkUri ? (
              <img
                src={track.artworkUri}
                alt={track.title}
                className="h-9 w-9 shrink-0 rounded-[7px] object-cover"
              />
            ) : (
              <div
                className="grid h-9 w-9 shrink-0 place-items-center rounded-[7px] text-white"
                style={{
                  background: `linear-gradient(135deg, ${track.palette[0]}, ${track.palette[1]})`,
                }}
              >
                <Music2 size={16} />
              </div>
            )}
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13px] font-semibold leading-tight text-[var(--mx-text)]">
                {track.title}
              </div>
              <div className="flex items-center justify-between gap-2 text-[11.5px] text-[var(--mx-muted)]">
                <span className="truncate">{track.artist}</span>
                <span className="tabular-nums shrink-0 text-[10.5px]">
                  {formatTime(displayPosMs)} / {formatTime(track.durationMs)}
                </span>
              </div>
            </div>
          </button>

          <div className="relative mt-0.5 flex items-center px-1.5">
            <div className="melox-progress-track relative w-full overflow-hidden rounded-full bg-[var(--mx-pill-active)]">
              <div
                className={`h-full rounded-full transition-[width] duration-100 ${
                  isLoading
                    ? 'animate-pulse bg-[var(--mx-accent)]'
                    : 'bg-[var(--mx-text)]/80'
                }`}
                style={{ width: `${isLoading && progressRatio === 0 ? 35 : progressRatio * 100}%` }}
              />
            </div>
            <input
              type="range"
              aria-label="迷你播放器进度"
              disabled={!track.durationMs}
              min={0}
              max={duration}
              value={Math.min(displayPosMs, duration)}
              onPointerDown={() => setScrubMs(positionMs)}
              onChange={(event) => {
                const next = Number(event.target.value);
                if (scrubMs !== null) setScrubMs(next);
                else seek(next);
              }}
              onPointerUp={(event) => {
                if (scrubMs !== null) {
                  const finalMs = Number((event.currentTarget as HTMLInputElement).value);
                  setScrubMs(null);
                  seek(finalMs);
                }
              }}
              onBlur={() => {
                if (scrubMs !== null) {
                  const finalMs = scrubMs;
                  setScrubMs(null);
                  seek(finalMs);
                }
              }}
              className="absolute inset-x-1.5 h-4 cursor-pointer opacity-0"
            />
          </div>
        </div>

        {/* 右侧控制区：展开音量时隐藏并禁用被覆盖控件 */}
        <div className="flex shrink-0 items-center gap-[1px]">
          {!volumeOpen ? (
            <>
              <button
                type="button"
                onClick={() => toggleSidePanel('lyrics')}
                aria-label="切换歌词侧栏"
                aria-pressed={sidePanel === 'lyrics'}
                className={`flex h-9 w-9 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)] ${
                  sidePanel === 'lyrics' ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
                }`}
              >
                <MessageSquareQuote size={16} />
              </button>
              <button
                type="button"
                onClick={() => toggleSidePanel('queue')}
                aria-label="切换播放队列侧栏"
                aria-pressed={sidePanel === 'queue'}
                className={`flex h-9 w-9 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)] ${
                  sidePanel === 'queue' ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
                }`}
              >
                <ListMusic size={16} />
              </button>
              <button
                type="button"
                onClick={() => setVolumeOpen(true)}
                aria-label="展开音量滑杆"
                className="flex h-9 w-9 items-center justify-center rounded-full text-[var(--mx-muted)] transition hover:bg-[var(--mx-pill-hover)]"
              >
                <Volume2 size={16} />
              </button>
            </>
          ) : (
            <div className="glass-surface flex h-9 items-center gap-2 rounded-full px-3">
              <button
                type="button"
                onClick={() => setVolumeOpen(false)}
                aria-label="收起音量滑杆"
                className="text-[var(--mx-text)]"
              >
                <Volume2 size={15} />
              </button>
              <LiquidSlider
                ariaLabel="播放器音量"
                min={0}
                max={1}
                step={0.01}
                value={volume}
                onChange={setVolume}
                className="w-20"
              />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

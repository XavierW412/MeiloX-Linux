import {
  ListMusic,
  MessageSquareQuote,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
} from 'lucide-react';
import { usePlayerStore } from '../../stores/usePlayerStore';

export function MiniPlayerCapsule() {
  const {
    tracks,
    currentIndex,
    isPlaying,
    shuffle,
    repeatMode,
    togglePlayPause,
    nextTrack,
    prevTrack,
    toggleShuffle,
    cycleRepeat,
    setFullscreenOpen,
  } = usePlayerStore();

  const track = tracks[currentIndex];
  if (!track) return null;

  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-5 z-30 flex justify-center px-6">
      <div className="glass-capsule pointer-events-auto flex h-[58px] w-full max-w-[680px] items-center justify-between gap-3 rounded-full px-4">
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={toggleShuffle}
            aria-label="随机播放"
            className={`rounded-full p-2 transition hover:bg-[var(--mx-pill-hover)] ${
              shuffle ? 'text-[var(--mx-accent)]' : 'opacity-70'
            }`}
          >
            <Shuffle size={15} />
          </button>
          <button
            type="button"
            onClick={prevTrack}
            aria-label="上一首"
            className="rounded-full p-2 transition hover:bg-[var(--mx-pill-hover)]"
          >
            <SkipBack size={17} fill="currentColor" />
          </button>
          <button
            type="button"
            onClick={togglePlayPause}
            aria-label={isPlaying ? '暂停' : '播放'}
            className="flex h-9 w-9 items-center justify-center rounded-full bg-[var(--mx-text)] text-[var(--mx-bg)] transition active:scale-95"
          >
            {isPlaying ? <Pause size={16} fill="currentColor" /> : <Play size={16} fill="currentColor" />}
          </button>
          <button
            type="button"
            onClick={nextTrack}
            aria-label="下一首"
            className="rounded-full p-2 transition hover:bg-[var(--mx-pill-hover)]"
          >
            <SkipForward size={17} fill="currentColor" />
          </button>
          <button
            type="button"
            onClick={cycleRepeat}
            aria-label="循环模式"
            className={`rounded-full p-2 transition hover:bg-[var(--mx-pill-hover)] ${
              repeatMode !== 'off' ? 'text-[var(--mx-accent)]' : 'opacity-70'
            }`}
          >
            {repeatMode === 'one' ? <Repeat1 size={15} /> : <Repeat size={15} />}
          </button>
        </div>

        <button
          type="button"
          onClick={() => setFullscreenOpen(true)}
          className="flex min-w-0 flex-1 items-center gap-3 rounded-full px-2 py-1 text-left transition hover:bg-[var(--mx-pill-hover)]"
        >
          {track.artworkUri ? (
            <img
              src={track.artworkUri}
              alt={track.title}
              className="h-10 w-10 shrink-0 rounded-lg object-cover shadow-sm"
            />
          ) : (
            <div
              className="h-10 w-10 shrink-0 rounded-lg shadow-sm"
              style={{
                background: `linear-gradient(135deg, ${track.palette[0]}, ${track.palette[1]})`,
              }}
            />
          )}
          <div className="min-w-0 flex-1">
            <div className="truncate text-[13.5px] font-semibold leading-tight">{track.title}</div>
            <div className="truncate text-[12px] text-[var(--mx-text-muted)]">{track.artist}</div>
          </div>
        </button>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setFullscreenOpen(true)}
            aria-label="展开逐字歌词"
            className="rounded-full p-2 transition hover:bg-[var(--mx-pill-hover)]"
          >
            <MessageSquareQuote size={17} />
          </button>
          <button
            type="button"
            onClick={() => setFullscreenOpen(true)}
            aria-label="播放队列"
            className="rounded-full p-2 transition hover:bg-[var(--mx-pill-hover)]"
          >
            <ListMusic size={17} />
          </button>
        </div>
      </div>
    </div>
  );
}

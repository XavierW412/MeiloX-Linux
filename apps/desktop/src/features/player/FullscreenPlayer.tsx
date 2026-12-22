import {
  ChevronDown,
  Pause,
  Play,
  Repeat,
  Shuffle,
  SkipBack,
  SkipForward,
  Star,
  Volume2,
} from 'lucide-react';
import { DynamicMeshCanvas } from '../../design-system/DynamicMeshCanvas';
import { usePlayerStore } from '../../stores/usePlayerStore';

function formatTime(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function FullscreenPlayer() {
  const {
    fullscreenOpen,
    tracks,
    currentIndex,
    isPlaying,
    positionMs,
    volume,
    lyrics,
    reduceTransparency,
    setFullscreenOpen,
    togglePlayPause,
    nextTrack,
    prevTrack,
    seek,
    setVolume,
  } = usePlayerStore();

  const track = tracks[currentIndex];
  if (!fullscreenOpen || !track) return null;

  const adjustedPos = positionMs + lyrics.offsetMs;
  const activeIdx = lyrics.lines.reduce(
    (acc, line, idx) => (adjustedPos >= line.startMs ? idx : acc),
    0,
  );

  return (
    <div
      role="dialog"
      aria-label="全屏播放器"
      className="fixed inset-0 z-50 flex flex-col overflow-hidden text-white"
    >
      <DynamicMeshCanvas
        colors={track.palette}
        paused={!isPlaying}
        reducedTransparency={reduceTransparency}
      />

      <div className="relative z-10 flex items-center justify-center pt-4">
        <button
          type="button"
          onClick={() => setFullscreenOpen(false)}
          aria-label="关闭全屏播放器"
          className="flex items-center gap-1 rounded-full bg-white/15 px-4 py-1.5 text-xs font-medium backdrop-blur-md transition hover:bg-white/25"
        >
          <ChevronDown size={16} />
          收起播放器
        </button>
      </div>

      <div className="relative z-10 mx-auto grid w-full max-w-[1160px] flex-1 grid-cols-1 items-center gap-12 px-10 pb-10 lg:grid-cols-2">
        <div className="mx-auto flex w-full max-w-[400px] flex-col">
          {track.artworkUri ? (
            <img
              src={track.artworkUri}
              alt={track.title}
              className={`spring-smooth aspect-square w-full rounded-[20px] object-cover shadow-[0_28px_60px_rgba(0,0,0,0.45)] ${
                isPlaying ? 'scale-100' : 'scale-[0.94]'
              }`}
            />
          ) : (
            <div
              className={`spring-smooth aspect-square w-full rounded-[20px] shadow-[0_28px_60px_rgba(0,0,0,0.45)] ${
                isPlaying ? 'scale-100' : 'scale-[0.94]'
              }`}
              style={{
                background: `linear-gradient(145deg, ${track.palette[0]}, ${track.palette[1]}, ${track.palette[2]})`,
              }}
            />
          )}

          <div className="mt-7 flex items-center justify-between gap-4">
            <div className="min-w-0">
              <h2 className="truncate text-[22px] font-bold tracking-tight">{track.title}</h2>
              <p className="truncate text-[15px] text-white/70">{track.artist}</p>
            </div>
            <button
              type="button"
              aria-label="收藏歌曲"
              className="rounded-full bg-white/15 p-2.5 backdrop-blur-md transition hover:bg-white/25"
            >
              <Star size={18} />
            </button>
          </div>

          <div className="mt-5">
            <input
              type="range"
              min={0}
              max={Math.max(1, track.durationMs)}
              value={Math.min(positionMs, Math.max(1, track.durationMs))}
              onChange={(e) => seek(Number(e.target.value))}
              aria-label="播放进度"
              className="h-1.5 w-full cursor-pointer accent-white"
            />
            <div className="mt-2 flex items-center justify-between text-[12px] text-white/70">
              <span>{formatTime(positionMs)}</span>
              <span className="rounded-md bg-white/15 px-2 py-0.5 text-[11px] font-medium tracking-wide text-white/90">
                {track.quality}
              </span>
              <span>-{formatTime(Math.max(0, track.durationMs - positionMs))}</span>
            </div>
          </div>

          <div className="mt-6 flex items-center justify-between px-4">
            <Shuffle size={18} className="opacity-70" />
            <button type="button" onClick={prevTrack} aria-label="上一首">
              <SkipBack size={28} fill="currentColor" />
            </button>
            <button
              type="button"
              onClick={togglePlayPause}
              aria-label={isPlaying ? '暂停' : '播放'}
              className="flex h-14 w-14 items-center justify-center rounded-full bg-white/20 backdrop-blur-md transition hover:bg-white/30 active:scale-95"
            >
              {isPlaying ? (
                <Pause size={26} fill="currentColor" />
              ) : (
                <Play size={26} fill="currentColor" />
              )}
            </button>
            <button type="button" onClick={nextTrack} aria-label="下一首">
              <SkipForward size={28} fill="currentColor" />
            </button>
            <Repeat size={18} className="opacity-70" />
          </div>

          <div className="mt-5 flex items-center gap-3 px-4 text-white/75">
            <Volume2 size={16} />
            <input
              type="range"
              min={0}
              max={1}
              step={0.01}
              value={volume}
              onChange={(e) => setVolume(Number(e.target.value))}
              aria-label="音量"
              className="h-1 flex-1 cursor-pointer accent-white"
            />
          </div>
        </div>

        <div className="flex max-h-[72vh] flex-col gap-6 overflow-y-auto py-8 pr-2">
          {lyrics.lines.map((line, idx) => {
            const distance = Math.abs(idx - activeIdx);
            const active = idx === activeIdx;
            const blurPx = active ? 0 : Math.min(3.5, distance * 1.15);
            return (
              <button
                key={`${line.startMs}-${idx}`}
                type="button"
                onClick={() => seek(line.startMs)}
                className="spring-smooth text-left"
                style={{
                  opacity: active ? 1 : Math.max(0.28, 0.72 - distance * 0.16),
                  filter: `blur(${blurPx}px)`,
                  transform: active ? 'scale(1.02)' : 'scale(0.98)',
                }}
              >
                <div className="text-[28px] font-bold leading-snug tracking-tight">{line.text}</div>
                {line.translation && (
                  <div className="mt-1 text-[16px] font-medium text-white/80">
                    {line.translation}
                  </div>
                )}
                {line.romanization && (
                  <div className="mt-0.5 text-[13px] text-white/55">{line.romanization}</div>
                )}
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}

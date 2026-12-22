import {
  ChevronDown,
  Pause,
  Play,
  Repeat,
  Shuffle,
  SkipBack,
  SkipForward,
  ListMusic,
  Music2,
  MessageSquareQuote,
  Repeat1,
  Volume2,
} from 'lucide-react';
import { DynamicMeshCanvas } from '../../design-system/DynamicMeshCanvas';
import { KaraokeLyricsView } from '../lyrics/KaraokeLyricsView';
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
    fullscreenPanel,
    shuffle,
    repeatMode,
    toggleShuffle,
    cycleRepeat,
    selectTrack,
    busyPlayback,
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
    setLyrics,
  } = usePlayerStore();

  const track = tracks[currentIndex];
  if (!fullscreenOpen || !track) return null;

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

      <div className="relative z-10 flex shrink-0 items-center justify-center gap-3 pt-4">
        <button
          type="button"
          onClick={() => setFullscreenOpen(false)}
          aria-label="关闭全屏播放器"
          className="flex items-center gap-1 rounded-full bg-white/15 px-4 py-1.5 text-xs font-medium backdrop-blur-md transition hover:bg-white/25"
        >
          <ChevronDown size={16} />
          收起播放器
        </button>
        <button type="button" aria-label="查看歌词" onClick={() => setFullscreenOpen(true, 'lyrics')} className={`rounded-full p-2 ${fullscreenPanel === 'lyrics' ? 'bg-white/25' : 'bg-white/10'}`}><MessageSquareQuote size={17} /></button>
        <button type="button" aria-label="查看队列" onClick={() => setFullscreenOpen(true, 'queue')} className={`rounded-full p-2 ${fullscreenPanel === 'queue' ? 'bg-white/25' : 'bg-white/10'}`}><ListMusic size={17} /></button>
      </div>

      <div className="fullscreen-content relative z-10 mx-auto grid w-full max-w-[1160px] min-h-0 flex-1 items-center overflow-y-auto">
        <div className="full-track mx-auto flex w-full min-w-0 flex-col">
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
            <button type="button" aria-label="全屏随机播放" onClick={toggleShuffle} className={shuffle ? 'text-rose-300' : 'opacity-70'}><Shuffle size={18} /></button>
            <button type="button" onClick={prevTrack} aria-label="上一首">
              <SkipBack size={28} fill="currentColor" />
            </button>
            <button
              type="button"
              disabled={busyPlayback}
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
            <button type="button" aria-label="全屏循环模式" onClick={cycleRepeat} className={repeatMode === 'off' ? 'opacity-70' : 'text-rose-300'}>{repeatMode === 'one' ? <Repeat1 size={18} /> : <Repeat size={18} />}</button>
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

        {fullscreenPanel === 'queue' ? <section className="full-queue min-h-0 self-stretch overflow-y-auto py-4">
          <h2 className="mb-4 text-lg font-semibold">播放队列 · {tracks.length} 首</h2>
          {tracks.map((item, index) => <button type="button" key={`${item.id}-${index}`} onClick={() => selectTrack(index)} className={`flex w-full items-center gap-3 rounded-lg px-2 py-3 text-left hover:bg-white/10 ${index === currentIndex ? 'bg-white/15' : ''}`}><Music2 size={18}/><div className="min-w-0"><div className="truncate text-sm font-semibold">{item.title}</div><div className="truncate text-xs text-white/70">{item.artist}</div></div></button>)}
        </section> : <KaraokeLyricsView
          lyrics={lyrics}
          positionMs={positionMs}
          onSeek={seek}
          onAdjustOffset={(delta) => setLyrics({ ...lyrics, offsetMs: lyrics.offsetMs + delta })}
        />}

      </div>
    </div>
  );
}

import { useState } from 'react';
import {
  ChevronDown,
  Heart,
  ListMusic,
  MessageSquareQuote,
  Music2,
  Pause,
  PictureInPicture2,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Sparkles,
  Trash2,
  Volume2,
} from 'lucide-react';
import {
  getAlternateVersionsIpc,
  toggleDesktopLyricsIpc,
  toggleMiniPlayerIpc,
  type TrackDto,
} from '../../api/bridge';
import { DynamicMeshCanvas } from '../../design-system/DynamicMeshCanvas';
import { dtoToUiTrack, usePlayerStore } from '../../stores/usePlayerStore';
import { KaraokeLyricsView } from '../lyrics/KaraokeLyricsView';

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
    removeFromQueue,
    clearQueue,
    tracks,
    currentIndex,
    isPlaying,
    positionMs,
    volume,
    lyrics,
    likedTrackMap,
    reduceTransparency,
    setFullscreenOpen,
    togglePlayPause,
    toggleTrackLike,
    playTrackList,
    nextTrack,
    prevTrack,
    seek,
    setVolume,
    setLyrics,
    reportError,
  } = usePlayerStore();

  const [altVersions, setAltVersions] = useState<TrackDto[] | null>(null);
  const [loadingAlt, setLoadingAlt] = useState(false);

  const track = tracks[currentIndex];
  if (!fullscreenOpen || !track) return null;

  const isLiked = Boolean(likedTrackMap[track.id]);

  const handleLoadAlternates = async () => {
    if (!track.raw || track.providerId === 'local' || loadingAlt) return;
    setLoadingAlt(true);
    try {
      const list = await getAlternateVersionsIpc(track.providerId, track.raw.trackId);
      setAltVersions(list);
    } catch (err) {
      reportError(err);
    } finally {
      setLoadingAlt(false);
    }
  };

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

      {/* 原版 immersive-player.png 顶栏：左侧关闭+迷你窗+桌面歌词，右侧宽音量滑杆 */}
      <div className="relative z-10 flex h-[54px] shrink-0 items-center justify-between px-6 pt-2">
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setFullscreenOpen(false)}
            aria-label="关闭全屏播放器"
            className="flex items-center gap-1 rounded-full bg-white/15 px-3.5 py-1.5 text-xs font-medium backdrop-blur-md transition hover:bg-white/25"
          >
            <ChevronDown size={16} />
            收起播放器
          </button>
          <button
            type="button"
            aria-label="切换迷你播放器窗口"
            onClick={() => void toggleMiniPlayerIpc()}
            className="flex h-8 w-8 items-center justify-center rounded-full bg-white/15 backdrop-blur-md transition hover:bg-white/25"
          >
            <PictureInPicture2 size={15} />
          </button>
          <button
            type="button"
            aria-label="切换桌面悬浮歌词"
            onClick={() => void toggleDesktopLyricsIpc()}
            className="rounded-full bg-white/15 px-3 py-1.5 text-xs font-medium backdrop-blur-md transition hover:bg-white/25"
          >
            桌面歌词
          </button>
        </div>

        <div className="flex items-center gap-2.5 rounded-full bg-white/12 px-3.5 py-1.5 backdrop-blur-md">
          <Volume2 size={15} className="text-white/80" />
          <input
            type="range"
            min={0}
            max={1}
            step={0.01}
            value={volume}
            onChange={(e) => setVolume(Number(e.target.value))}
            aria-label="音量"
            className="h-1 w-28 cursor-pointer accent-white"
          />
        </div>
      </div>

      <div className="fullscreen-content relative z-10 mx-auto grid w-full max-w-[1160px] min-h-0 flex-1 items-center overflow-y-auto pb-14">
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
              <p className="truncate text-[15px] text-white/70">
                {track.artist} · {track.album}
              </p>
            </div>
            <div className="flex shrink-0 items-center gap-2">
              {track.providerId !== 'local' && (
                <>
                  <button
                    type="button"
                    aria-label={isLiked ? '取消喜欢当前歌曲' : '喜欢当前歌曲'}
                    onClick={() => void toggleTrackLike(track)}
                    className={`flex h-9 w-9 items-center justify-center rounded-full bg-white/15 transition hover:bg-white/25 ${
                      isLiked ? 'text-[#ff3b30]' : 'text-white'
                    }`}
                  >
                    <Heart size={16} fill={isLiked ? 'currentColor' : 'none'} />
                  </button>
                  <button
                    type="button"
                    aria-label="查找替代版本"
                    onClick={() => void handleLoadAlternates()}
                    className="flex h-9 w-9 items-center justify-center rounded-full bg-white/15 text-white transition hover:bg-white/25"
                  >
                    <Sparkles size={15} />
                  </button>
                </>
              )}
            </div>
          </div>

          {altVersions && (
            <div className="mt-3 rounded-xl bg-black/35 p-3 text-xs">
              <div className="mb-1.5 flex items-center justify-between text-white/80">
                <span>可选替代版本（明确标示具体版本，不冒充原唱）</span>
                <button type="button" onClick={() => setAltVersions(null)} className="text-white/60 hover:text-white">
                  关闭
                </button>
              </div>
              {altVersions.length === 0 ? (
                <div className="text-white/60">当前曲目暂无可用替代版本。</div>
              ) : (
                <div className="flex flex-col gap-1">
                  {altVersions.slice(0, 5).map((alt) => (
                    <button
                      key={alt.trackId}
                      type="button"
                      onClick={() => {
                        playTrackList([dtoToUiTrack(alt)], 0);
                        setAltVersions(null);
                      }}
                      className="flex items-center justify-between rounded-lg px-2 py-1 text-left hover:bg-white/10"
                    >
                      <span className="truncate">{alt.title} — {alt.artists.map((a) => a.name).join(', ')}</span>
                      <span className="ml-2 shrink-0 text-white/60">播放此版本</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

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
            <div className="tabular-nums mt-2 flex items-center justify-between text-[12px] text-white/70">
              <span>{formatTime(positionMs)}</span>
              <span className="rounded-md bg-white/15 px-2 py-0.5 text-[11px] font-medium tracking-wide text-white/90">
                {track.quality}
              </span>
              <span>-{formatTime(Math.max(0, track.durationMs - positionMs))}</span>
            </div>
          </div>

          <div className="mt-6 flex items-center justify-between px-4">
            <button type="button" aria-label="全屏随机播放" onClick={toggleShuffle} className={shuffle ? 'text-[#ff3b30]' : 'opacity-70'}>
              <Shuffle size={18} />
            </button>
            <button type="button" onClick={prevTrack} aria-label="上一首">
              <SkipBack size={28} fill="currentColor" />
            </button>
            <button
              type="button"
              onClick={togglePlayPause}
              aria-label={isPlaying ? '暂停' : '播放'}
              className="flex h-14 w-14 items-center justify-center rounded-full bg-white/20 backdrop-blur-md transition hover:bg-white/30 active:scale-95"
            >
              {isPlaying ? <Pause size={26} fill="currentColor" /> : <Play size={26} fill="currentColor" />}
            </button>
            <button type="button" onClick={nextTrack} aria-label="下一首">
              <SkipForward size={28} fill="currentColor" />
            </button>
            <button type="button" aria-label="全屏循环模式" onClick={cycleRepeat} className={repeatMode === 'off' ? 'opacity-70' : 'text-[#ff3b30]'}>
              {repeatMode === 'one' ? <Repeat1 size={18} /> : <Repeat size={18} />}
            </button>
          </div>
        </div>

        {fullscreenPanel === 'queue' ? (
          <section className="full-queue flex min-h-0 flex-col self-stretch overflow-y-auto py-4">
            <div className="mb-3 flex items-center justify-between">
              <div>
                <h2 className="text-lg font-semibold">继续播放</h2>
                <div className="text-xs text-white/60">共 {tracks.length} 首曲目</div>
              </div>
              {tracks.length > 0 && (
                <button
                  type="button"
                  onClick={clearQueue}
                  className="rounded-full px-3 py-1 text-xs font-semibold text-[#ff453a] hover:bg-white/10"
                >
                  清除
                </button>
              )}
            </div>
            <div className="flex flex-col divide-y divide-white/10">
              {tracks.map((item, index) => (
                <div
                  key={`${item.id}-${index}`}
                  className={`group flex w-full items-center gap-2 rounded-lg px-2 py-2.5 hover:bg-white/10 ${
                    index === currentIndex ? 'bg-white/15' : ''
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => selectTrack(index)}
                    className="flex min-w-0 flex-1 items-center gap-3 text-left"
                  >
                    <div className="flex h-[34px] w-[34px] shrink-0 items-center justify-center overflow-hidden rounded-md bg-white/10">
                      {item.artworkUri ? <img src={item.artworkUri} alt="" className="h-full w-full object-cover" /> : <Music2 size={15} />}
                    </div>
                    <div className="min-w-0">
                      <div className={`truncate text-sm font-semibold ${index === currentIndex ? 'text-[#ff453a]' : ''}`}>{item.title}</div>
                      <div className="truncate text-xs text-white/70">{item.artist}</div>
                    </div>
                  </button>
                  <button
                    type="button"
                    aria-label="移出队列"
                    onClick={() => removeFromQueue(index)}
                    className="p-1.5 text-white/50 opacity-0 hover:text-[#ff453a] group-hover:opacity-100"
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
              ))}
            </div>
          </section>
        ) : (
          <KaraokeLyricsView
            lyrics={lyrics}
            positionMs={positionMs}
            onSeek={seek}
            onAdjustOffset={(delta) => setLyrics({ ...lyrics, offsetMs: lyrics.offsetMs + delta })}
          />
        )}
      </div>

      {/* 原版 immersive-player.png / queue.png 右下角双段切换胶囊（选中项浅白底深色字） */}
      <div className="fixed right-6 bottom-5 z-20 inline-flex items-center gap-1 rounded-full bg-white/15 p-1 backdrop-blur-md">
        <button
          type="button"
          aria-label="查看歌词"
          onClick={() => setFullscreenOpen(true, 'lyrics')}
          className={`flex h-8 w-10 items-center justify-center rounded-full transition ${
            fullscreenPanel === 'lyrics' ? 'bg-white text-[#1c1c1e]' : 'text-white/80 hover:text-white'
          }`}
        >
          <MessageSquareQuote size={16} />
        </button>
        <button
          type="button"
          aria-label="查看队列"
          onClick={() => setFullscreenOpen(true, 'queue')}
          className={`flex h-8 w-10 items-center justify-center rounded-full transition ${
            fullscreenPanel === 'queue' ? 'bg-white text-[#1c1c1e]' : 'text-white/80 hover:text-white'
          }`}
        >
          <ListMusic size={16} />
        </button>
      </div>
    </div>
  );
}

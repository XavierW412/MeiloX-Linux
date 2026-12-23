import { useEffect, useState } from 'react';
import {
  Check,
  ChevronDown,
  Clock,
  Heart,
  Languages,
  ListMusic,
  MessageSquareQuote,
  Minus,
  Music2,
  Pause,
  PictureInPicture2,
  Play,
  Plus,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Sparkles,
  Subtitles,
  Trash2,
  Type,
  Volume2,
} from 'lucide-react';
import {
  getAlternateVersionsIpc,
  getTrackQualitiesIpc,
  toggleDesktopLyricsIpc,
  toggleMiniPlayerIpc,
  type TrackDto,
} from '../../api/bridge';
import { LiquidSlider } from '../../design-system/Controls';
import { type CoverPalette, useCoverPalette } from '../../design-system/coverPalette';
import { DynamicMeshCanvas } from '../../design-system/DynamicMeshCanvas';
import {
  dtoToUiTrack,
  formatQualityLabel,
  usePlayerStore,
} from '../../stores/usePlayerStore';
import { KaraokeLyricsView } from '../lyrics/KaraokeLyricsView';

const DEFAULT_MESH_PALETTE: CoverPalette = ['#31394d', '#5d4a3a', '#1d2230', '#2b2434'];

const FALLBACK_QUALITIES = ['standard', 'higher', 'exhigh', 'lossless'];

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
    isLoading,
    positionMs,
    volume,
    lyrics,
    likedTrackMap,
    preferredQuality,
    reduceTransparency,
    setFullscreenOpen,
    togglePlayPause,
    toggleTrackLike,
    switchTrackQuality,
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
  const [showTranslation, setShowTranslation] = useState(true);
  // 罗马音默认关闭，避免韩/日语歌词默认挤成三行；点右下“音”可随时开关。
  const [showRomanization, setShowRomanization] = useState(false);
  const [offsetOpen, setOffsetOpen] = useState(false);
  const [qualityMenuOpen, setQualityMenuOpen] = useState(false);
  const [availableQualities, setAvailableQualities] = useState<string[]>(FALLBACK_QUALITIES);
  const [loadingQualities, setLoadingQualities] = useState(false);
  const [scrubPreviewMs, setScrubPreviewMs] = useState<number | null>(null);

  const track = tracks[currentIndex];
  const meshPalette = useCoverPalette(
    track?.artworkUri,
    track?.palette ?? DEFAULT_MESH_PALETTE,
  );

  // 切歌时自动收起音质/替代版本弹窗并重置候选音质。
  const activeTrackId = track?.raw?.trackId;
  const activeProviderId = track?.providerId;
  useEffect(() => {
    setQualityMenuOpen(false);
    setAltVersions(null);
    setScrubPreviewMs(null);
    setAvailableQualities(FALLBACK_QUALITIES);
  }, [activeTrackId]);

  if (!fullscreenOpen || !track) return null;

  const isLiked = Boolean(likedTrackMap[track.id]);
  const displayPosMs = scrubPreviewMs ?? positionMs;
  const durationMs = Math.max(1, track.durationMs);

  const handleOpenQualityMenu = async () => {
    const nextOpen = !qualityMenuOpen;
    setQualityMenuOpen(nextOpen);
    if (!nextOpen || !activeTrackId || !activeProviderId || activeProviderId === 'local') return;
    setLoadingQualities(true);
    try {
      const list = await getTrackQualitiesIpc(activeProviderId, activeTrackId);
      if (list.length > 0) setAvailableQualities(list);
    } catch {
      // 保留标准可选档位
    } finally {
      setLoadingQualities(false);
    }
  };

  const handleSelectQuality = (q: string | null) => {
    setQualityMenuOpen(false);
    switchTrackQuality(q);
  };

  const handleLoadAlternates = async () => {
    if (!track.raw || track.providerId === 'local' || loadingAlt) return;
    if (altVersions !== null) {
      setAltVersions(null);
      return;
    }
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
        colors={meshPalette}
        artworkUri={track.artworkUri}
        paused={!isPlaying}
        reducedTransparency={reduceTransparency}
      />

      {/* 顶栏：左侧单条液态玻璃工具胶囊（收起 / 迷你窗 / 桌面歌词），右侧音量胶囊 */}
      <div className="relative z-20 flex h-[58px] shrink-0 items-center justify-between px-6 pt-2">
        <div className="liquid-hud-pill inline-flex items-center gap-0.5 rounded-full p-1">
          <button
            type="button"
            onClick={() => setFullscreenOpen(false)}
            aria-label="关闭全屏播放器"
            className="flex h-8 items-center gap-1 rounded-full px-3 text-[12.5px] font-medium text-white/90 transition hover:bg-white/16"
          >
            <ChevronDown size={15} />
            收起
          </button>
          <span className="h-4 w-[1px] bg-white/15" aria-hidden="true" />
          <button
            type="button"
            aria-label="切换迷你播放器窗口"
            title="迷你播放器"
            onClick={() => void toggleMiniPlayerIpc()}
            className="flex h-8 w-8 items-center justify-center rounded-full text-white/85 transition hover:bg-white/16"
          >
            <PictureInPicture2 size={15} />
          </button>
          <button
            type="button"
            aria-label="切换桌面悬浮歌词"
            title="桌面悬浮歌词"
            onClick={() => void toggleDesktopLyricsIpc()}
            className="flex h-8 items-center gap-1.5 rounded-full px-3 text-[12.5px] font-medium text-white/85 transition hover:bg-white/16"
          >
            <Subtitles size={14} />
            桌面歌词
          </button>
        </div>

        <div className="liquid-hud-pill flex h-10 items-center gap-2.5 rounded-full px-3.5">
          <Volume2 size={15} className="text-white/85" />
          <LiquidSlider
            ariaLabel="音量"
            min={0}
            max={1}
            step={0.01}
            value={volume}
            onChange={setVolume}
            tone="light"
            className="w-28"
          />
        </div>
      </div>

      {/* 主分栏：左播放列 + 右歌词/队列列 */}
      <div className="fullscreen-content relative z-10 mx-auto grid w-full max-w-[1220px] min-h-0 flex-1 items-center overflow-hidden pb-16">
        <div className="full-track mx-auto flex w-full min-w-0 flex-col">
          {track.artworkUri ? (
            <img
              src={track.artworkUri}
              alt={track.title}
              className={`spring-smooth aspect-square w-full rounded-[22px] object-cover shadow-[0_30px_70px_rgba(0,0,0,0.52)] ring-1 ring-white/15 ${
                isPlaying ? 'scale-100' : 'scale-[0.94]'
              }`}
            />
          ) : (
            <div
              className={`spring-smooth aspect-square w-full rounded-[22px] shadow-[0_30px_70px_rgba(0,0,0,0.52)] ring-1 ring-white/15 ${
                isPlaying ? 'scale-100' : 'scale-[0.94]'
              }`}
              style={{
                background: `linear-gradient(145deg, ${meshPalette[0]}, ${meshPalette[1]}, ${meshPalette[2]})`,
              }}
            />
          )}

          <div className="mt-7 flex items-center justify-between gap-4">
            <div className="min-w-0">
              <h2 className="truncate text-[22px] font-bold tracking-tight">{track.title}</h2>
              <p className="mt-0.5 truncate text-[15px] text-white/68">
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
                    className={`liquid-hud-pill flex h-9 w-9 items-center justify-center rounded-full transition hover:scale-105 ${
                      isLiked ? 'text-[#ff3b30]' : 'text-white/90'
                    }`}
                  >
                    <Heart size={16} fill={isLiked ? 'currentColor' : 'none'} />
                  </button>
                  <button
                    type="button"
                    aria-label="查找替代版本"
                    title="查找替代版本"
                    onClick={() => void handleLoadAlternates()}
                    className="liquid-hud-pill flex h-9 w-9 items-center justify-center rounded-full text-white/85 transition hover:scale-105"
                  >
                    <Sparkles size={15} />
                  </button>
                </>
              )}
            </div>
          </div>

          {altVersions && (
            <div className="liquid-hud-popover mt-3 rounded-2xl p-3 text-xs">
              <div className="mb-1.5 flex items-center justify-between text-white/85">
                <span>可选替代版本</span>
                <button
                  type="button"
                  onClick={() => setAltVersions(null)}
                  className="text-white/60 hover:text-white"
                >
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
                      className="flex items-center justify-between rounded-lg px-2 py-1.5 text-left hover:bg-white/12"
                    >
                      <span className="truncate">
                        {alt.title} — {alt.artists.map((a) => a.name).join(', ')}
                      </span>
                      <span className="ml-2 shrink-0 text-white/65">播放</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {/* 进度条 + 可交互音质切换胶囊 */}
          <div className="mt-5">
            <LiquidSlider
              ariaLabel="播放进度"
              min={0}
              max={durationMs}
              step={250}
              value={Math.min(positionMs, durationMs)}
              commitOnRelease
              onPreviewChange={setScrubPreviewMs}
              onChange={seek}
              tone="light"
              className="w-full"
            />
            <div className="tabular-nums relative mt-2 flex items-center justify-between text-[12px] text-white/72">
              <span>{formatTime(displayPosMs)}</span>

              <div className="relative">
                <button
                  type="button"
                  aria-label="切换播放音质"
                  aria-expanded={qualityMenuOpen}
                  onClick={() => void handleOpenQualityMenu()}
                  className="liquid-hud-pill inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-semibold tracking-wide text-white/95 transition hover:bg-white/22"
                >
                  <span>{isLoading ? '缓冲中…' : track.quality}</span>
                  <ChevronDown size={11} className="opacity-75" />
                </button>

                {qualityMenuOpen && (
                  <div
                    role="menu"
                    aria-label="可选音质列表"
                    className="liquid-hud-popover absolute bottom-8 left-1/2 z-30 min-w-[164px] -translate-x-1/2 rounded-2xl p-1.5 text-left text-[12.5px]"
                  >
                    <div className="px-2.5 py-1 text-[11px] font-medium text-white/55">
                      {loadingQualities ? '正在查询可用音质…' : '切换当前曲目音质'}
                    </div>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => handleSelectQuality(null)}
                      className="flex w-full items-center justify-between rounded-xl px-2.5 py-1.5 hover:bg-white/14"
                    >
                      <span>自动（极高优先）</span>
                      {preferredQuality === null && <Check size={13} className="text-[#ff453a]" />}
                    </button>
                    {availableQualities.map((q) => (
                      <button
                        key={q}
                        type="button"
                        role="menuitem"
                        onClick={() => handleSelectQuality(q)}
                        className="flex w-full items-center justify-between rounded-xl px-2.5 py-1.5 hover:bg-white/14"
                      >
                        <span>{formatQualityLabel(q)}</span>
                        {preferredQuality === q && <Check size={13} className="text-[#ff453a]" />}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <span>-{formatTime(Math.max(0, track.durationMs - displayPosMs))}</span>
            </div>
          </div>

          <div className="mt-6 flex items-center justify-between px-4">
            <button
              type="button"
              aria-label="全屏随机播放"
              onClick={toggleShuffle}
              className={`rounded-full p-2 transition hover:bg-white/10 ${
                shuffle ? 'text-[#ff453a]' : 'text-white/75'
              }`}
            >
              <Shuffle size={18} />
            </button>
            <button
              type="button"
              onClick={prevTrack}
              aria-label="上一首"
              className="rounded-full p-2 text-white/95 transition hover:bg-white/10 active:scale-92"
            >
              <SkipBack size={28} fill="currentColor" />
            </button>
            <button
              type="button"
              onClick={togglePlayPause}
              aria-label={isPlaying ? '暂停' : '播放'}
              className="liquid-hud-pill flex h-14 w-14 items-center justify-center rounded-full text-white transition hover:scale-105 active:scale-95"
            >
              {isPlaying ? (
                <Pause size={26} fill="currentColor" />
              ) : (
                <Play size={26} fill="currentColor" className="translate-x-0.5" />
              )}
            </button>
            <button
              type="button"
              onClick={nextTrack}
              aria-label="下一首"
              className="rounded-full p-2 text-white/95 transition hover:bg-white/10 active:scale-92"
            >
              <SkipForward size={28} fill="currentColor" />
            </button>
            <button
              type="button"
              aria-label="全屏循环模式"
              onClick={cycleRepeat}
              className={`rounded-full p-2 transition hover:bg-white/10 ${
                repeatMode === 'off' ? 'text-white/75' : 'text-[#ff453a]'
              }`}
            >
              {repeatMode === 'one' ? <Repeat1 size={18} /> : <Repeat size={18} />}
            </button>
          </div>
        </div>

        {fullscreenPanel === 'queue' ? (
          <section className="full-queue flex h-full min-h-0 flex-col self-stretch overflow-hidden py-4 pl-4">
            <div className="mb-3 flex shrink-0 items-center justify-between pr-2">
              <div>
                <h2 className="text-lg font-semibold">继续播放</h2>
                <div className="text-xs text-white/60">共 {tracks.length} 首曲目</div>
              </div>
              {tracks.length > 0 && (
                <button
                  type="button"
                  onClick={clearQueue}
                  className="rounded-full px-3 py-1 text-xs font-semibold text-[#ff453a] hover:bg-white/12"
                >
                  清除
                </button>
              )}
            </div>
            <div className="no-scrollbar flex min-h-0 flex-1 flex-col divide-y divide-white/10 overflow-y-auto pr-2 pb-16">
              {tracks.map((item, index) => (
                <div
                  key={`${item.id}-${index}`}
                  className={`group flex w-full items-center gap-2 rounded-xl px-2.5 py-2.5 hover:bg-white/10 ${
                    index === currentIndex ? 'bg-white/15' : ''
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => selectTrack(index)}
                    className="flex min-w-0 flex-1 items-center gap-3 text-left"
                  >
                    <div className="flex h-[36px] w-[36px] shrink-0 items-center justify-center overflow-hidden rounded-lg bg-white/10">
                      {item.artworkUri ? (
                        <img src={item.artworkUri} alt="" className="h-full w-full object-cover" />
                      ) : (
                        <Music2 size={15} />
                      )}
                    </div>
                    <div className="min-w-0">
                      <div
                        className={`truncate text-sm font-semibold ${
                          index === currentIndex ? 'text-[#ff453a]' : ''
                        }`}
                      >
                        {item.title}
                      </div>
                      <div className="truncate text-xs text-white/68">{item.artist}</div>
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
            positionMs={displayPosMs}
            showTranslation={showTranslation}
            showRomanization={showRomanization}
            onSeek={seek}
          />
        )}
      </div>

      {/* 右下角唯一统一液态玻璃控制坞：绝不重叠，所有功能清晰排布 */}
      <div className="fixed right-6 bottom-5 z-20 flex flex-col items-end gap-2">
        {offsetOpen && fullscreenPanel === 'lyrics' && (
          <div className="liquid-hud-popover flex items-center gap-1.5 rounded-full px-3 py-1.5 text-[12px]">
            <span className="text-white/65">歌词偏移</span>
            <button
              type="button"
              aria-label="歌词提前 100ms"
              onClick={() => setLyrics({ ...lyrics, offsetMs: lyrics.offsetMs - 100 })}
              className="flex h-6 w-6 items-center justify-center rounded-full bg-white/12 hover:bg-white/24"
            >
              <Minus size={12} />
            </button>
            <span className="tabular-nums min-w-[54px] text-center font-medium">
              {lyrics.offsetMs >= 0 ? `+${lyrics.offsetMs}` : lyrics.offsetMs}ms
            </span>
            <button
              type="button"
              aria-label="歌词延后 100ms"
              onClick={() => setLyrics({ ...lyrics, offsetMs: lyrics.offsetMs + 100 })}
              className="flex h-6 w-6 items-center justify-center rounded-full bg-white/12 hover:bg-white/24"
            >
              <Plus size={12} />
            </button>
            {lyrics.offsetMs !== 0 && (
              <button
                type="button"
                onClick={() => setLyrics({ ...lyrics, offsetMs: 0 })}
                className="ml-1 rounded-full bg-white/10 px-2 py-0.5 text-[11px] text-white/80 hover:bg-white/20"
              >
                重置
              </button>
            )}
          </div>
        )}

        <div className="liquid-hud-pill flex items-center gap-1 rounded-full p-1">
          {fullscreenPanel === 'lyrics' && (
            <>
              <button
                type="button"
                onClick={() => setShowTranslation((v) => !v)}
                aria-label="切换翻译歌词"
                aria-pressed={showTranslation}
                title="显示/隐藏翻译"
                className={`flex h-8 items-center gap-1 rounded-full px-2.5 text-[12px] font-medium transition ${
                  showTranslation
                    ? 'bg-white/24 text-white'
                    : 'text-white/65 hover:bg-white/12 hover:text-white'
                }`}
              >
                <Languages size={14} />
                译
              </button>
              <button
                type="button"
                onClick={() => setShowRomanization((v) => !v)}
                aria-label="切换音译罗马音"
                aria-pressed={showRomanization}
                title="显示/隐藏罗马音"
                className={`flex h-8 items-center gap-1 rounded-full px-2.5 text-[12px] font-medium transition ${
                  showRomanization
                    ? 'bg-white/24 text-white'
                    : 'text-white/65 hover:bg-white/12 hover:text-white'
                }`}
              >
                <Type size={14} />
                音
              </button>
              <button
                type="button"
                onClick={() => setOffsetOpen((v) => !v)}
                aria-label="调整歌词时间偏移"
                aria-expanded={offsetOpen}
                title="调整歌词偏移"
                className={`flex h-8 items-center gap-1 rounded-full px-2.5 text-[12px] font-medium transition ${
                  offsetOpen || lyrics.offsetMs !== 0
                    ? 'bg-white/24 text-white'
                    : 'text-white/65 hover:bg-white/12 hover:text-white'
                }`}
              >
                <Clock size={13} />
                {lyrics.offsetMs !== 0 ? `${lyrics.offsetMs > 0 ? '+' : ''}${lyrics.offsetMs}ms` : '偏移'}
              </button>
              <span className="mx-0.5 h-4 w-[1px] bg-white/18" aria-hidden="true" />
            </>
          )}

          <button
            type="button"
            aria-label="查看歌词"
            onClick={() => setFullscreenOpen(true, 'lyrics')}
            className={`flex h-8 w-10 items-center justify-center rounded-full transition ${
              fullscreenPanel === 'lyrics'
                ? 'bg-white text-[#1c1c1e] shadow-sm'
                : 'text-white/80 hover:bg-white/12 hover:text-white'
            }`}
          >
            <MessageSquareQuote size={16} />
          </button>
          <button
            type="button"
            aria-label="查看队列"
            onClick={() => {
              setOffsetOpen(false);
              setFullscreenOpen(true, 'queue');
            }}
            className={`flex h-8 w-10 items-center justify-center rounded-full transition ${
              fullscreenPanel === 'queue'
                ? 'bg-white text-[#1c1c1e] shadow-sm'
                : 'text-white/80 hover:bg-white/12 hover:text-white'
            }`}
          >
            <ListMusic size={16} />
          </button>
        </div>
      </div>
    </div>
  );
}

import { useEffect, useState } from 'react';
import { Moon, Play, Plug, Search, Sliders, Sparkles, Sun } from 'lucide-react';
import { searchSourceIpc } from './api/bridge';
import { LocalMusicView } from './features/local/LocalMusicView';
import { GlassSidebar } from './features/navigation/GlassSidebar';
import { FullscreenPlayer } from './features/player/FullscreenPlayer';
import { MiniPlayerCapsule } from './features/player/MiniPlayerCapsule';
import { SourcesMarketplaceView } from './features/sources/SourcesMarketplaceView';
import { dtoToUiTrack, type UiTrack, usePlayerStore } from './stores/usePlayerStore';

const EQ_LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];

export function App() {
  const {
    route,
    darkMode,
    reduceTransparency,
    activeSource,
    searchQuery,
    platformSummary,
    installedSources,
    tracks,
    currentIndex,
    equalizer,
    hydrateFromCore,
    toggleDarkMode,
    toggleReduceTransparency,
    setActiveSource,
    playTrackList,
    selectTrack,
    setFullscreenOpen,
    setEqualizer,
    togglePlayPause,
    nextTrack,
    prevTrack,
  } = usePlayerStore();

  const [searchResults, setSearchResults] = useState<UiTrack[]>([]);
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    const trimmed = searchQuery.trim();
    if (!trimmed) {
      setSearchResults([]);
      return;
    }
    const timer = setTimeout(() => {
      setSearching(true);
      void searchSourceIpc(activeSource, trimmed)
        .then((dtos) => setSearchResults(dtos.map(dtoToUiTrack)))
        .finally(() => setSearching(false));
    }, 260);
    return () => clearTimeout(timer);
  }, [searchQuery, activeSource]);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void hydrateFromCore().then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, [hydrateFromCore]);

  useEffect(() => {
    document.documentElement.classList.toggle('dark', darkMode);
    document.documentElement.classList.toggle('reduce-transparency', reduceTransparency);
  }, [darkMode, reduceTransparency]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.code === 'Space') {
        e.preventDefault();
        togglePlayPause();
      } else if (e.ctrlKey && e.code === 'ArrowRight') {
        e.preventDefault();
        nextTrack();
      } else if (e.ctrlKey && e.code === 'ArrowLeft') {
        e.preventDefault();
        prevTrack();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [togglePlayPause, nextTrack, prevTrack]);

  return (
    <div className="relative flex h-full w-full overflow-hidden bg-[var(--mx-bg)] text-[var(--mx-text)]">
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -top-24 -left-24 h-[420px] w-[420px] rounded-full opacity-35 blur-[96px]"
        style={{ background: 'radial-gradient(circle, #ff5e7e, transparent 70%)' }}
      />

      <GlassSidebar />

      <main className="relative flex flex-1 flex-col overflow-y-auto px-8 pt-6 pb-28">
        <header className="mb-7 flex items-center justify-between">
          <div>
            <h1 className="text-[28px] font-bold tracking-tight">
              {route === 'home' && '首页'}
              {route === 'discover' && '发现'}
              {route === 'library' && '媒体库'}
              {route === 'sources' && '音源插件市场'}
              {route === 'settings' && '设置'}
              {route === 'local' && '本地音乐'}
              {route === 'songs' && '歌曲'}
              {route === 'playlists' && '歌单'}
              {route === 'albums' && '专辑'}
              {route === 'downloads' && '离线下载'}
            </h1>
            <p className="text-[13px] text-[var(--mx-text-muted)]">
              MeiloX-Linux · {platformSummary}
            </p>
          </div>

          <div className="glass-capsule flex items-center gap-2 rounded-full px-3 py-1.5 text-[13px]">
            <Plug size={14} className="text-[var(--mx-accent)]" />
            <select
              aria-label="当前浏览音源"
              value={activeSource}
              onChange={(e) => setActiveSource(e.target.value)}
              className="bg-transparent font-medium outline-none"
            >
              <option value="local">本地曲库 (Built-in)</option>
              {installedSources
                .filter((s) => s.enabled)
                .map((s) => (
                  <option key={s.packageId} value={s.providerId}>
                    {s.name} (.meisource)
                  </option>
                ))}
            </select>
            <button
              type="button"
              onClick={toggleDarkMode}
              aria-label="切换深浅色主题"
              className="rounded-full p-1.5 transition hover:bg-[var(--mx-pill-hover)]"
            >
              {darkMode ? <Sun size={15} /> : <Moon size={15} />}
            </button>
          </div>
        </header>

        {searchQuery.trim() ? (
          <section className="glass-surface overflow-hidden rounded-[20px]">
            <div className="flex items-center gap-2 border-b border-black/5 px-5 py-3.5 text-[14px] font-semibold dark:border-white/10">
              <Search size={15} className="text-[var(--mx-accent)]" />
              搜索 “{searchQuery.trim()}” · 音源：{activeSource}
              {searching && <span className="text-[12px] opacity-60">（查询中…）</span>}
            </div>
            {searchResults.length === 0 ? (
              <div className="px-5 py-10 text-center text-[13.5px] text-[var(--mx-text-muted)]">
                {searching ? '正在通过 QuickJS 沙箱检索音源…' : '未找到匹配曲目，可切换右上角音源或在插件市场安装在线源。'}
              </div>
            ) : (
              searchResults.map((track, idx) => (
                <button
                  key={track.id}
                  type="button"
                  onClick={() => playTrackList(searchResults, idx)}
                  className="flex w-full items-center justify-between px-5 py-3 text-left transition hover:bg-[var(--mx-pill-hover)]"
                >
                  <div className="min-w-0">
                    <div className="truncate text-[14px] font-semibold">{track.title}</div>
                    <div className="truncate text-[12px] text-[var(--mx-text-muted)]">
                      {track.artist} · {track.album}
                    </div>
                  </div>
                  <span className="rounded-full bg-[var(--mx-pill-hover)] px-2.5 py-0.5 text-[11px]">
                    {track.providerId}
                  </span>
                </button>
              ))
            )}
          </section>
        ) : route === 'sources' ? (
          <SourcesMarketplaceView />
        ) : route === 'local' ? (
          <LocalMusicView />
        ) : route === 'settings' ? (
          <div className="flex max-w-[740px] flex-col gap-5">
            <section className="glass-surface rounded-[20px] p-5">
              <h2 className="mb-4 text-[16px] font-semibold">外观与性能偏好</h2>
              <div className="flex flex-col gap-4 text-[14px]">
                <label className="flex items-center justify-between">
                  <div>
                    <div className="font-medium">深色模式</div>
                    <div className="text-[12px] text-[var(--mx-text-muted)]">
                      适配夜间沉浸听歌体验
                    </div>
                  </div>
                  <input type="checkbox" checked={darkMode} onChange={toggleDarkMode} />
                </label>
                <label className="flex items-center justify-between">
                  <div>
                    <div className="font-medium">减弱透明度（低功耗模式）</div>
                    <div className="text-[12px] text-[var(--mx-text-muted)]">
                      关闭毛玻璃模糊与 WebGL2 流体背景，进一步降低 GPU 占用
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={reduceTransparency}
                    onChange={toggleReduceTransparency}
                  />
                </label>
              </div>
            </section>

            <section className="glass-surface rounded-[20px] p-5">
              <div className="mb-4 flex items-center justify-between">
                <div className="flex items-center gap-2 text-[16px] font-semibold">
                  <Sliders size={16} className="text-[var(--mx-accent)]" />
                  10 段参量均衡器 (Rust Biquad DSP)
                </div>
                <label className="flex items-center gap-2 text-[13px]">
                  <span>启用</span>
                  <input
                    type="checkbox"
                    checked={equalizer.enabled}
                    onChange={(e) => setEqualizer({ ...equalizer, enabled: e.target.checked })}
                  />
                </label>
              </div>
              <div className="grid grid-cols-5 gap-3 sm:grid-cols-10">
                {EQ_LABELS.map((freq, idx) => (
                  <div key={freq} className="flex flex-col items-center gap-1.5 text-[11px]">
                    <span className="text-[var(--mx-text-muted)]">
                      {equalizer.gainsDb[idx] > 0 ? `+${equalizer.gainsDb[idx]}` : equalizer.gainsDb[idx]}dB
                    </span>
                    <input
                      type="range"
                      min={-12}
                      max={12}
                      step={1}
                      value={equalizer.gainsDb[idx]}
                      aria-label={`${freq}Hz 增益`}
                      onChange={(e) => {
                        const next = [...equalizer.gainsDb];
                        next[idx] = Number(e.target.value);
                        setEqualizer({ ...equalizer, gainsDb: next });
                      }}
                      className="h-24 w-4 cursor-pointer [writing-mode:vertical-lr] [direction:rtl] accent-[var(--mx-accent)]"
                    />
                    <span className="font-medium">{freq}</span>
                  </div>
                ))}
              </div>
            </section>
          </div>
        ) : (
          <>
            <section className="mb-8 grid grid-cols-1 gap-4 md:grid-cols-3">
              {[
                {
                  title: '每日推荐',
                  sub: '今日限定好歌推荐',
                  grad: 'linear-gradient(135deg, #4b6cb7, #182848)',
                },
                {
                  title: '心动模式',
                  sub: '红心歌曲和相似推荐',
                  grad: 'linear-gradient(135deg, #fa2d48, #8f2d56)',
                },
                {
                  title: '多音源插件市场',
                  sub: '兼容 MeiloX .meisource API 1/2',
                  grad: 'linear-gradient(135deg, #2b5876, #4e4376)',
                },
              ].map((card) => (
                <button
                  key={card.title}
                  type="button"
                  onClick={() => setFullscreenOpen(true)}
                  className="spring-smooth relative flex h-[156px] flex-col justify-end overflow-hidden rounded-[20px] p-5 text-left text-white shadow-md hover:scale-[1.01]"
                  style={{ background: card.grad }}
                >
                  <Sparkles size={16} className="mb-1.5 opacity-80" />
                  <div className="text-[18px] font-bold">{card.title}</div>
                  <div className="text-[12.5px] text-white/80">{card.sub}</div>
                </button>
              ))}
            </section>

            <section>
              <h2 className="mb-3.5 text-[18px] font-bold">当前播放队列</h2>
              <div className="glass-surface overflow-hidden rounded-[20px]">
                {tracks.map((track, idx) => {
                  const active = idx === currentIndex;
                  return (
                    <button
                      key={track.id}
                      type="button"
                      onClick={() => selectTrack(idx)}
                      className={`flex w-full items-center justify-between px-4 py-3 text-left transition hover:bg-[var(--mx-pill-hover)] ${
                        active ? 'bg-[var(--mx-pill-active)]' : ''
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-3.5">
                        {track.artworkUri ? (
                          <img
                            src={track.artworkUri}
                            alt={track.title}
                            className="h-11 w-11 shrink-0 rounded-xl object-cover shadow-sm"
                          />
                        ) : (
                          <div
                            className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl text-white shadow-sm"
                            style={{
                              background: `linear-gradient(135deg, ${track.palette[0]}, ${track.palette[1]})`,
                            }}
                          >
                            <Play size={16} fill="currentColor" />
                          </div>
                        )}
                        <div className="min-w-0">
                          <div className="truncate text-[14px] font-semibold">{track.title}</div>
                          <div className="truncate text-[12.5px] text-[var(--mx-text-muted)]">
                            {track.artist} · {track.album}
                          </div>
                        </div>
                      </div>
                      <span className="shrink-0 rounded-full bg-[var(--mx-pill-hover)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--mx-text-muted)]">
                        {track.quality}
                      </span>
                    </button>
                  );
                })}
              </div>
            </section>
          </>
        )}
      </main>

      <MiniPlayerCapsule />
      <FullscreenPlayer />
    </div>
  );
}

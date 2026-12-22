import { useEffect } from 'react';
import { Moon, Play, Plug, Sparkles, Sun } from 'lucide-react';
import { GlassSidebar } from './features/navigation/GlassSidebar';
import { FullscreenPlayer } from './features/player/FullscreenPlayer';
import { MiniPlayerCapsule } from './features/player/MiniPlayerCapsule';
import { usePlayerStore } from './stores/usePlayerStore';

export function App() {
  const {
    route,
    darkMode,
    reduceTransparency,
    activeSource,
    tracks,
    currentIndex,
    toggleDarkMode,
    toggleReduceTransparency,
    setActiveSource,
    selectTrack,
    setFullscreenOpen,
  } = usePlayerStore();

  useEffect(() => {
    document.documentElement.classList.toggle('dark', darkMode);
    document.documentElement.classList.toggle('reduce-transparency', reduceTransparency);
  }, [darkMode, reduceTransparency]);

  return (
    <div className="relative flex h-full w-full overflow-hidden bg-[var(--mx-bg)] text-[var(--mx-text)]">
      {/* Ambient soft background glow behind the translucent sidebar */}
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
              MeiloX-Linux · Rust Headless Core + Apple Music Liquid Glass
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
              <option value="netease">网易云音乐 (.meisource)</option>
              <option value="qqmusic">QQ 音乐 (.meisource)</option>
              <option value="kugou">酷狗概念版 (.meisource)</option>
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

        {route === 'settings' ? (
          <section className="glass-surface max-w-[680px] rounded-[20px] p-5">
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
              <h2 className="mb-3.5 text-[18px] font-bold">快速试听队列</h2>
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
                        <div
                          className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl text-white shadow-sm"
                          style={{
                            background: `linear-gradient(135deg, ${track.palette[0]}, ${track.palette[1]})`,
                          }}
                        >
                          <Play size={16} fill="currentColor" />
                        </div>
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

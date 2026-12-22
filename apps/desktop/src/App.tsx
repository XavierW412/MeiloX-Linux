import { useEffect, useState } from 'react';
import {
  ChevronLeft,
  FolderOpen,
  Moon,
  Music2,
  Play,
  Plug,
  Search,
  Sliders,
  Sun,
} from 'lucide-react';
import {
  chooseMusicPathIpc,
  commitStagedSourceIpc,
  ensureOfficialSourceIpc,
  type EnsureSourceOutcomeDto,
  previewMeisourceFileIpc,
  searchSourceIpc,
  type SourceInstallPreviewDto,
  toggleSourceEnabledIpc,
} from './api/bridge';
import { AccountModal } from './features/account/AccountModal';
import { LoginModal } from './features/account/LoginModal';
import { LikedSongsView } from './features/library/LikedSongsView';
import { PlaylistDetailView } from './features/library/PlaylistDetailView';
import { PlaylistsView } from './features/library/PlaylistsView';
import { LocalMusicView } from './features/local/LocalMusicView';
import { GlassSidebar } from './features/navigation/GlassSidebar';
import { FullscreenPlayer } from './features/player/FullscreenPlayer';
import { MiniPlayerCapsule } from './features/player/MiniPlayerCapsule';
import { PlayerSidePanel } from './features/player/PlayerSidePanel';
import { SourceApprovalCard } from './features/sources/SourceApprovalCard';
import { SourcesMarketplaceView } from './features/sources/SourcesMarketplaceView';
import { dtoToUiTrack, type UiTrack, usePlayerStore } from './stores/usePlayerStore';

const EQ_LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];

const ROUTE_TITLES: Record<string, string> = {
  search: '搜索',
  home: '主页',
  discover: '新发现',
  radio: '广播',
  liked: '收藏歌曲',
  playlists: '收藏歌单',
  albums: '专辑',
  artists: '歌手',
  podcasts: '订阅播客',
  local: '本地音乐',
  downloads: '下载',
  cloud: '云盘',
  recent: '最近播放',
  sources: '音源插件',
  settings: '设置',
};

export function App() {
  const {
    route,
    detailStack,
    popDetail,
    darkMode,
    reduceTransparency,
    activeSource,
    searchQuery,
    setSearchQuery,
    localTracks,
    booting,
    error,
    setRoute,
    installedSources,
    setInstalledSources,
    sessions,
    tracks,
    currentIndex,
    equalizer,
    hydrateFromCore,
    toggleDarkMode,
    toggleReduceTransparency,
    setActiveSource,
    openLoginModal,
    playTrackList,
    selectTrack,
    setEqualizer,
    togglePlayPause,
    nextTrack,
    prevTrack,
  } = usePlayerStore();

  const [searchResults, setSearchResults] = useState<UiTrack[]>([]);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [neteaseOutcome, setNeteaseOutcome] = useState<EnsureSourceOutcomeDto | null>(null);
  const [neteaseBusy, setNeteaseBusy] = useState(false);

  const currentTrack = tracks[currentIndex];
  const hasBottomBar = Boolean(currentTrack);
  const currentDetail = detailStack[detailStack.length - 1] ?? null;
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isNeteaseLoggedIn =
    neteaseSession?.status === 'authenticated' && neteaseSession.account != null;

  const handleEnsureNetease = async (approveSha256?: string) => {
    setNeteaseBusy(true);
    try {
      const outcome = await ensureOfficialSourceIpc('org.meilox.source.netease', approveSha256);
      if (!outcome) return;
      setInstalledSources(outcome.installedSources);
      setNeteaseOutcome(outcome);
      if (outcome.status === 'ready') {
        setActiveSource('netease');
      }
    } catch (err) {
      setNeteaseOutcome({
        status: 'failed',
        packageId: 'org.meilox.source.netease',
        providerId: 'netease',
        message: `获取网易云官方音源失败：${String(err)}`,
        availableActions: ['retry', 'import_offline_file', 'continue_local'],
        installedSources,
      });
    } finally {
      setNeteaseBusy(false);
    }
  };

  const handleEnableOfficialNetease = async (packageId: string) => {
    setNeteaseBusy(true);
    try {
      const updated = await toggleSourceEnabledIpc(packageId, true);
      if (updated) {
        setInstalledSources(updated);
        setActiveSource('netease');
        setNeteaseOutcome({
          status: 'ready',
          packageId,
          providerId: 'netease',
          installed: updated.find((s) => s.packageId === packageId) ?? null,
          message: '网易云官方音源已重新启用并就绪',
          availableActions: [],
          installedSources: updated,
        });
      }
    } finally {
      setNeteaseBusy(false);
    }
  };

  const handleOfflineImportForNetease = async () => {
    try {
      const path = await chooseMusicPathIpc(false);
      if (!path) return;
      setNeteaseBusy(true);
      const preview = await previewMeisourceFileIpc(path);
      if (preview) {
        setNeteaseOutcome({
          status: 'needs_approval',
          packageId: preview.packageId,
          providerId: preview.providerId,
          preview,
          message: `已核验本地离线包 ${preview.name} v${preview.version}，请确认权限后安装`,
          availableActions: ['approve_and_install', 'continue_local'],
          installedSources,
        });
      }
    } catch (err) {
      setNeteaseOutcome({
        status: 'corrupt_package',
        packageId: 'org.meilox.source.netease',
        providerId: 'netease',
        message: `本地音源包校验失败：${String(err)}`,
        availableActions: ['retry', 'import_offline_file', 'continue_local'],
        installedSources,
      });
    } finally {
      setNeteaseBusy(false);
    }
  };

  const handleApproveNeteasePreview = async (preview: SourceInstallPreviewDto) => {
    setNeteaseBusy(true);
    try {
      const updated = await commitStagedSourceIpc(preview.packageId, preview.sha256);
      if (updated) {
        setInstalledSources(updated);
        setActiveSource(preview.providerId);
        setNeteaseOutcome({
          status: 'ready',
          packageId: preview.packageId,
          providerId: preview.providerId,
          installed: updated.find((s) => s.packageId === preview.packageId) ?? null,
          message: `${preview.name} v${preview.version} 已验证并启用`,
          availableActions: [],
          installedSources: updated,
        });
      }
    } finally {
      setNeteaseBusy(false);
    }
  };

  useEffect(() => {
    const trimmed = searchQuery.trim();
    let cancelled = false;
    setSearchResults([]);
    setSearchError(null);
    setSearching(Boolean(trimmed));
    if (!trimmed) return;
    const timer = setTimeout(() => {
      void searchSourceIpc(activeSource, trimmed)
        .then((dtos) => { if (!cancelled) setSearchResults(dtos.map(dtoToUiTrack)); })
        .catch((err) => { if (!cancelled) setSearchError(String(err)); })
        .finally(() => { if (!cancelled) setSearching(false); });
    }, 260);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [searchQuery, activeSource]);

  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void hydrateFromCore().then((fn) => {
      if (disposed) fn(); else cleanup = fn;
    });
    return () => { disposed = true; cleanup?.(); };
  }, [hydrateFromCore]);

  useEffect(() => {
    document.documentElement.classList.toggle('dark', darkMode);
    document.documentElement.classList.toggle('reduce-transparency', reduceTransparency);
  }, [darkMode, reduceTransparency]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (e.ctrlKey && e.code === 'KeyK') {
        e.preventDefault();
        setRoute('search');
        setTimeout(() => {
          document.querySelector<HTMLInputElement>('[data-search-input]')?.focus();
        }, 0);
        return;
      }
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || tag === 'BUTTON') return;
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
  }, [setRoute, togglePlayPause, nextTrack, prevTrack]);

  return (
    <div className="relative flex h-full w-full overflow-hidden bg-[var(--mx-canvas)] text-[var(--mx-text)]">
      <GlassSidebar />

      {/* 中央主内容列：底栏严格居中于本列，不跨入右侧 258px 面板 */}
      <div className="relative flex min-w-0 flex-1 flex-col overflow-hidden">
        <main
          className={`app-main-scroll flex min-w-0 flex-1 flex-col overflow-y-auto ${
            hasBottomBar ? (error ? 'has-bottom-bar-error' : 'has-bottom-bar') : ''
          }`}
        >
          {/* 顶部工具区：详情栈返回钮与音源/外观控制 */}
          <div className="mb-4 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              {currentDetail && (
                <button
                  type="button"
                  onClick={popDetail}
                  aria-label="返回上一页"
                  className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--mx-group-fill)] text-[var(--mx-text)] hover:bg-[var(--mx-pill-active)]"
                >
                  <ChevronLeft size={18} />
                </button>
              )}
            </div>
            <div className="flex items-center gap-2">
              <div className="flex items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-3 py-1 text-[12.5px]">
                <Plug size={13} className="text-[var(--mx-accent)]" />
                <select
                  aria-label="当前浏览音源"
                  value={activeSource}
                  onChange={(e) => setActiveSource(e.target.value)}
                  className="bg-transparent font-medium outline-none"
                >
                  <option value="local">本地曲库</option>
                  {installedSources
                    .filter((s) => s.enabled)
                    .map((s) => (
                      <option key={s.packageId} value={s.providerId}>
                        {s.name}
                      </option>
                    ))}
                </select>
              </div>
              <button
                type="button"
                onClick={toggleDarkMode}
                aria-label="切换深浅色主题"
                className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--mx-group-fill)] hover:bg-[var(--mx-pill-active)]"
              >
                {darkMode ? <Sun size={15} /> : <Moon size={15} />}
              </button>
            </div>
          </div>

          {!currentDetail && (
            <h1
              className={`mb-7 font-bold tracking-tight ${
                route === 'home' ? 'text-[46px]' : 'text-[32px]'
              }`}
            >
              {ROUTE_TITLES[route] ?? '主页'}
            </h1>
          )}

          {neteaseOutcome && (
            <div className="mb-6">
              <SourceApprovalCard
                outcome={neteaseOutcome}
                busy={neteaseBusy}
                onApprove={(preview) => void handleApproveNeteasePreview(preview)}
                onEnable={(packageId) => void handleEnableOfficialNetease(packageId)}
                onRetry={() => void handleEnsureNetease()}
                onImportOffline={() => void handleOfflineImportForNetease()}
                onContinueLocal={() => {
                  setNeteaseOutcome(null);
                  setRoute('local');
                }}
                onDismiss={() => setNeteaseOutcome(null)}
              />
            </div>
          )}

          {booting ? (
            <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">
              正在加载曲库…
            </div>
          ) : currentDetail?.kind === 'playlist' ? (
            <PlaylistDetailView entry={currentDetail} />
          ) : route === 'search' ? (
            <div className="flex flex-col gap-5">
              <label className="flex max-w-[520px] items-center gap-2.5 rounded-full bg-[var(--mx-group-fill)] px-4 py-2.5">
                <Search size={16} className="text-[var(--mx-muted)]" />
                <input
                  type="text"
                  data-search-input
                  aria-label="搜索音乐"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder="搜索歌曲、歌手或专辑"
                  className="w-full bg-transparent text-[14px] outline-none placeholder:text-[var(--mx-muted)]"
                />
              </label>

              {searchQuery.trim() ? (
                <section className="overflow-hidden rounded-[14px] bg-[var(--mx-group-fill)]">
                  <div className="flex items-center gap-2 border-b border-[var(--mx-separator)] px-4 py-3 text-[13px] font-medium text-[var(--mx-muted)]">
                    搜索 “{searchQuery.trim()}” · {activeSource}
                    {searching && <span>（查询中…）</span>}
                  </div>
                  {searchResults.length === 0 ? (
                    <div className="px-4 py-10 text-center text-[13.5px] text-[var(--mx-muted)]">
                      {searchError
                        ? `搜索失败：${searchError}`
                        : searching
                          ? '正在搜索…'
                          : '没有找到匹配的歌曲'}
                    </div>
                  ) : (
                    searchResults.map((track, idx) => (
                      <TrackRow
                        key={track.id}
                        index={idx + 1}
                        track={track}
                        onClick={() => playTrackList(searchResults, idx)}
                      />
                    ))
                  )}
                </section>
              ) : (
                <div className="py-12 text-[13.5px] text-[var(--mx-muted)]">
                  输入关键词搜索当前音源曲库，或按 Ctrl+K 快速定位搜索框。
                </div>
              )}
            </div>
          ) : route === 'sources' ? (
            <SourcesMarketplaceView />
          ) : route === 'local' ? (
            <LocalMusicView />
          ) : route === 'settings' ? (
            <div className="flex max-w-[720px] flex-col gap-5">
              <section className="rounded-[14px] bg-[var(--mx-group-fill)] p-5">
                <h2 className="mb-4 text-[16px] font-semibold">外观与性能偏好</h2>
                <div className="flex flex-col gap-4 text-[14px]">
                  <label className="flex items-center justify-between">
                    <div>
                      <div className="font-medium">深色模式</div>
                      <div className="text-[12px] text-[var(--mx-muted)]">
                        适配夜间沉浸听歌体验
                      </div>
                    </div>
                    <input type="checkbox" checked={darkMode} onChange={toggleDarkMode} />
                  </label>
                  <label className="flex items-center justify-between">
                    <div>
                      <div className="font-medium">减弱透明度（低功耗模式）</div>
                      <div className="text-[12px] text-[var(--mx-muted)]">
                        关闭毛玻璃模糊与 WebGL2 流体背景，降低 GPU 占用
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

              <section className="rounded-[14px] bg-[var(--mx-group-fill)] p-5">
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
                      <span className="tabular-nums text-[var(--mx-muted)]">
                        {equalizer.gainsDb[idx] > 0
                          ? `+${equalizer.gainsDb[idx]}`
                          : equalizer.gainsDb[idx]}
                        dB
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
          ) : route === 'albums' ? (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-6">
              {Array.from(new Set(localTracks.map((track) => track.album))).map((album) => {
                const songs = localTracks.filter((track) => track.album === album);
                return (
                  <button
                    key={album}
                    type="button"
                    className="group text-left"
                    onClick={() => playTrackList(songs, 0)}
                  >
                    <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                      {songs[0]?.artworkUri ? (
                        <img src={songs[0].artworkUri} alt="" className="h-full w-full object-cover" />
                      ) : (
                        <Music2 size={32} className="text-[var(--mx-muted)]" />
                      )}
                    </div>
                    <div className="truncate text-[14px] font-medium">{album}</div>
                    <div className="text-[12px] text-[var(--mx-muted)]">{songs.length} 首歌曲</div>
                  </button>
                );
              })}
              {localTracks.length === 0 && (
                <p className="text-[13.5px] text-[var(--mx-muted)]">
                  导入本地歌曲或登录网易云后将在此展示专辑。
                </p>
              )}
            </div>
          ) : route === 'liked' ? (
            <LikedSongsView />
          ) : route === 'playlists' ? (
            <PlaylistsView />
          ) : (
            <div className="flex flex-col gap-8">
              {!isNeteaseLoggedIn && (
                <section className="flex flex-wrap items-center justify-between gap-4 rounded-[14px] bg-[var(--mx-group-fill)] px-5 py-4">
                  <div>
                    <div className="text-[15px] font-semibold">连接网易云音乐</div>
                    <div className="mt-0.5 text-[13px] text-[var(--mx-muted)]">
                      获取并校验官方音源后即可通过手机扫码登录，或继续浏览本地音乐。
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-2.5">
                    <button
                      type="button"
                      disabled={neteaseBusy}
                      onClick={() => openLoginModal('home')}
                      className="action-button"
                    >
                      登录网易云音乐
                    </button>
                    <button
                      type="button"
                      onClick={() => setRoute('local')}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-pill-hover)] px-4 py-2 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
                    >
                      <FolderOpen size={15} /> 本地音乐
                    </button>
                  </div>
                </section>
              )}

              <section>
                <div className="mb-3.5 flex items-center justify-between">
                  <h2 className="text-[23px] font-bold">本地曲库</h2>
                  <button
                    type="button"
                    onClick={() => setRoute('local')}
                    className="text-[13px] font-medium text-[var(--mx-accent)]"
                  >
                    查看全部
                  </button>
                </div>
                {localTracks.length === 0 ? (
                  <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-muted)]">
                    曲库还是空的，添加一个本地音乐目录即可开始播放。
                  </div>
                ) : (
                  <div className="flex flex-col">
                    {localTracks.slice(0, 8).map((track, idx) => (
                      <TrackRow
                        key={track.id}
                        index={idx + 1}
                        track={track}
                        active={currentTrack?.id === track.id}
                        onClick={() => playTrackList(localTracks, idx)}
                      />
                    ))}
                  </div>
                )}
              </section>

              {tracks.length > 0 && (
                <section>
                  <h2 className="mb-3.5 text-[23px] font-bold">正在播放队列</h2>
                  <div className="flex flex-col">
                    {tracks.map((track, idx) => (
                      <TrackRow
                        key={`${track.id}-${idx}`}
                        index={idx + 1}
                        track={track}
                        active={idx === currentIndex}
                        onClick={() => selectTrack(idx)}
                      />
                    ))}
                  </div>
                </section>
              )}
            </div>
          )}
        </main>

        <MiniPlayerCapsule />
      </div>

      {/* 右侧固定 258px 歌词/队列面板 */}
      <PlayerSidePanel />

      <AccountModal />
      <LoginModal />
      <FullscreenPlayer />
    </div>
  );
}

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

function TrackRow({
  index,
  track,
  active,
  onClick,
}: {
  index: number;
  track: UiTrack;
  active?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left transition hover:bg-[var(--mx-group-fill)]"
    >
      <span
        className={`tabular-nums w-6 shrink-0 text-center text-[12px] font-semibold ${
          active ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
        }`}
      >
        {index}
      </span>
      <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center overflow-hidden rounded-[6px] bg-[var(--mx-group-fill)]">
        {track.artworkUri ? (
          <img src={track.artworkUri} alt="" className="h-full w-full object-cover" />
        ) : (
          <Music2 size={16} className="text-[var(--mx-muted)]" />
        )}
      </div>
      <div className="min-w-0 flex-1">
        <div
          className={`truncate text-[13.5px] ${
            active ? 'font-semibold text-[var(--mx-accent)]' : 'font-normal text-[var(--mx-text)]'
          }`}
        >
          {track.title}
        </div>
        <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
      </div>
      <div className="hidden max-w-[180px] truncate text-[12px] text-[var(--mx-muted)] sm:block">
        {track.album}
      </div>
      <span className="tabular-nums w-[42px] shrink-0 text-right text-[12px] text-[var(--mx-muted)]">
        {formatDuration(track.durationMs)}
      </span>
      <Play size={14} className="shrink-0 text-[var(--mx-muted)] opacity-60" />
    </button>
  );
}

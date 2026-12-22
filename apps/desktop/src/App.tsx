import { useEffect } from 'react';
import { ChevronLeft, Cloud, Download, Moon, Plug, Sun } from 'lucide-react';
import { AccountModal } from './features/account/AccountModal';
import { LoginModal } from './features/account/LoginModal';
import {
  DailySongsDetailView,
  DiscoverView,
  HomeView,
} from './features/home/HomeAndDiscoverViews';
import {
  AlbumDetailView,
  AlbumsView,
  ArtistDetailView,
  ArtistsView,
} from './features/library/AlbumsAndArtistsViews';
import { LikedSongsView } from './features/library/LikedSongsView';
import { PlaylistDetailView } from './features/library/PlaylistDetailView';
import { PlaylistsView } from './features/library/PlaylistsView';
import { LocalMusicView } from './features/local/LocalMusicView';
import { GlassSidebar } from './features/navigation/GlassSidebar';
import { FullscreenPlayer } from './features/player/FullscreenPlayer';
import { MiniPlayerCapsule } from './features/player/MiniPlayerCapsule';
import { PlayerSidePanel } from './features/player/PlayerSidePanel';
import {
  PodcastDetailView,
  PodcastsView,
  RadioView,
  RecentView,
} from './features/podcasts/RecentAndPodcastViews';
import { SearchView } from './features/search/SearchView';
import { SettingsView } from './features/settings/SettingsView';
import { SourcesMarketplaceView } from './features/sources/SourcesMarketplaceView';
import { usePlayerStore } from './stores/usePlayerStore';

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
    booting,
    error,
    setRoute,
    installedSources,
    tracks,
    currentIndex,
    hydrateFromCore,
    toggleDarkMode,
    setActiveSource,
    togglePlayPause,
    nextTrack,
    prevTrack,
  } = usePlayerStore();

  const currentTrack = tracks[currentIndex];
  const hasBottomBar = Boolean(currentTrack);
  const currentDetail = detailStack[detailStack.length - 1] ?? null;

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

          {booting ? (
            <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">
              正在加载曲库…
            </div>
          ) : currentDetail ? (
            currentDetail.kind === 'playlist' ? (
              <PlaylistDetailView entry={currentDetail} />
            ) : currentDetail.kind === 'album' ? (
              <AlbumDetailView entry={currentDetail} />
            ) : currentDetail.kind === 'artist' ? (
              <ArtistDetailView entry={currentDetail} />
            ) : currentDetail.kind === 'podcast' ? (
              <PodcastDetailView entry={currentDetail} />
            ) : (
              <DailySongsDetailView entry={currentDetail} />
            )
          ) : route === 'search' ? (
            <SearchView />
          ) : route === 'discover' ? (
            <DiscoverView />
          ) : route === 'radio' ? (
            <RadioView />
          ) : route === 'liked' ? (
            <LikedSongsView />
          ) : route === 'playlists' ? (
            <PlaylistsView />
          ) : route === 'albums' ? (
            <AlbumsView />
          ) : route === 'artists' ? (
            <ArtistsView />
          ) : route === 'podcasts' ? (
            <PodcastsView />
          ) : route === 'recent' ? (
            <RecentView />
          ) : route === 'local' ? (
            <LocalMusicView />
          ) : route === 'sources' ? (
            <SourcesMarketplaceView />
          ) : route === 'settings' ? (
            <SettingsView />
          ) : route === 'cloud' || route === 'downloads' ? (
            <section className="flex flex-col items-start gap-2.5 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
              <div className="flex items-center gap-2 text-[16px] font-semibold">
                {route === 'cloud' ? (
                  <Cloud size={18} className="text-[var(--mx-accent)]" />
                ) : (
                  <Download size={18} className="text-[var(--mx-accent)]" />
                )}
                {route === 'cloud' ? '音乐云盘' : '离线下载管理'}
              </div>
              <p className="text-[13.5px] text-[var(--mx-muted)]">
                {route === 'cloud'
                  ? '音乐云盘（cloud.cloudSongs / 上传与删除）属于 R3 X11 阶段交付项，当前保持严格只读边界，不提供未验证写入。'
                  : '受版权策略限制的 NO_STORE 音轨不会落盘；允许缓存/下载的资源管理属于 R3 X11 阶段交付项。'}
              </p>
            </section>
          ) : (
            <HomeView />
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

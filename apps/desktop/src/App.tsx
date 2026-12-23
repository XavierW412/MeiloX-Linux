import { useEffect } from 'react';
import { ChevronLeft, Download, Moon, Sun } from 'lucide-react';
import { type CoverPalette, useCoverPalette } from './design-system/coverPalette';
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
import {
  CloudView,
  MessagesView,
  SecurityCenterView,
} from './features/social/CloudAndSocialViews';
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
  messages: '私信',
  security: '账户安全',
  sources: '音源插件',
  settings: '设置',
};

const IDLE_PALETTE: CoverPalette = ['#e5252a', '#4f46e5', '#0ea5e9', '#9333ea'];

export function App() {
  const {
    route,
    detailStack,
    popDetail,
    darkMode,
    reduceTransparency,
    booting,
    error,
    setRoute,
    tracks,
    currentIndex,
    hydrateFromCore,
    toggleDarkMode,
    togglePlayPause,
    nextTrack,
    prevTrack,
  } = usePlayerStore();

  const currentTrack = tracks[currentIndex];
  const hasBottomBar = Boolean(currentTrack);
  const currentDetail = detailStack[detailStack.length - 1] ?? null;
  const ambientPalette = useCoverPalette(
    currentTrack?.artworkUri,
    currentTrack?.palette ?? IDLE_PALETTE,
  );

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
      {/* 真实专辑封面氛围环境光层：为半透明侧栏、悬浮底栏与右侧面板提供真实折射层次 */}
      {!reduceTransparency && (
        <div className="liquid-ambient-stage" aria-hidden="true">
          <div
            className="liquid-ambient-orb -top-24 -left-20 h-[420px] w-[420px]"
            style={{ background: ambientPalette[0] }}
          />
          <div
            className="liquid-ambient-orb top-1/4 right-[-80px] h-[380px] w-[380px]"
            style={{ background: ambientPalette[1] }}
          />
          <div
            className="liquid-ambient-orb -bottom-32 left-1/3 h-[360px] w-[520px]"
            style={{ background: ambientPalette[2] }}
          />
        </div>
      )}

      <GlassSidebar />

      {/* 中央主内容列：底栏严格居中于本列，不跨入右侧 258px 面板 */}
      <div className="relative z-10 flex min-w-0 flex-1 flex-col overflow-hidden">
        <main
          className={`app-main-scroll flex min-w-0 flex-1 flex-col overflow-y-auto ${
            hasBottomBar ? (error ? 'has-bottom-bar-error' : 'has-bottom-bar') : ''
          }`}
        >
          {/* 顶部工具区：详情栈返回钮与精简外观/音源控制 */}
          <div className="mb-4 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              {currentDetail && (
                <button
                  type="button"
                  onClick={popDetail}
                  aria-label="返回上一页"
                  className="glass-surface flex h-8 w-8 items-center justify-center rounded-full text-[var(--mx-text)] transition hover:scale-105"
                >
                  <ChevronLeft size={18} />
                </button>
              )}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={toggleDarkMode}
                aria-label="切换深浅色主题"
                className="glass-surface flex h-8 w-8 items-center justify-center rounded-full transition hover:scale-105"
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
          ) : route === 'cloud' ? (
            <CloudView />
          ) : route === 'messages' ? (
            <MessagesView />
          ) : route === 'security' ? (
            <SecurityCenterView />
          ) : route === 'downloads' ? (
            <section className="flex flex-col items-start gap-2.5 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
              <div className="flex items-center gap-2 text-[16px] font-semibold">
                <Download size={18} className="text-[var(--mx-accent)]" />
                离线下载与缓存策略
              </div>
              <p className="text-[13.5px] text-[var(--mx-muted)]">
                遵循音源版权与存储边界：网易云音乐标记为 NO_STORE 的受保护音频流仅在纯内存流式解码播放，绝不写入本地磁盘或提供离线导出；仅对本地曲库或音源显式允许缓存的资源保留管理入口。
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

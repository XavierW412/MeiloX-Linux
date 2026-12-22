import {
  Compass,
  Disc3,
  Download,
  FileAudio,
  Home,
  Library,
  ListMusic,
  Music2,
  PanelLeftClose,
  PanelLeftOpen,
  Plug,
  Search,
  Settings,
} from 'lucide-react';
import { type NavRoute, usePlayerStore } from '../../stores/usePlayerStore';

const PRIMARY_ITEMS: Array<{ route: NavRoute; label: string; icon: typeof Home }> = [
  { route: 'home', label: '首页', icon: Home },
  { route: 'discover', label: '发现', icon: Compass },
  { route: 'library', label: '媒体库', icon: Library },
  { route: 'sources', label: '音源插件', icon: Plug },
  { route: 'settings', label: '设置', icon: Settings },
];

const LIBRARY_ITEMS: Array<{ route: NavRoute; label: string; icon: typeof Music2 }> = [
  { route: 'songs', label: '歌曲', icon: Music2 },
  { route: 'playlists', label: '歌单', icon: ListMusic },
  { route: 'albums', label: '专辑', icon: Disc3 },
  { route: 'local', label: '本地音乐', icon: FileAudio },
  { route: 'downloads', label: '下载', icon: Download },
];

export function GlassSidebar() {
  const { route, sidebarCollapsed, searchQuery, setRoute, toggleSidebar, setSearchQuery } =
    usePlayerStore();

  return (
    <aside
      className={`glass-surface spring-smooth z-20 m-3 flex shrink-0 flex-col rounded-[22px] p-3.5 ${
        sidebarCollapsed ? 'w-[74px]' : 'w-[252px]'
      }`}
    >
      <div className="mb-3 flex items-center justify-between px-1">
        {!sidebarCollapsed && (
          <div className="flex items-center gap-2">
            <span className="h-2.5 w-2.5 rounded-full bg-[var(--mx-accent)]" />
            <span className="text-[19px] font-semibold tracking-tight">MeiloX</span>
          </div>
        )}
        <button
          type="button"
          onClick={toggleSidebar}
          aria-label="切换侧边栏"
          className="flex h-9 w-9 items-center justify-center rounded-full transition hover:bg-[var(--mx-pill-hover)]"
        >
          {sidebarCollapsed ? <PanelLeftOpen size={18} /> : <PanelLeftClose size={18} />}
        </button>
      </div>

      {!sidebarCollapsed && (
        <label className="mb-3.5 flex items-center gap-2 rounded-full bg-[var(--mx-pill-hover)] px-3.5 py-2 text-sm">
          <Search size={15} className="opacity-60" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="搜索歌曲、歌手或歌单"
            className="w-full bg-transparent text-[13px] outline-none placeholder:text-[var(--mx-text-muted)]"
          />
        </label>
      )}

      <nav className="flex flex-col gap-0.5" aria-label="主导航">
        {PRIMARY_ITEMS.map(({ route: target, label, icon: Icon }) => {
          const active = route === target;
          return (
            <button
              key={target}
              type="button"
              onClick={() => setRoute(target)}
              className={`flex items-center gap-3 rounded-full px-3 py-2 text-[14px] font-medium transition ${
                active
                  ? 'bg-[var(--mx-pill-active)] text-[var(--mx-text)]'
                  : 'text-[var(--mx-text)]/80 hover:bg-[var(--mx-pill-hover)]'
              }`}
            >
              <Icon size={18} className="shrink-0 text-[var(--mx-accent)]" />
              {!sidebarCollapsed && <span className="truncate">{label}</span>}
            </button>
          );
        })}
      </nav>

      {!sidebarCollapsed && (
        <div className="mt-5 flex-1 overflow-y-auto">
          <div className="mb-1.5 px-3 text-[11px] font-semibold tracking-wider text-[var(--mx-text-muted)] uppercase">
            媒体库
          </div>
          <div className="flex flex-col gap-0.5">
            {LIBRARY_ITEMS.map(({ route: target, label, icon: Icon }) => {
              const active = route === target;
              return (
                <button
                  key={target}
                  type="button"
                  onClick={() => setRoute(target)}
                  className={`flex items-center gap-3 rounded-full px-3 py-2 text-[14px] font-medium transition ${
                    active
                      ? 'bg-[var(--mx-pill-active)] text-[var(--mx-text)]'
                      : 'text-[var(--mx-text)]/80 hover:bg-[var(--mx-pill-hover)]'
                  }`}
                >
                  <Icon size={17} className="shrink-0 text-[var(--mx-accent)]" />
                  <span className="truncate">{label}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </aside>
  );
}

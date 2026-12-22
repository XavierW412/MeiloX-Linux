import {
  Clock,
  Cloud,
  Compass,
  Disc3,
  Download,
  FileAudio,
  Heart,
  Home,
  ListMusic,
  Mic2,
  Plug,
  Podcast,
  Radio,
  Search,
  Settings,
  User,
} from 'lucide-react';
import { type NavRoute, usePlayerStore } from '../../stores/usePlayerStore';

const PRIMARY_ITEMS: Array<{ route: NavRoute; label: string; icon: typeof Home }> = [
  { route: 'search', label: '搜索', icon: Search },
  { route: 'home', label: '主页', icon: Home },
  { route: 'discover', label: '新发现', icon: Compass },
  { route: 'radio', label: '广播', icon: Radio },
];

const LIBRARY_ITEMS: Array<{ route: NavRoute; label: string; icon: typeof Heart }> = [
  { route: 'liked', label: '收藏歌曲', icon: Heart },
  { route: 'playlists', label: '收藏歌单', icon: ListMusic },
  { route: 'albums', label: '专辑', icon: Disc3 },
  { route: 'artists', label: '歌手', icon: Mic2 },
  { route: 'podcasts', label: '订阅播客', icon: Podcast },
  { route: 'local', label: '本地音乐', icon: FileAudio },
  { route: 'downloads', label: '下载', icon: Download },
  { route: 'cloud', label: '云盘', icon: Cloud },
  { route: 'recent', label: '最近播放', icon: Clock },
];

const UTILITY_ITEMS: Array<{ route: NavRoute; label: string; icon: typeof Settings }> = [
  { route: 'sources', label: '音源插件', icon: Plug },
  { route: 'settings', label: '设置', icon: Settings },
];

export function GlassSidebar() {
  const {
    route,
    sessions,
    accountModalOpen,
    loginModalOpen,
    setRoute,
    setAccountModalOpen,
    openLoginModal,
  } = usePlayerStore();

  const modalDimmed = accountModalOpen || loginModalOpen;
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const account = neteaseSession?.account ?? null;
  const isAuthenticated = neteaseSession?.status === 'authenticated' && account !== null;
  const isOfflinePending = neteaseSession?.status === 'offline_pending' && account !== null;

  const renderItem = ({ route: target, label, icon: Icon }: { route: NavRoute; label: string; icon: typeof Home }) => {
    const active = route === target;
    return (
      <button
        key={target}
        type="button"
        onClick={() => setRoute(target)}
        aria-label={label}
        aria-current={active ? 'page' : undefined}
        className={`flex h-[32px] items-center gap-2.5 rounded-[9px] px-2.5 text-[13.5px] font-medium transition ${
          active
            ? modalDimmed
              ? 'bg-[var(--mx-pill-active)] text-[var(--mx-text)]'
              : 'bg-[var(--mx-accent)] text-white'
            : 'text-[var(--mx-text)]/90 hover:bg-[var(--mx-pill-hover)]'
        }`}
      >
        <Icon
          size={16}
          strokeWidth={1.9}
          className={`shrink-0 ${
            active
              ? modalDimmed
                ? 'text-[var(--mx-muted)]'
                : 'text-white'
              : 'text-[var(--mx-accent)]'
          }`}
        />
        <span className="truncate">{label}</span>
      </button>
    );
  };

  return (
    <aside className="melox-sidebar z-20 flex shrink-0 flex-col overflow-hidden">
      <div className="flex-1 overflow-y-auto px-2 pt-3 pb-2">
        <nav className="flex flex-col gap-0.5" aria-label="主导航">
          {PRIMARY_ITEMS.map(renderItem)}
        </nav>

        <div className="mt-5">
          <div className="mb-1 px-2.5 text-[11.5px] font-semibold text-[var(--mx-muted)]">
            音乐库
          </div>
          <div className="flex flex-col gap-0.5">
            {LIBRARY_ITEMS.map(renderItem)}
          </div>
        </div>

        <div className="mt-5 border-t border-[var(--mx-separator)] pt-2.5">
          <div className="flex flex-col gap-0.5">
            {UTILITY_ITEMS.map(renderItem)}
          </div>
        </div>
      </div>

      {/* 原版底部固定 50px 账户锚点，水平内边距 8px，头像 30px */}
      <div className="shrink-0 border-t border-[var(--mx-separator)] px-2">
        <button
          type="button"
          onClick={() => {
            if (isAuthenticated || isOfflinePending) {
              setAccountModalOpen(true);
            } else {
              openLoginModal();
            }
          }}
          aria-label={isAuthenticated ? `账户：${account.displayName}` : '账户与登录'}
          className="flex h-[50px] w-full items-center gap-2.5 rounded-[10px] px-1 text-left transition hover:bg-[var(--mx-pill-hover)]"
        >
          {account?.avatarUrl ? (
            <img
              src={account.avatarUrl}
              alt={account.displayName}
              className="h-[30px] w-[30px] shrink-0 rounded-full object-cover"
            />
          ) : (
            <div className="flex h-[30px] w-[30px] shrink-0 items-center justify-center rounded-full bg-[var(--mx-pill-active)] text-[var(--mx-muted)]">
              <User size={15} />
            </div>
          )}
          <div className="min-w-0 flex-1">
            <div className="truncate text-[13px] font-medium text-[var(--mx-text)]">
              {isAuthenticated || isOfflinePending ? account.displayName : '登录'}
            </div>
            {isOfflinePending && (
              <div className="truncate text-[11px] text-[var(--mx-muted)]">离线待复核</div>
            )}
            {neteaseSession?.status === 'expired' && (
              <div className="truncate text-[11px] text-[var(--mx-accent)]">需重新登录</div>
            )}
          </div>
        </button>
      </div>
    </aside>
  );
}

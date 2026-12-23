import { useCallback, useEffect, useRef, useState } from 'react';
import { ListMusic, Music2, Play, Plus, RefreshCw } from 'lucide-react';
import {
  createPlaylistIpc,
  getPlaylistDetailIpc,
  listUserPlaylistsIpc,
  type PlaylistSummaryDto,
} from '../../api/bridge';
import { LiquidSwitch } from '../../design-system/Controls';
import { dtoToUiTrack, usePlayerStore } from '../../stores/usePlayerStore';

interface PlaylistGroupState {
  items: PlaylistSummaryDto[];
  hasMore: boolean;
  nextCursor: string | null;
  nextOffset: number;
  loading: boolean;
  loadingMore: boolean;
  error: string | null;
  warning: string | null;
}

const INITIAL_GROUP: PlaylistGroupState = {
  items: [],
  hasMore: false,
  nextCursor: null,
  nextOffset: 0,
  loading: false,
  loadingMore: false,
  error: null,
  warning: null,
};

export function PlaylistsView() {
  const { sessions, openLoginModal, pushDetail, playTrackList, reportError } = usePlayerStore();

  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const accountKey =
    neteaseSession &&
    (neteaseSession.status === 'authenticated' || neteaseSession.status === 'offline_pending') &&
    neteaseSession.account
      ? `${neteaseSession.packageId}:${neteaseSession.account.accountId}:${neteaseSession.sessionEpoch}`
      : null;

  const [created, setCreated] = useState<PlaylistGroupState>(INITIAL_GROUP);
  const [saved, setSaved] = useState<PlaylistGroupState>(INITIAL_GROUP);
  const [creatingOpen, setCreatingOpen] = useState(false);
  const [newTitle, setNewTitle] = useState('');
  const [newDesc, setNewDesc] = useState('');
  const [newPrivate, setNewPrivate] = useState(false);
  const [submittingCreate, setSubmittingCreate] = useState(false);
  const reqSeqRef = useRef(0);

  const fetchGroup = useCallback(
    async (kind: 'created' | 'saved', append: boolean, refresh = false) => {
      if (!accountKey) return;
      const setState = kind === 'created' ? setCreated : setSaved;
      const current = kind === 'created' ? created : saved;
      const seq = reqSeqRef.current;

      setState((prev) => ({
        ...prev,
        loading: !append,
        loadingMore: append,
        error: null,
        warning: null,
      }));
      try {
        const page = await listUserPlaylistsIpc({
          providerId: 'netease',
          kind,
          offset: append ? current.nextOffset : 0,
          limit: 30,
          cursor: append ? current.nextCursor : null,
          refresh,
        });
        if (seq !== reqSeqRef.current) return;
        if (!page) {
          setState((prev) => ({ ...prev, loading: false, loadingMore: false, hasMore: false }));
          return;
        }
        setState((prev) => ({
          items: append ? [...prev.items, ...page.items] : page.items,
          hasMore: page.hasMore,
          nextCursor: page.nextCursor ?? null,
          nextOffset: page.nextOffset,
          loading: false,
          loadingMore: false,
          error: null,
          warning: page.paginationWarning ?? null,
        }));
      } catch (err) {
        if (seq !== reqSeqRef.current) return;
        setState((prev) => ({
          ...prev,
          loading: false,
          loadingMore: false,
          error: String(err),
        }));
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [accountKey, created.nextOffset, created.nextCursor, saved.nextOffset, saved.nextCursor],
  );

  // 账号切换或退出时立即清空两组旧账号歌单，然后独立并行加载首批。
  useEffect(() => {
    const seq = ++reqSeqRef.current;
    setCreated(INITIAL_GROUP);
    setSaved(INITIAL_GROUP);
    if (!accountKey) return;

    const loadInitial = async (kind: 'created' | 'saved') => {
      const setState = kind === 'created' ? setCreated : setSaved;
      setState({ ...INITIAL_GROUP, loading: true });
      try {
        const page = await listUserPlaylistsIpc({
          providerId: 'netease',
          kind,
          offset: 0,
          limit: 30,
        });
        if (seq !== reqSeqRef.current) return;
        if (!page) {
          setState(INITIAL_GROUP);
          return;
        }
        setState({
          items: page.items,
          hasMore: page.hasMore,
          nextCursor: page.nextCursor ?? null,
          nextOffset: page.nextOffset,
          loading: false,
          loadingMore: false,
          error: null,
          warning: page.paginationWarning ?? null,
        });
      } catch (err) {
        if (seq !== reqSeqRef.current) return;
        setState({ ...INITIAL_GROUP, error: String(err) });
      }
    };

    void loadInitial('created');
    void loadInitial('saved');
  }, [accountKey]);

  const handleQuickPlayPlaylist = async (playlist: PlaylistSummaryDto) => {
    try {
      const detail = await getPlaylistDetailIpc(playlist.providerId, playlist.playlistId, 30);
      if (!detail) return;
      const playable = detail.tracks
        .filter((t): t is NonNullable<typeof t> => t !== null)
        .map(dtoToUiTrack);
      if (playable.length > 0) {
        playTrackList(playable, 0);
      }
    } catch (err) {
      reportError(err);
    }
  };

  const handleCreatePlaylist = async () => {
    const trimmed = newTitle.trim();
    if (!trimmed || submittingCreate) return;
    setSubmittingCreate(true);
    try {
      const createdPl = await createPlaylistIpc('netease', trimmed, newDesc.trim() || undefined, newPrivate);
      if (createdPl) {
        setCreated((prev) => ({ ...prev, items: [createdPl, ...prev.items] }));
        setCreatingOpen(false);
        setNewTitle('');
        setNewDesc('');
        setNewPrivate(false);
        pushDetail({
          kind: 'playlist',
          providerId: createdPl.providerId,
          contentId: createdPl.playlistId,
          title: createdPl.title,
          artworkUri: createdPl.artworkUri ?? undefined,
        });
      }
    } catch (err) {
      reportError(err);
    } finally {
      setSubmittingCreate(false);
    }
  };

  if (!accountKey) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <ListMusic size={18} className="text-[var(--mx-accent)]" />
          自建与收藏歌单
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">
          {neteaseSession?.status === 'expired'
            ? '当前网易云会话已过期，重新登录后即可恢复个人歌单。'
            : '登录网易云音乐后即可浏览你创建的歌单与收藏歌单。'}
        </p>
        <button
          type="button"
          onClick={() => openLoginModal('playlists')}
          className="action-button"
        >
          {neteaseSession?.status === 'expired' ? '重新登录网易云' : '登录网易云音乐'}
        </button>
      </section>
    );
  }

  const renderSection = (
    title: string,
    kind: 'created' | 'saved',
    group: PlaylistGroupState,
    emptyText: string,
  ) => (
    <section className="flex flex-col gap-3.5">
      <div className="flex items-center justify-between">
        <h2 className="text-[23px] font-bold">{title}</h2>
        <button
          type="button"
          disabled={group.loading}
          onClick={() => void fetchGroup(kind, false, true)}
          className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-3 py-1 text-[12px] font-medium hover:bg-[var(--mx-pill-active)]"
        >
          <RefreshCw size={12} className={group.loading ? 'animate-spin' : ''} /> 刷新
        </button>
      </div>

      {group.error && (
        <div
          role="alert"
          className="flex items-center justify-between gap-3 rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]"
        >
          <span>{group.error}</span>
          <button
            type="button"
            onClick={() => void fetchGroup(kind, group.items.length > 0, false)}
            className="shrink-0 rounded-full bg-[var(--mx-accent)] px-3.5 py-1 text-[12px] font-semibold text-white"
          >
            重试
          </button>
        </div>
      )}

      {group.warning && (
        <div className="flex items-center justify-between gap-3 rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-2 text-[12.5px] text-[var(--mx-muted)]">
          <span>{group.warning}</span>
          <button
            type="button"
            onClick={() => void fetchGroup(kind, true, false)}
            className="shrink-0 font-medium text-[var(--mx-accent)] hover:underline"
          >
            重试本页
          </button>
        </div>
      )}

      {group.loading && group.items.length === 0 ? (
        <div className="py-8 text-[13.5px] text-[var(--mx-muted)]">正在加载{title}…</div>
      ) : group.items.length === 0 && !group.error ? (
        <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
          {emptyText}
        </div>
      ) : (
        <>
          {/* 原版 DesktopMediaCard 网格：最小宽 145，间距 24，卡片点击进详情与直接播放分离 */}
          <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
            {group.items.map((pl) => (
              <div key={`${kind}:${pl.playlistId}`} className="group flex flex-col">
                <div className="relative mb-2 aspect-square w-full overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                  <button
                    type="button"
                    aria-label={`打开歌单 ${pl.title}`}
                    onClick={() =>
                      pushDetail({
                        kind: 'playlist',
                        providerId: pl.providerId,
                        contentId: pl.playlistId,
                        title: pl.title,
                        artworkUri: pl.artworkUri ?? undefined,
                      })
                    }
                    className="flex h-full w-full items-center justify-center"
                  >
                    {pl.artworkUri ? (
                      <img
                        src={pl.artworkUri}
                        alt={pl.title}
                        className="h-full w-full object-cover transition duration-200 group-hover:scale-[1.03]"
                      />
                    ) : (
                      <Music2 size={32} className="text-[var(--mx-muted)]" />
                    )}
                  </button>
                  <button
                    type="button"
                    aria-label={`播放歌单 ${pl.title}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      void handleQuickPlayPlaylist(pl);
                    }}
                    className="absolute right-2.5 bottom-2.5 flex h-[42px] w-[42px] items-center justify-center rounded-full bg-[var(--mx-accent)] text-white opacity-0 shadow-md transition group-hover:opacity-100 focus:opacity-100"
                  >
                    <Play size={18} fill="currentColor" className="translate-x-[1px]" />
                  </button>
                </div>
                <button
                  type="button"
                  onClick={() =>
                    pushDetail({
                      kind: 'playlist',
                      providerId: pl.providerId,
                      contentId: pl.playlistId,
                      title: pl.title,
                      artworkUri: pl.artworkUri ?? undefined,
                    })
                  }
                  className="truncate text-left text-[14px] font-medium hover:underline"
                >
                  {pl.title}
                </button>
                <div className="mt-0.5 truncate text-[12px] text-[var(--mx-muted)]">
                  {pl.creatorName ?? '网易云用户'}
                  {pl.trackCount != null ? ` · ${pl.trackCount} 首` : ''}
                </div>
              </div>
            ))}
          </div>

          {group.hasMore && (
            <div className="mt-2 flex justify-center">
              <button
                type="button"
                disabled={group.loadingMore}
                onClick={() => void fetchGroup(kind, true, false)}
                className="rounded-full bg-[var(--mx-group-fill)] px-5 py-1.5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)] disabled:opacity-50"
              >
                {group.loadingMore ? '正在加载更多…' : `加载更多${title}`}
              </button>
            </div>
          )}
        </>
      )}
    </section>
  );

  return (
    <div className="flex flex-col gap-10">
      <div className="flex items-center justify-between">
        <span className="text-[13px] text-[var(--mx-muted)]">自建与收藏歌单独立分页加载</span>
        <button
          type="button"
          onClick={() => setCreatingOpen((v) => !v)}
          className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-4 py-1.5 text-[13px] font-semibold text-white hover:opacity-90"
        >
          <Plus size={15} /> 新建歌单
        </button>
      </div>

      {creatingOpen && (
        <div className="flex max-w-[460px] flex-col gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-4">
          <div className="text-[14px] font-semibold">新建网易云歌单</div>
          <input
            type="text"
            value={newTitle}
            onChange={(e) => setNewTitle(e.target.value)}
            placeholder="输入歌单名称"
            className="rounded-[9px] bg-[var(--mx-canvas)] px-3 py-2 text-[13.5px] outline-none"
          />
          <input
            type="text"
            value={newDesc}
            onChange={(e) => setNewDesc(e.target.value)}
            placeholder="简介（可选）"
            className="rounded-[9px] bg-[var(--mx-canvas)] px-3 py-2 text-[13px] outline-none"
          />
          <label className="flex cursor-pointer items-center justify-between text-[13px] text-[var(--mx-muted)]">
            <span>设为隐私歌单</span>
            <LiquidSwitch checked={newPrivate} onChange={setNewPrivate} />
          </label>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setCreatingOpen(false)}
              className="rounded-full bg-[var(--mx-pill-hover)] px-4 py-1.5 text-[12.5px]"
            >
              取消
            </button>
            <button
              type="button"
              disabled={submittingCreate || !newTitle.trim()}
              onClick={() => void handleCreatePlaylist()}
              className="rounded-full bg-[var(--mx-accent)] px-4 py-1.5 text-[12.5px] font-semibold text-white disabled:opacity-40"
            >
              {submittingCreate ? '创建中…' : '创建'}
            </button>
          </div>
        </div>
      )}

      {renderSection('我创建的歌单', 'created', created, '暂无自建歌单。')}
      {renderSection('我收藏的歌单', 'saved', saved, '暂无收藏歌单，可在发现页收藏喜欢的歌单。')}
    </div>
  );
}

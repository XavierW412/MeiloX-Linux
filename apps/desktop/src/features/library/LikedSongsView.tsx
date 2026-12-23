import { useCallback, useEffect, useRef, useState } from 'react';
import { Heart, Music2, Play, RefreshCw, Shuffle } from 'lucide-react';
import {
  hydratePlaylistTracksIpc,
  listLikedTracksIpc,
  type TrackDto,
} from '../../api/bridge';
import { dtoToUiTrack, type UiTrack, usePlayerStore } from '../../stores/usePlayerStore';

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function LikedSongsView() {
  const {
    sessions,
    openLoginModal,
    tracks: queueTracks,
    currentIndex,
    playTrackList,
    seedLikedTracks,
  } = usePlayerStore();

  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const accountKey =
    neteaseSession &&
    (neteaseSession.status === 'authenticated' || neteaseSession.status === 'offline_pending') &&
    neteaseSession.account
      ? `${neteaseSession.packageId}:${neteaseSession.account.accountId}:${neteaseSession.sessionEpoch}`
      : null;

  const [rows, setRows] = useState<Array<UiTrack | null>>([]);
  const [trackIds, setTrackIds] = useState<string[]>([]);
  const [playlistId, setPlaylistId] = useState<string | null>(null);
  const [totalCount, setTotalCount] = useState<number | null>(null);
  const [hasMore, setHasMore] = useState(false);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [nextOffset, setNextOffset] = useState(0);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const requestSeqRef = useRef(0);

  const loadFirstPage = useCallback(
    async (refresh = false) => {
      if (!accountKey) return;
      const reqId = ++requestSeqRef.current;
      setLoading(true);
      setError(null);
      setWarning(null);
      try {
        const page = await listLikedTracksIpc({
          providerId: 'netease',
          offset: 0,
          limit: 30,
          refresh,
        });
        if (reqId !== requestSeqRef.current) return;
        if (!page) {
          setRows([]);
          setTrackIds([]);
          setHasMore(false);
          return;
        }
        const uiItems = page.items.map(dtoToUiTrack);
        setRows(uiItems);
        setTrackIds(page.trackIds ?? []);
        seedLikedTracks(
          'netease',
          (page.trackIds && page.trackIds.length > 0
            ? page.trackIds
            : page.items.map((item) => item.trackId)),
        );
        setPlaylistId(page.playlist?.playlistId ?? null);
        setTotalCount(page.totalCount ?? null);
        setHasMore(page.hasMore);
        setNextCursor(page.nextCursor ?? null);
        setNextOffset(page.nextOffset);
        setWarning(page.paginationWarning ?? null);
      } catch (err) {
        if (reqId !== requestSeqRef.current) return;
        setError(String(err));
      } finally {
        if (reqId === requestSeqRef.current) setLoading(false);
      }
    },
    [accountKey],
  );

  // 账号切换或退出时立即清空旧账号私人曲目，绝不闪烁残留数据。
  useEffect(() => {
    requestSeqRef.current += 1;
    setRows([]);
    setTrackIds([]);
    setPlaylistId(null);
    setTotalCount(null);
    setHasMore(false);
    setNextCursor(null);
    setNextOffset(0);
    setError(null);
    setWarning(null);
    if (accountKey) {
      void loadFirstPage(false);
    }
  }, [accountKey, loadFirstPage]);

  const handleLoadMore = async () => {
    if (!accountKey || loadingMore) return;
    const reqId = requestSeqRef.current;
    setLoadingMore(true);
    setError(null);
    setWarning(null);
    try {
      if (trackIds.length > 0) {
        const slice = await hydratePlaylistTracksIpc({
          providerId: 'netease',
          playlistId,
          trackIds,
          offset: nextOffset,
          limit: 30,
          cursor: nextCursor,
        });
        if (reqId !== requestSeqRef.current || !slice) return;
        const mapped = slice.tracks.map((t: TrackDto | null) => (t ? dtoToUiTrack(t) : null));
        setRows((prev) => [...prev, ...mapped]);
        setHasMore(slice.hasMore);
        setNextCursor(slice.nextCursor ?? null);
        setNextOffset(slice.nextOffset);
        setWarning(slice.paginationWarning ?? null);
      } else {
        const page = await listLikedTracksIpc({
          providerId: 'netease',
          offset: nextOffset,
          limit: 30,
          cursor: nextCursor,
        });
        if (reqId !== requestSeqRef.current || !page) return;
        setRows((prev) => [...prev, ...page.items.map(dtoToUiTrack)]);
        setHasMore(page.hasMore);
        setNextCursor(page.nextCursor ?? null);
        setNextOffset(page.nextOffset);
        setWarning(page.paginationWarning ?? null);
      }
    } catch (err) {
      if (reqId !== requestSeqRef.current) return;
      setError(`翻页失败：${String(err)}`);
    } finally {
      if (reqId === requestSeqRef.current) setLoadingMore(false);
    }
  };

  if (!accountKey) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Heart size={18} className="text-[var(--mx-accent)]" />
          我喜欢的音乐
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">
          {neteaseSession?.status === 'expired'
            ? '当前网易云会话已过期，重新登录后即可恢复收藏歌曲。'
            : '登录网易云音乐后即可浏览你的收藏歌曲与个人歌单。'}
        </p>
        <button
          type="button"
          onClick={() => openLoginModal('liked')}
          className="action-button"
        >
          {neteaseSession?.status === 'expired' ? '重新登录网易云' : '登录网易云音乐'}
        </button>
      </section>
    );
  }

  const playableTracks = rows.filter((t): t is UiTrack => t !== null);
  const activeTrackId = queueTracks[currentIndex]?.id;

  const playFromRow = (rowIndex: number) => {
    const clicked = rows[rowIndex];
    if (!clicked) return;
    let targetIdx = 0;
    const context: UiTrack[] = [];
    rows.forEach((item, idx) => {
      if (item) {
        if (idx === rowIndex) targetIdx = context.length;
        context.push(item);
      }
    });
    if (context.length > 0) {
      playTrackList(context, targetIdx);
    }
  };

  const playShuffled = () => {
    if (playableTracks.length === 0) return;
    const idx = Math.floor(Math.random() * playableTracks.length);
    playTrackList(playableTracks, idx);
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <button
            type="button"
            disabled={playableTracks.length === 0}
            onClick={() => playTrackList(playableTracks, 0)}
            className="inline-flex h-[36px] items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-5 text-[13.5px] font-semibold text-white transition hover:opacity-90 disabled:opacity-40"
          >
            <Play size={15} fill="currentColor" /> 播放
          </button>
          <button
            type="button"
            disabled={playableTracks.length === 0}
            onClick={playShuffled}
            className="inline-flex h-[36px] items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-5 text-[13.5px] font-medium hover:bg-[var(--mx-pill-active)] disabled:opacity-40"
          >
            <Shuffle size={15} /> 随机播放
          </button>
          {totalCount != null && (
            <span className="tabular-nums pl-1 text-[13px] text-[var(--mx-muted)]">
              共 {totalCount} 首
            </span>
          )}
        </div>
        <button
          type="button"
          disabled={loading}
          onClick={() => void loadFirstPage(true)}
          className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-3.5 py-1.5 text-[12.5px] font-medium hover:bg-[var(--mx-pill-active)]"
        >
          <RefreshCw size={13} className={loading ? 'animate-spin' : ''} /> 刷新
        </button>
      </div>

      {error && (
        <div
          role="alert"
          className="flex items-center justify-between gap-3 rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]"
        >
          <span>{error}</span>
          <button
            type="button"
            onClick={() => (rows.length > 0 ? void handleLoadMore() : void loadFirstPage(true))}
            className="shrink-0 rounded-full bg-[var(--mx-accent)] px-3.5 py-1 text-[12px] font-semibold text-white"
          >
            重试
          </button>
        </div>
      )}

      {warning && (
        <div className="flex items-center justify-between gap-3 rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-2.5 text-[12.5px] text-[var(--mx-muted)]">
          <span>{warning}</span>
          <button
            type="button"
            onClick={() => void handleLoadMore()}
            className="shrink-0 font-medium text-[var(--mx-accent)] hover:underline"
          >
            重试本页
          </button>
        </div>
      )}

      {loading && rows.length === 0 ? (
        <div className="py-12 text-center text-[13.5px] text-[var(--mx-muted)]">
          正在加载收藏歌曲…
        </div>
      ) : rows.length === 0 && !error ? (
        <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-muted)]">
          你还没有收藏歌曲，去搜索或发现页添加喜欢的音乐吧。
        </div>
      ) : (
        <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
          {rows.map((track, idx) =>
            track ? (
              <button
                key={`${track.id}@${idx}`}
                type="button"
                onClick={() => playFromRow(idx)}
                className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left transition hover:bg-[var(--mx-group-fill)]"
              >
                <span
                  className={`tabular-nums w-6 shrink-0 text-center text-[12px] font-semibold ${
                    activeTrackId === track.id ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
                  }`}
                >
                  {idx + 1}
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
                      activeTrackId === track.id
                        ? 'font-semibold text-[var(--mx-accent)]'
                        : 'text-[var(--mx-text)]'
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
              </button>
            ) : (
              <div
                key={`unavailable@${idx}`}
                className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left opacity-50"
              >
                <span className="tabular-nums w-6 shrink-0 text-center text-[12px] text-[var(--mx-muted)]">
                  {idx + 1}
                </span>
                <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center rounded-[6px] bg-[var(--mx-group-fill)]">
                  <Music2 size={16} className="text-[var(--mx-muted)]" />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px] text-[var(--mx-muted)]">歌曲暂不可用</div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">
                    音源未返回元数据或已下架
                  </div>
                </div>
              </div>
            ),
          )}

          {hasMore && (
            <div className="mt-4 flex justify-center">
              <button
                type="button"
                disabled={loadingMore}
                onClick={() => void handleLoadMore()}
                className="rounded-full bg-[var(--mx-group-fill)] px-6 py-2 text-[13px] font-medium hover:bg-[var(--mx-pill-active)] disabled:opacity-50"
              >
                {loadingMore ? '正在加载更多…' : '加载更多歌曲'}
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

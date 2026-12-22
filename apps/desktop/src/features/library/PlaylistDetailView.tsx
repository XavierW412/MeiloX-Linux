import { useCallback, useEffect, useRef, useState } from 'react';
import { MoreHorizontal, Music2, Play, Shuffle, Star } from 'lucide-react';
import {
  getPlaylistDetailIpc,
  hydratePlaylistTracksIpc,
  type PlaylistDetailSnapshotDto,
  type TrackDto,
} from '../../api/bridge';
import {
  type DetailStackEntry,
  dtoToUiTrack,
  type UiTrack,
  usePlayerStore,
} from '../../stores/usePlayerStore';

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

function formatPlayCount(count: number): string {
  if (count >= 100_000_000) return `${(count / 100_000_000).toFixed(1)} 亿次播放`;
  if (count >= 10_000) return `${(count / 10_000).toFixed(1)} 万次播放`;
  return `${count} 次播放`;
}

export function PlaylistDetailView({ entry }: { entry: DetailStackEntry }) {
  const { tracks: queueTracks, currentIndex, playTrackList } = usePlayerStore();
  const [detail, setDetail] = useState<PlaylistDetailSnapshotDto | null>(null);
  const [loadedMap, setLoadedMap] = useState<Map<number, UiTrack | null>>(new Map());
  const [unavailableSet, setUnavailableSet] = useState<Set<number>>(new Set());
  const [visibleCount, setVisibleCount] = useState(0);
  const [pagedCursor, setPagedCursor] = useState<string | null>(null);
  const [hasMorePaged, setHasMorePaged] = useState(false);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [tailSliceOffset, setTailSliceOffset] = useState<number | null>(null);
  const reqSeqRef = useRef(0);

  const loadDetail = useCallback(async () => {
    const seq = ++reqSeqRef.current;
    setLoading(true);
    setError(null);
    setWarning(null);
    setTailSliceOffset(null);
    try {
      const snap = await getPlaylistDetailIpc(entry.providerId, entry.contentId, 30);
      if (seq !== reqSeqRef.current) return;
      if (!snap) {
        setDetail(null);
        setLoading(false);
        return;
      }
      const nextMap = new Map<number, UiTrack | null>();
      snap.tracks.forEach((t, idx) => {
        nextMap.set(idx, t ? dtoToUiTrack(t) : null);
      });
      setDetail(snap);
      setLoadedMap(nextMap);
      setUnavailableSet(new Set(snap.unavailableIndices));
      setVisibleCount(snap.tracks.length);
      setPagedCursor(snap.nextCursor ?? null);
      setHasMorePaged(snap.hasMorePagedTracks);
    } catch (err) {
      if (seq !== reqSeqRef.current) return;
      setError(String(err));
    } finally {
      if (seq === reqSeqRef.current) setLoading(false);
    }
  }, [entry.providerId, entry.contentId]);

  useEffect(() => {
    void loadDetail();
  }, [loadDetail]);

  const hydrateRange = async (offset: number, limit = 30, isTailJump = false) => {
    if (!detail || loadingMore) return;
    const seq = reqSeqRef.current;
    setLoadingMore(true);
    setError(null);
    setWarning(null);
    try {
      const slice = await hydratePlaylistTracksIpc({
        providerId: detail.playlist.providerId,
        playlistId: detail.playlist.playlistId,
        trackIds: detail.trackIds,
        offset,
        limit,
        cursor: pagedCursor,
      });
      if (seq !== reqSeqRef.current || !slice) return;
      setLoadedMap((prev) => {
        const next = new Map(prev);
        slice.tracks.forEach((t: TrackDto | null, relIdx) => {
          next.set(offset + relIdx, t ? dtoToUiTrack(t) : null);
        });
        return next;
      });
      if (slice.unavailableIndices.length > 0) {
        setUnavailableSet((prev) => {
          const next = new Set(prev);
          for (const idx of slice.unavailableIndices) next.add(idx);
          return next;
        });
      }
      if (isTailJump) {
        setTailSliceOffset(offset);
      } else {
        setVisibleCount((prev) => Math.max(prev, offset + slice.tracks.length));
      }
      setPagedCursor(slice.nextCursor ?? null);
      setHasMorePaged(slice.hasMore);
      setWarning(slice.paginationWarning ?? null);
    } catch (err) {
      if (seq !== reqSeqRef.current) return;
      setError(`加载歌单曲目失败：${String(err)}`);
    } finally {
      if (seq === reqSeqRef.current) setLoadingMore(false);
    }
  };

  if (loading && !detail) {
    return (
      <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">
        正在加载歌单「{entry.title}」…
      </div>
    );
  }

  if (error && !detail) {
    return (
      <div
        role="alert"
        className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6"
      >
        <div className="text-[15px] font-semibold">无法打开歌单「{entry.title}」</div>
        <p className="text-[13px] text-[var(--mx-danger)]">{error}</p>
        <button type="button" onClick={() => void loadDetail()} className="action-button">
          重试
        </button>
      </div>
    );
  }

  if (!detail) return null;

  const totalTracks =
    detail.trackIds.length > 0
      ? detail.trackIds.length
      : (detail.playlist.trackCount ?? visibleCount);
  const canLoadMore =
    detail.trackIds.length > 0 ? visibleCount < detail.trackIds.length : hasMorePaged;

  // 构建有序可见行索引（支持长歌单顺序加载与直达末段抽检）
  const orderedIndices: number[] = [];
  for (let i = 0; i < visibleCount; i++) orderedIndices.push(i);
  if (tailSliceOffset !== null && tailSliceOffset >= visibleCount) {
    const end = Math.min(detail.trackIds.length, tailSliceOffset + 30);
    for (let i = tailSliceOffset; i < end; i++) orderedIndices.push(i);
  }

  const playableList: UiTrack[] = [];
  const indexToPlayable = new Map<number, number>();
  for (const rowIdx of orderedIndices) {
    const track = loadedMap.get(rowIdx);
    if (track) {
      indexToPlayable.set(rowIdx, playableList.length);
      playableList.push(track);
    }
  }

  const activeTrackId = queueTracks[currentIndex]?.id;

  const playFromIndex = (rowIdx: number) => {
    const target = indexToPlayable.get(rowIdx);
    if (target === undefined || playableList.length === 0) return;
    playTrackList(playableList, target);
  };

  return (
    <div className="flex flex-col px-2 sm:px-4">
      {/* 原版 playlist.png 集合头：左侧大方封面，右侧类型/两行大标题/红字创建者/计数/简介/四联操作钮 */}
      <header className="flex flex-col gap-6 pb-[34px] sm:flex-row sm:items-end">
        <div className="flex h-[200px] w-[200px] shrink-0 items-center justify-center overflow-hidden rounded-[10px] bg-[var(--mx-group-fill)] shadow-sm">
          {detail.playlist.artworkUri || entry.artworkUri ? (
            <img
              src={detail.playlist.artworkUri ?? entry.artworkUri}
              alt={detail.playlist.title}
              className="h-full w-full object-cover"
            />
          ) : (
            <Music2 size={44} className="text-[var(--mx-muted)]" />
          )}
        </div>

        <div className="flex min-w-0 flex-1 flex-col">
          <span className="text-[12px] font-medium text-[var(--mx-muted)]">歌单</span>
          <h1 className="mt-1 line-clamp-2 text-[28px] font-bold leading-[1.15] tracking-tight">
            {detail.playlist.title}
          </h1>
          {detail.playlist.creatorName && (
            <div className="mt-1.5 text-[14px] font-semibold text-[var(--mx-accent)]">
              {detail.playlist.creatorName}
            </div>
          )}
          <div className="tabular-nums mt-1 flex flex-wrap items-center gap-2 text-[12.5px] text-[var(--mx-muted)]">
            <span>{totalTracks} 首歌曲</span>
            {detail.playlist.playCount != null && (
              <>
                <span>·</span>
                <span>{formatPlayCount(detail.playlist.playCount)}</span>
              </>
            )}
          </div>
          {detail.playlist.description && (
            <p className="mt-2 truncate text-[12.5px] text-[var(--mx-muted)]">
              {detail.playlist.description}
            </p>
          )}

          <div className="mt-4 flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              disabled={playableList.length === 0}
              onClick={() => playTrackList(playableList, 0)}
              className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-5 text-[13px] font-semibold text-white transition hover:opacity-90 disabled:opacity-40"
            >
              <Play size={14} fill="currentColor" /> 播放
            </button>
            <button
              type="button"
              disabled={playableList.length === 0}
              onClick={() => {
                if (playableList.length > 0) {
                  playTrackList(playableList, Math.floor(Math.random() * playableList.length));
                }
              }}
              className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)] disabled:opacity-40"
            >
              <Shuffle size={14} /> 随机播放
            </button>
            <button
              type="button"
              aria-label="收藏歌单"
              title="收藏状态同步将在 L11 接入"
              className="flex h-[34px] w-[34px] items-center justify-center rounded-full border border-[var(--mx-accent)]/60 text-[var(--mx-accent)] hover:bg-[var(--mx-group-fill)]"
            >
              <Star size={15} />
            </button>
            <button
              type="button"
              aria-label="更多歌单操作"
              className="flex h-[34px] w-[34px] items-center justify-center rounded-full bg-[var(--mx-group-fill)] text-[var(--mx-muted)] hover:text-[var(--mx-text)]"
            >
              <MoreHorizontal size={16} />
            </button>
          </div>
        </div>
      </header>

      {error && (
        <div
          role="alert"
          className="mb-3 flex items-center justify-between gap-3 rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-2.5 text-[13px] text-[var(--mx-danger)]"
        >
          <span>{error}</span>
          <button
            type="button"
            onClick={() => void hydrateRange(visibleCount, 30)}
            className="shrink-0 rounded-full bg-[var(--mx-accent)] px-3.5 py-1 text-[12px] font-semibold text-white"
          >
            重试
          </button>
        </div>
      )}

      {warning && (
        <div className="mb-3 flex items-center justify-between gap-3 rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-2 text-[12.5px] text-[var(--mx-muted)]">
          <span>{warning}</span>
          <button
            type="button"
            onClick={() => void hydrateRange(visibleCount, 30)}
            className="shrink-0 font-medium text-[var(--mx-accent)] hover:underline"
          >
            重试本页
          </button>
        </div>
      )}

      {/* 原版 playlist.png：细横线下方无表头栏，直接排曲目行 */}
      <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
        {orderedIndices.map((rowIdx) => {
          const track = loadedMap.get(rowIdx) ?? null;
          const isUnavailable = unavailableSet.has(rowIdx) || track === null;
          const keyId = detail.trackIds[rowIdx] ?? track?.id ?? `row-${rowIdx}`;

          if (isUnavailable || !track) {
            return (
              <div
                key={`${keyId}@${rowIdx}`}
                className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left opacity-50"
              >
                <span className="tabular-nums w-6 shrink-0 text-center text-[12px] text-[var(--mx-muted)]">
                  {rowIdx + 1}
                </span>
                <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center rounded-[6px] bg-[var(--mx-group-fill)]">
                  <Music2 size={16} className="text-[var(--mx-muted)]" />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px] text-[var(--mx-muted)]">
                    歌曲暂不可用
                  </div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">
                    音源未返回元数据或版权受限
                  </div>
                </div>
              </div>
            );
          }

          const isActive = activeTrackId === track.id;
          return (
            <button
              key={`${keyId}@${rowIdx}`}
              type="button"
              onClick={() => playFromIndex(rowIdx)}
              className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left transition hover:bg-[var(--mx-group-fill)]"
            >
              <span
                className={`tabular-nums w-6 shrink-0 text-center text-[12px] font-semibold ${
                  isActive ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'
                }`}
              >
                {rowIdx + 1}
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
                    isActive ? 'font-semibold text-[var(--mx-accent)]' : 'text-[var(--mx-text)]'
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
          );
        })}

        {orderedIndices.length === 0 && (
          <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">
            此歌单暂无歌曲。
          </div>
        )}

        {canLoadMore && (
          <div className="mt-5 flex flex-wrap items-center justify-center gap-3">
            <button
              type="button"
              disabled={loadingMore}
              onClick={() => void hydrateRange(visibleCount, 30)}
              className="rounded-full bg-[var(--mx-group-fill)] px-6 py-2 text-[13px] font-medium hover:bg-[var(--mx-pill-active)] disabled:opacity-50"
            >
              {loadingMore
                ? '正在加载更多曲目…'
                : `加载更多（已显示 ${visibleCount} / ${totalTracks}）`}
            </button>
            {detail.trackIds.length > visibleCount + 30 && detail.supportsCatalogBatch && (
              <button
                type="button"
                disabled={loadingMore}
                onClick={() =>
                  void hydrateRange(Math.max(0, detail.trackIds.length - 30), 30, true)
                }
                className="rounded-full bg-[var(--mx-group-fill)] px-4 py-2 text-[12.5px] text-[var(--mx-muted)] hover:bg-[var(--mx-pill-active)] hover:text-[var(--mx-text)]"
              >
                加载歌单末段
              </button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

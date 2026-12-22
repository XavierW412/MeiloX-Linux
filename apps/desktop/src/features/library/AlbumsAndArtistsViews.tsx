import { useCallback, useEffect, useRef, useState } from 'react';
import { Disc3, ListPlus, Mic2, Music2, Play, RefreshCw, Shuffle, Star } from 'lucide-react';
import {
  type AlbumDetailSnapshotDto,
  type AlbumSummaryDto,
  type ArtistDetailSnapshotDto,
  type ArtistSummaryDto,
  getAlbumDetailIpc,
  getArtistDetailIpc,
  isCollectionSavedIpc,
  listFollowedArtistsIpc,
  listSavedAlbumsIpc,
  setCollectionSavedIpc,
} from '../../api/bridge';
import {
  type DetailStackEntry,
  dtoToUiTrack,
  usePlayerStore,
} from '../../stores/usePlayerStore';

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function AlbumsView() {
  const { sessions, localTracks, openLoginModal, pushDetail, playTrackList } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const accountKey =
    neteaseSession &&
    (neteaseSession.status === 'authenticated' || neteaseSession.status === 'offline_pending') &&
    neteaseSession.account
      ? `${neteaseSession.packageId}:${neteaseSession.account.accountId}:${neteaseSession.sessionEpoch}`
      : null;

  const [items, setItems] = useState<AlbumSummaryDto[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [nextOffset, setNextOffset] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const seqRef = useRef(0);

  const loadAlbums = useCallback(
    async (append: boolean) => {
      if (!accountKey) return;
      const seq = append ? seqRef.current : ++seqRef.current;
      setLoading(true);
      setError(null);
      try {
        const page = await listSavedAlbumsIpc({
          providerId: 'netease',
          offset: append ? nextOffset : 0,
          limit: 30,
          cursor: append ? nextCursor : null,
        });
        if (seq !== seqRef.current || !page) return;
        setItems((prev) => (append ? [...prev, ...page.items] : page.items));
        setHasMore(page.hasMore);
        setNextCursor(page.nextCursor ?? null);
        setNextOffset(page.nextOffset);
      } catch (err) {
        if (seq === seqRef.current) setError(String(err));
      } finally {
        if (seq === seqRef.current) setLoading(false);
      }
    },
    [accountKey, nextCursor, nextOffset],
  );

  useEffect(() => {
    seqRef.current += 1;
    setItems([]);
    setHasMore(false);
    setNextCursor(null);
    setNextOffset(0);
    setError(null);
    if (accountKey) {
      void loadAlbums(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [accountKey]);

  const localAlbumNames = Array.from(new Set(localTracks.map((t) => t.album)));

  return (
    <div className="flex flex-col gap-9">
      <section className="flex flex-col gap-3.5">
        <div className="flex items-center justify-between">
          <h2 className="text-[23px] font-bold">收藏专辑</h2>
          {accountKey && (
            <button
              type="button"
              disabled={loading}
              onClick={() => void loadAlbums(false)}
              className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-3 py-1 text-[12px] font-medium hover:bg-[var(--mx-pill-active)]"
            >
              <RefreshCw size={12} className={loading ? 'animate-spin' : ''} /> 刷新
            </button>
          )}
        </div>
        {!accountKey ? (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
            <span>登录网易云音乐后可同步收藏的云端专辑。</span>
            <button type="button" onClick={() => openLoginModal('albums')} className="action-button">
              登录网易云音乐
            </button>
          </div>
        ) : error ? (
          <div role="alert" className="flex items-center justify-between rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">
            <span>{error}</span>
            <button type="button" onClick={() => void loadAlbums(items.length > 0)} className="rounded-full bg-[var(--mx-accent)] px-3 py-1 text-[12px] font-semibold text-white">
              重试
            </button>
          </div>
        ) : loading && items.length === 0 ? (
          <div className="py-6 text-[13.5px] text-[var(--mx-muted)]">正在加载收藏专辑…</div>
        ) : items.length === 0 ? (
          <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
            暂无收藏的在线专辑。
          </div>
        ) : (
          <>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
              {items.map((alb) => (
                <button
                  key={alb.albumId}
                  type="button"
                  onClick={() =>
                    pushDetail({
                      kind: 'album',
                      providerId: alb.providerId,
                      contentId: alb.albumId,
                      title: alb.title,
                      artworkUri: alb.artworkUri ?? undefined,
                    })
                  }
                  className="group flex flex-col text-left"
                >
                  <div className="mb-2 flex aspect-square w-full items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                    {alb.artworkUri ? (
                      <img src={alb.artworkUri} alt={alb.title} className="h-full w-full object-cover transition group-hover:scale-[1.03]" />
                    ) : (
                      <Disc3 size={30} className="text-[var(--mx-muted)]" />
                    )}
                  </div>
                  <div className="truncate text-[14px] font-medium">{alb.title}</div>
                  <div className="truncate text-[12px] text-[var(--mx-muted)]">
                    {alb.artists.map((a) => a.name).join(', ') || '专辑'}
                  </div>
                </button>
              ))}
            </div>
            {hasMore && (
              <div className="flex justify-center">
                <button
                  type="button"
                  disabled={loading}
                  onClick={() => void loadAlbums(true)}
                  className="rounded-full bg-[var(--mx-group-fill)] px-5 py-1.5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
                >
                  {loading ? '正在加载…' : '加载更多专辑'}
                </button>
              </div>
            )}
          </>
        )}
      </section>

      <section className="flex flex-col gap-3.5">
        <h2 className="text-[23px] font-bold">本地专辑</h2>
        {localAlbumNames.length === 0 ? (
          <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
            导入本地音乐目录后将自动按专辑归类展示。
          </div>
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
            {localAlbumNames.map((album) => {
              const songs = localTracks.filter((t) => t.album === album);
              return (
                <button key={album} type="button" onClick={() => playTrackList(songs, 0)} className="group text-left">
                  <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                    {songs[0]?.artworkUri ? (
                      <img src={songs[0].artworkUri} alt="" className="h-full w-full object-cover" />
                    ) : (
                      <Music2 size={30} className="text-[var(--mx-muted)]" />
                    )}
                  </div>
                  <div className="truncate text-[14px] font-medium">{album}</div>
                  <div className="text-[12px] text-[var(--mx-muted)]">{songs.length} 首歌曲</div>
                </button>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}

export function ArtistsView() {
  const { sessions, openLoginModal, pushDetail } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const accountKey =
    neteaseSession &&
    (neteaseSession.status === 'authenticated' || neteaseSession.status === 'offline_pending') &&
    neteaseSession.account
      ? `${neteaseSession.packageId}:${neteaseSession.account.accountId}:${neteaseSession.sessionEpoch}`
      : null;

  const [items, setItems] = useState<ArtistSummaryDto[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [nextOffset, setNextOffset] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const seqRef = useRef(0);

  const loadArtists = useCallback(
    async (append: boolean) => {
      if (!accountKey) return;
      const seq = append ? seqRef.current : ++seqRef.current;
      setLoading(true);
      setError(null);
      try {
        const page = await listFollowedArtistsIpc({
          providerId: 'netease',
          offset: append ? nextOffset : 0,
          limit: 30,
          cursor: append ? nextCursor : null,
        });
        if (seq !== seqRef.current || !page) return;
        setItems((prev) => (append ? [...prev, ...page.items] : page.items));
        setHasMore(page.hasMore);
        setNextCursor(page.nextCursor ?? null);
        setNextOffset(page.nextOffset);
      } catch (err) {
        if (seq === seqRef.current) setError(String(err));
      } finally {
        if (seq === seqRef.current) setLoading(false);
      }
    },
    [accountKey, nextCursor, nextOffset],
  );

  useEffect(() => {
    seqRef.current += 1;
    setItems([]);
    setHasMore(false);
    setNextCursor(null);
    setNextOffset(0);
    setError(null);
    if (accountKey) void loadArtists(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [accountKey]);

  if (!accountKey) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Mic2 size={18} className="text-[var(--mx-accent)]" /> 关注歌手
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">登录网易云音乐后即可浏览已关注的歌手与热门作品。</p>
        <button type="button" onClick={() => openLoginModal('artists')} className="action-button">
          登录网易云音乐
        </button>
      </section>
    );
  }

  return (
    <div className="flex flex-col gap-5">
      <div className="flex justify-end">
        <button
          type="button"
          disabled={loading}
          onClick={() => void loadArtists(false)}
          className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-3.5 py-1.5 text-[12.5px] font-medium hover:bg-[var(--mx-pill-active)]"
        >
          <RefreshCw size={13} className={loading ? 'animate-spin' : ''} /> 刷新
        </button>
      </div>
      {error && (
        <div role="alert" className="flex items-center justify-between rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">
          <span>{error}</span>
          <button type="button" onClick={() => void loadArtists(items.length > 0)} className="rounded-full bg-[var(--mx-accent)] px-3 py-1 text-[12px] font-semibold text-white">
            重试
          </button>
        </div>
      )}
      {loading && items.length === 0 ? (
        <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载关注歌手…</div>
      ) : items.length === 0 && !error ? (
        <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-muted)]">
          暂未关注任何歌手。
        </div>
      ) : (
        <>
          {/* 原版规格：歌手卡片采用正圆头像 */}
          <div className="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-6">
            {items.map((art) => (
              <button
                key={art.artistId}
                type="button"
                onClick={() =>
                  pushDetail({
                    kind: 'artist',
                    providerId: art.providerId,
                    contentId: art.artistId,
                    title: art.name,
                    artworkUri: art.artworkUri ?? undefined,
                  })
                }
                className="group flex flex-col items-center text-center"
              >
                <div className="mb-2 flex aspect-square w-full items-center justify-center overflow-hidden rounded-full bg-[var(--mx-group-fill)]">
                  {art.artworkUri ? (
                    <img src={art.artworkUri} alt={art.name} className="h-full w-full object-cover transition group-hover:scale-[1.04]" />
                  ) : (
                    <Mic2 size={30} className="text-[var(--mx-muted)]" />
                  )}
                </div>
                <div className="w-full truncate text-[14px] font-medium">{art.name}</div>
                {art.albumCount != null && (
                  <div className="text-[12px] text-[var(--mx-muted)]">{art.albumCount} 张专辑</div>
                )}
              </button>
            ))}
          </div>
          {hasMore && (
            <div className="flex justify-center">
              <button
                type="button"
                disabled={loading}
                onClick={() => void loadArtists(true)}
                className="rounded-full bg-[var(--mx-group-fill)] px-5 py-1.5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
              >
                {loading ? '正在加载…' : '加载更多歌手'}
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}

export function AlbumDetailView({ entry }: { entry: DetailStackEntry }) {
  const { playTrackList, insertNextInQueue, pushDetail, reportError } = usePlayerStore();
  const [detail, setDetail] = useState<AlbumDetailSnapshotDto | null>(null);
  const [saved, setSaved] = useState(false);
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    void getAlbumDetailIpc(entry.providerId, entry.contentId)
      .then((snap) => {
        if (!cancelled) setDetail(snap);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    void isCollectionSavedIpc(entry.providerId, 'album', entry.contentId)
      .then((v) => { if (!cancelled) setSaved(v); })
      .catch(() => {});
    return () => { cancelled = true; };
  }, [entry.providerId, entry.contentId]);

  const toggleSave = async () => {
    if (saving) return;
    const next = !saved;
    setSaving(true);
    setSaved(next);
    try {
      const confirmed = await setCollectionSavedIpc(entry.providerId, 'album', entry.contentId, next);
      setSaved(confirmed);
    } catch (err) {
      setSaved(!next);
      reportError(err);
    } finally {
      setSaving(false);
    }
  };

  if (loading && !detail) {
    return <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载专辑「{entry.title}」…</div>;
  }
  if (error || !detail) {
    return (
      <div role="alert" className="rounded-[14px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-danger)]">
        无法加载专辑：{error ?? '暂无数据'}
      </div>
    );
  }

  const tracks = detail.tracks.map(dtoToUiTrack);

  return (
    <div className="flex flex-col px-2 sm:px-4">
      <header className="flex flex-col gap-6 pb-[34px] sm:flex-row sm:items-end">
        <div className="flex h-[200px] w-[200px] shrink-0 items-center justify-center overflow-hidden rounded-[10px] bg-[var(--mx-group-fill)]">
          {detail.album.artworkUri || entry.artworkUri ? (
            <img src={detail.album.artworkUri ?? entry.artworkUri} alt={detail.album.title} className="h-full w-full object-cover" />
          ) : (
            <Disc3 size={44} className="text-[var(--mx-muted)]" />
          )}
        </div>
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="text-[12px] font-medium text-[var(--mx-muted)]">专辑</span>
          <h1 className="mt-1 line-clamp-2 text-[28px] font-bold leading-[1.15]">{detail.album.title}</h1>
          <div className="mt-1.5 flex flex-wrap gap-2 text-[14px] font-semibold text-[var(--mx-accent)]">
            {detail.album.artists.map((a) => (
              <button
                key={a.artistId ?? a.name}
                type="button"
                disabled={!a.artistId}
                onClick={() =>
                  a.artistId &&
                  pushDetail({ kind: 'artist', providerId: entry.providerId, contentId: a.artistId, title: a.name })
                }
                className="hover:underline disabled:no-underline"
              >
                {a.name}
              </button>
            ))}
          </div>
          {detail.album.description && (
            <p className="mt-2 line-clamp-2 text-[12.5px] text-[var(--mx-muted)]">{detail.album.description}</p>
          )}
          <div className="mt-4 flex flex-wrap items-center gap-2.5">
            <button type="button" disabled={tracks.length === 0} onClick={() => playTrackList(tracks, 0)} className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-5 text-[13px] font-semibold text-white">
              <Play size={14} fill="currentColor" /> 播放
            </button>
            <button
              type="button"
              disabled={tracks.length === 0}
              onClick={() => playTrackList(tracks, Math.floor(Math.random() * tracks.length))}
              className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
            >
              <Shuffle size={14} /> 随机播放
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() => void toggleSave()}
              aria-label={saved ? '取消收藏专辑' : '收藏专辑'}
              className={`flex h-[34px] w-[34px] items-center justify-center rounded-full border border-[var(--mx-accent)]/60 ${
                saved ? 'bg-[var(--mx-accent)] text-white' : 'text-[var(--mx-accent)] hover:bg-[var(--mx-group-fill)]'
              }`}
            >
              <Star size={15} fill={saved ? 'currentColor' : 'none'} />
            </button>
          </div>
        </div>
      </header>

      <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
        {tracks.map((track, idx) => (
          <div key={`${track.id}@${idx}`} className="group flex items-center gap-2 rounded-[8px] px-3 py-2 hover:bg-[var(--mx-group-fill)]">
            <button type="button" onClick={() => playTrackList(tracks, idx)} className="flex min-w-0 flex-1 items-center gap-3 text-left">
              <span className="tabular-nums w-6 shrink-0 text-center text-[12px] font-semibold text-[var(--mx-muted)]">{idx + 1}</span>
              <div className="min-w-0 flex-1">
                <div className="truncate text-[13.5px]">{track.title}</div>
                <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
              </div>
              <span className="tabular-nums w-[42px] shrink-0 text-right text-[12px] text-[var(--mx-muted)]">
                {formatDuration(track.durationMs)}
              </span>
            </button>
            <button
              type="button"
              aria-label="下一首播放"
              onClick={() => insertNextInQueue(track)}
              className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--mx-muted)] opacity-0 hover:text-[var(--mx-text)] group-hover:opacity-100"
            >
              <ListPlus size={14} />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}

export function ArtistDetailView({ entry }: { entry: DetailStackEntry }) {
  const { playTrackList, pushDetail, reportError } = usePlayerStore();
  const [detail, setDetail] = useState<ArtistDetailSnapshotDto | null>(null);
  const [followed, setFollowed] = useState(false);
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    void getArtistDetailIpc(entry.providerId, entry.contentId)
      .then((snap) => { if (!cancelled) setDetail(snap); })
      .catch((err) => { if (!cancelled) setError(String(err)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    void isCollectionSavedIpc(entry.providerId, 'artist', entry.contentId)
      .then((v) => { if (!cancelled) setFollowed(v); })
      .catch(() => {});
    return () => { cancelled = true; };
  }, [entry.providerId, entry.contentId]);

  const toggleFollow = async () => {
    if (saving) return;
    const next = !followed;
    setSaving(true);
    setFollowed(next);
    try {
      const confirmed = await setCollectionSavedIpc(entry.providerId, 'artist', entry.contentId, next);
      setFollowed(confirmed);
    } catch (err) {
      setFollowed(!next);
      reportError(err);
    } finally {
      setSaving(false);
    }
  };

  if (loading && !detail) {
    return <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载歌手「{entry.title}」…</div>;
  }
  if (error || !detail) {
    return (
      <div role="alert" className="rounded-[14px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-danger)]">
        无法加载歌手详情：{error ?? '暂无数据'}
      </div>
    );
  }

  const topTracks = detail.topTracks.map(dtoToUiTrack);

  return (
    <div className="flex flex-col gap-8 px-2 sm:px-4">
      <header className="flex flex-col items-start gap-6 sm:flex-row sm:items-center">
        <div className="flex h-[160px] w-[160px] shrink-0 items-center justify-center overflow-hidden rounded-full bg-[var(--mx-group-fill)]">
          {detail.artist.artworkUri || entry.artworkUri ? (
            <img src={detail.artist.artworkUri ?? entry.artworkUri} alt={detail.artist.name} className="h-full w-full object-cover" />
          ) : (
            <Mic2 size={44} className="text-[var(--mx-muted)]" />
          )}
        </div>
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="text-[12px] font-medium text-[var(--mx-muted)]">歌手</span>
          <h1 className="mt-1 text-[32px] font-bold leading-tight">{detail.artist.name}</h1>
          {detail.artist.description && (
            <p className="mt-2 line-clamp-2 text-[12.5px] text-[var(--mx-muted)]">{detail.artist.description}</p>
          )}
          <div className="mt-4 flex items-center gap-2.5">
            <button type="button" disabled={topTracks.length === 0} onClick={() => playTrackList(topTracks, 0)} className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-5 text-[13px] font-semibold text-white">
              <Play size={14} fill="currentColor" /> 播放热门歌曲
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() => void toggleFollow()}
              className={`h-[34px] rounded-full px-5 text-[13px] font-medium ${
                followed
                  ? 'bg-[var(--mx-group-fill)] text-[var(--mx-text)]'
                  : 'border border-[var(--mx-accent)] text-[var(--mx-accent)]'
              }`}
            >
              {followed ? '已关注' : '关注歌手'}
            </button>
          </div>
        </div>
      </header>

      {topTracks.length > 0 && (
        <section>
          <h2 className="mb-3 text-[20px] font-bold">热门歌曲</h2>
          <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
            {topTracks.slice(0, 15).map((track, idx) => (
              <button
                key={`${track.id}@${idx}`}
                type="button"
                onClick={() => playTrackList(topTracks, idx)}
                className="flex items-center gap-3 rounded-[8px] px-3 py-2 text-left hover:bg-[var(--mx-group-fill)]"
              >
                <span className="tabular-nums w-6 text-center text-[12px] font-semibold text-[var(--mx-muted)]">{idx + 1}</span>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px]">{track.title}</div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.album}</div>
                </div>
                <span className="tabular-nums text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
              </button>
            ))}
          </div>
        </section>
      )}

      {detail.albums.length > 0 && (
        <section>
          <h2 className="mb-3 text-[20px] font-bold">专辑</h2>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-6">
            {detail.albums.map((alb) => (
              <button
                key={alb.albumId}
                type="button"
                onClick={() =>
                  pushDetail({
                    kind: 'album',
                    providerId: alb.providerId,
                    contentId: alb.albumId,
                    title: alb.title,
                    artworkUri: alb.artworkUri ?? undefined,
                  })
                }
                className="group text-left"
              >
                <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                  {alb.artworkUri ? (
                    <img src={alb.artworkUri} alt={alb.title} className="h-full w-full object-cover" />
                  ) : (
                    <Disc3 size={28} className="text-[var(--mx-muted)]" />
                  )}
                </div>
                <div className="truncate text-[14px] font-medium">{alb.title}</div>
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

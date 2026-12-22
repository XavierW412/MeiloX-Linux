import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Calendar,
  Compass,
  FolderOpen,
  Heart,
  Music2,
  Play,
  Radio,
  RefreshCw,
  Shuffle,
  Sparkles,
} from 'lucide-react';
import {
  type DailyRecommendationsPageDto,
  type FeedCardItemDto,
  type FeedPageDto,
  getDailySongsIpc,
  getDiscoverFeedIpc,
  getDiscoveryToplistsIpc,
  getHomeFeedIpc,
  getIntelligenceTracksIpc,
  getPersonalRadioIpc,
  listLikedTracksIpc,
  type PlaylistSummaryDto,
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

export function HomeView() {
  const {
    sessions,
    localTracks,
    tracks: queueTracks,
    currentIndex,
    openLoginModal,
    setRoute,
    pushDetail,
    playTrackList,
    selectTrack,
    reportError,
  } = usePlayerStore();

  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isNeteaseLoggedIn =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    neteaseSession.account != null;
  const accountKey = isNeteaseLoggedIn
    ? `${neteaseSession.packageId}:${neteaseSession.account!.accountId}:${neteaseSession.sessionEpoch}`
    : null;

  const [feed, setFeed] = useState<FeedPageDto | null>(null);
  const [loadingFeed, setLoadingFeed] = useState(false);
  const [feedError, setFeedError] = useState<string | null>(null);
  const [quickBusy, setQuickBusy] = useState<string | null>(null);
  const seqRef = useRef(0);

  const loadHomeFeed = useCallback(
    async (refresh = false) => {
      if (!accountKey) return;
      const seq = ++seqRef.current;
      setLoadingFeed(true);
      setFeedError(null);
      try {
        const res = await getHomeFeedIpc('netease', refresh);
        if (seq === seqRef.current) setFeed(res);
      } catch (err) {
        if (seq === seqRef.current) setFeedError(String(err));
      } finally {
        if (seq === seqRef.current) setLoadingFeed(false);
      }
    },
    [accountKey],
  );

  useEffect(() => {
    seqRef.current += 1;
    setFeed(null);
    setFeedError(null);
    if (accountKey) void loadHomeFeed(false);
  }, [accountKey, loadHomeFeed]);

  const handlePersonalRadio = async () => {
    if (quickBusy) return;
    setQuickBusy('radio');
    try {
      const tracks = await getPersonalRadioIpc('netease');
      if (tracks.length === 0) {
        reportError('私人漫游暂未返回可播放曲目，请稍后重试');
      } else {
        playTrackList(tracks.map(dtoToUiTrack), 0);
      }
    } catch (err) {
      reportError(err);
    } finally {
      setQuickBusy(null);
    }
  };

  const handleHeartbeatMode = async () => {
    if (quickBusy) return;
    setQuickBusy('heartbeat');
    try {
      const liked = await listLikedTracksIpc({ providerId: 'netease', offset: 0, limit: 1 });
      const seedTrackId = liked?.items[0]?.trackId ?? liked?.trackIds[0];
      const seedPlaylistId = liked?.playlist?.playlistId;
      if (!seedTrackId || !seedPlaylistId) {
        reportError('心动模式需要至少一首“我喜欢的音乐”作为种子曲目');
        return;
      }
      const tracks = await getIntelligenceTracksIpc('netease', seedTrackId, seedPlaylistId);
      if (tracks.length === 0) {
        reportError('心动模式暂未返回曲目，请稍后重试');
      } else {
        playTrackList(tracks.map(dtoToUiTrack), 0);
      }
    } catch (err) {
      reportError(err);
    } finally {
      setQuickBusy(null);
    }
  };

  const handleCardOpen = (card: FeedCardItemDto) => {
    if (card.targetKind === 'playlist') {
      pushDetail({
        kind: 'playlist',
        providerId: card.providerId,
        contentId: card.contentId,
        title: card.title,
        artworkUri: card.artworkUri ?? undefined,
      });
    } else if (card.targetKind === 'album') {
      pushDetail({
        kind: 'album',
        providerId: card.providerId,
        contentId: card.contentId,
        title: card.title,
        artworkUri: card.artworkUri ?? undefined,
      });
    } else if (card.targetKind === 'artist') {
      pushDetail({
        kind: 'artist',
        providerId: card.providerId,
        contentId: card.contentId,
        title: card.title,
        artworkUri: card.artworkUri ?? undefined,
      });
    } else if (card.targetKind === 'track' && card.track) {
      playTrackList([dtoToUiTrack(card.track)], 0);
    }
  };

  const currentTrack = queueTracks[currentIndex];

  return (
    <div className="flex flex-col gap-8">
      {!isNeteaseLoggedIn ? (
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
      ) : (
        <>
          {/* 原版 home.png：专属精选推荐（3:4 竖卡：每日推荐、心动模式、私人漫游） */}
          <section>
            <div className="mb-3.5 flex items-center justify-between">
              <h2 className="text-[23px] font-bold">专属精选推荐</h2>
              <button
                type="button"
                disabled={loadingFeed}
                onClick={() => void loadHomeFeed(true)}
                className="inline-flex items-center gap-1 text-[13px] font-medium text-[var(--mx-accent)]"
              >
                <RefreshCw size={13} className={loadingFeed ? 'animate-spin' : ''} /> 刷新推荐
              </button>
            </div>
            <div className="grid grid-cols-1 gap-5 sm:grid-cols-3">
              <button
                type="button"
                onClick={() =>
                  pushDetail({
                    kind: 'daily',
                    providerId: 'netease',
                    contentId: 'daily-songs',
                    title: '每日推荐',
                  })
                }
                className="group relative flex aspect-[3/4] max-h-[290px] w-full flex-col justify-between overflow-hidden rounded-[15px] p-6 text-left text-white transition duration-150 hover:scale-[1.012]"
                style={{ background: 'linear-gradient(155deg, #2d3e9e 0%, #1d7a8a 100%)' }}
              >
                <Calendar
                  size={120}
                  className="pointer-events-none absolute -right-4 top-8 text-white/20"
                />
                <span className="self-end text-[12px] font-semibold tracking-wide text-white/85">
                  ♪ MeloX
                </span>
                <div className="relative z-10">
                  <div className="text-[13px] text-white/80">根据你的口味每日更新</div>
                  <div className="mt-1 text-[25px] font-bold leading-tight">每日推荐</div>
                  <div className="mt-1 line-clamp-2 text-[13px] text-white/75">
                    精选适合今天心情的云端歌曲列表
                  </div>
                </div>
              </button>

              <button
                type="button"
                disabled={quickBusy !== null}
                onClick={() => void handleHeartbeatMode()}
                className="group relative flex aspect-[3/4] max-h-[290px] w-full flex-col justify-between overflow-hidden rounded-[15px] p-6 text-left text-white transition duration-150 hover:scale-[1.012] disabled:opacity-70"
                style={{ background: 'linear-gradient(155deg, #e53935 0%, #ff7043 100%)' }}
              >
                <Heart
                  size={120}
                  className="pointer-events-none absolute -right-4 top-8 text-white/20"
                />
                <span className="self-end text-[12px] font-semibold tracking-wide text-white/85">
                  ♪ MeloX
                </span>
                <div className="relative z-10">
                  <div className="text-[13px] text-white/80">围绕喜欢歌曲智能扩展</div>
                  <div className="mt-1 text-[25px] font-bold leading-tight">
                    {quickBusy === 'heartbeat' ? '正在启动…' : '心动模式'}
                  </div>
                  <div className="mt-1 line-clamp-2 text-[13px] text-white/75">
                    从“我喜欢的音乐”延展相似风格曲目
                  </div>
                </div>
              </button>

              <button
                type="button"
                disabled={quickBusy !== null}
                onClick={() => void handlePersonalRadio()}
                className="group relative flex aspect-[3/4] max-h-[290px] w-full flex-col justify-between overflow-hidden rounded-[15px] p-6 text-left text-white transition duration-150 hover:scale-[1.012] disabled:opacity-70"
                style={{ background: 'linear-gradient(155deg, #27272a 0%, #52525b 100%)' }}
              >
                <Radio
                  size={120}
                  className="pointer-events-none absolute -right-4 top-8 text-white/20"
                />
                <span className="self-end text-[12px] font-semibold tracking-wide text-white/85">
                  ♪ MeloX
                </span>
                <div className="relative z-10">
                  <div className="text-[13px] text-white/80">无限流个性电台</div>
                  <div className="mt-1 text-[25px] font-bold leading-tight">
                    {quickBusy === 'radio' ? '正在启动…' : '私人漫游'}
                  </div>
                  <div className="mt-1 line-clamp-2 text-[13px] text-white/75">
                    随心切歌，自动续播专属推荐流
                  </div>
                </div>
              </button>
            </div>
          </section>

          {feedError && (
            <div role="alert" className="flex items-center justify-between rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">
              <span>首页推荐加载失败：{feedError}</span>
              <button type="button" onClick={() => void loadHomeFeed(true)} className="rounded-full bg-[var(--mx-accent)] px-3 py-1 text-[12px] font-semibold text-white">
                重试
              </button>
            </div>
          )}

          {feed?.sections.map((section) => (
            <section key={section.id}>
              <h2 className="mb-3.5 text-[23px] font-bold">{section.title || '推荐内容'}</h2>
              <div className="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-6">
                {section.cards.map((card) => (
                  <button
                    key={card.id}
                    type="button"
                    onClick={() => handleCardOpen(card)}
                    className="group flex flex-col text-left"
                  >
                    <div
                      className={`relative mb-2 flex aspect-square w-full items-center justify-center overflow-hidden bg-[var(--mx-group-fill)] ${
                        card.targetKind === 'artist' ? 'rounded-full' : 'rounded-[10px]'
                      }`}
                    >
                      {card.artworkUri ? (
                        <img
                          src={card.artworkUri}
                          alt={card.title}
                          className="h-full w-full object-cover transition duration-200 group-hover:scale-[1.03]"
                        />
                      ) : (
                        <Music2 size={30} className="text-[var(--mx-muted)]" />
                      )}
                      {section.layout === 'hero' && (
                        <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 via-black/30 to-transparent p-3 text-white">
                          <div className="line-clamp-2 text-[15px] font-bold leading-snug">{card.title}</div>
                          {card.subtitle && <div className="mt-0.5 truncate text-[12px] text-white/75">{card.subtitle}</div>}
                        </div>
                      )}
                    </div>
                    {section.layout !== 'hero' && (
                      <>
                        <div className="truncate text-[14px] font-medium">{card.title}</div>
                        {card.subtitle && (
                          <div className="truncate text-[12px] text-[var(--mx-muted)]">{card.subtitle}</div>
                        )}
                      </>
                    )}
                  </button>
                ))}
              </div>
            </section>
          ))}
        </>
      )}

      <section>
        <div className="mb-3.5 flex items-center justify-between">
          <h2 className="text-[23px] font-bold">本地曲库</h2>
          <button type="button" onClick={() => setRoute('local')} className="text-[13px] font-medium text-[var(--mx-accent)]">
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
              <button
                key={track.id}
                type="button"
                onClick={() => playTrackList(localTracks, idx)}
                className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left transition hover:bg-[var(--mx-group-fill)]"
              >
                <span className={`tabular-nums w-6 text-center text-[12px] font-semibold ${currentTrack?.id === track.id ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'}`}>
                  {idx + 1}
                </span>
                <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center overflow-hidden rounded-[6px] bg-[var(--mx-group-fill)]">
                  {track.artworkUri ? <img src={track.artworkUri} alt="" className="h-full w-full object-cover" /> : <Music2 size={16} className="text-[var(--mx-muted)]" />}
                </div>
                <div className="min-w-0 flex-1">
                  <div className={`truncate text-[13.5px] ${currentTrack?.id === track.id ? 'font-semibold text-[var(--mx-accent)]' : ''}`}>{track.title}</div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
                </div>
                <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
                <Play size={14} className="shrink-0 text-[var(--mx-muted)] opacity-60" />
              </button>
            ))}
          </div>
        )}
      </section>

      {queueTracks.length > 0 && (
        <section>
          <h2 className="mb-3.5 text-[23px] font-bold">正在播放队列</h2>
          <div className="flex flex-col">
            {queueTracks.slice(0, 8).map((track, idx) => (
              <button
                key={`${track.id}-${idx}`}
                type="button"
                onClick={() => selectTrack(idx)}
                className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left transition hover:bg-[var(--mx-group-fill)]"
              >
                <span className={`tabular-nums w-6 text-center text-[12px] font-semibold ${idx === currentIndex ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-muted)]'}`}>
                  {idx + 1}
                </span>
                <div className="min-w-0 flex-1">
                  <div className={`truncate text-[13.5px] ${idx === currentIndex ? 'font-semibold text-[var(--mx-accent)]' : ''}`}>{track.title}</div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
                </div>
                <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

export function DailySongsDetailView({ entry }: { entry: DetailStackEntry }) {
  const { playTrackList } = usePlayerStore();
  const [data, setData] = useState<DailyRecommendationsPageDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    void getDailySongsIpc(entry.providerId)
      .then((res) => { if (!cancelled) setData(res); })
      .catch((err) => { if (!cancelled) setError(String(err)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [entry.providerId]);

  if (loading) return <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载每日推荐…</div>;
  if (error || !data) {
    return (
      <div role="alert" className="rounded-[14px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-danger)]">
        无法加载每日推荐：{error ?? '请先登录网易云音乐'}
      </div>
    );
  }

  const tracks = data.tracks.map(dtoToUiTrack);

  return (
    <div className="flex flex-col gap-5 px-2 sm:px-4">
      <header className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2 text-[28px] font-bold">
            <Sparkles size={22} className="text-[var(--mx-accent)]" /> {data.title}
          </div>
          {data.description && <p className="mt-1 text-[13px] text-[var(--mx-muted)]">{data.description}</p>}
        </div>
        <div className="flex items-center gap-2.5">
          <button type="button" disabled={tracks.length === 0} onClick={() => playTrackList(tracks, 0)} className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-5 text-[13px] font-semibold text-white">
            <Play size={14} fill="currentColor" /> 播放全部
          </button>
          <button
            type="button"
            disabled={tracks.length === 0}
            onClick={() => playTrackList(tracks, Math.floor(Math.random() * tracks.length))}
            className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
          >
            <Shuffle size={14} /> 随机播放
          </button>
        </div>
      </header>
      <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
        {tracks.map((track, idx) => {
          const reason = track.raw ? data.reasons[track.raw.trackId] : undefined;
          return (
            <button
              key={`${track.id}@${idx}`}
              type="button"
              onClick={() => playTrackList(tracks, idx)}
              className="flex w-full items-center gap-3 rounded-[8px] px-3 py-2 text-left hover:bg-[var(--mx-group-fill)]"
            >
              <span className="tabular-nums w-6 text-center text-[12px] font-semibold text-[var(--mx-muted)]">{idx + 1}</span>
              <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center overflow-hidden rounded-[6px] bg-[var(--mx-group-fill)]">
                {track.artworkUri ? <img src={track.artworkUri} alt="" className="h-full w-full object-cover" /> : <Music2 size={16} className="text-[var(--mx-muted)]" />}
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="truncate text-[13.5px]">{track.title}</span>
                  {reason && (
                    <span className="shrink-0 rounded bg-[var(--mx-accent)]/15 px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--mx-accent)]">
                      {reason}
                    </span>
                  )}
                </div>
                <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
              </div>
              <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}

export function DiscoverView() {
  const { installedSources, openLoginModal, pushDetail, playTrackList } = usePlayerStore();
  const neteaseEnabled = installedSources.some((s) => s.providerId === 'netease' && s.enabled);

  const [feed, setFeed] = useState<FeedPageDto | null>(null);
  const [toplists, setToplists] = useState<PlaylistSummaryDto[]>([]);
  const [selectedCategory, setSelectedCategory] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadDiscover = useCallback(
    async (categoryId: string | null) => {
      if (!neteaseEnabled) return;
      setLoading(true);
      setError(null);
      try {
        const [disc, charts] = await Promise.allSettled([
          getDiscoverFeedIpc('netease', categoryId),
          getDiscoveryToplistsIpc('netease'),
        ]);
        if (disc.status === 'fulfilled' && disc.value) setFeed(disc.value);
        if (charts.status === 'fulfilled') setToplists(charts.value);
        if (disc.status === 'rejected' && charts.status === 'rejected') {
          setError(String(disc.reason));
        }
      } finally {
        setLoading(false);
      }
    },
    [neteaseEnabled],
  );

  useEffect(() => {
    void loadDiscover(selectedCategory);
  }, [loadDiscover, selectedCategory]);

  if (!neteaseEnabled) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Compass size={18} className="text-[var(--mx-accent)]" /> 探索新发现与排行榜
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">
          获取官方网易云音源后即可浏览新歌、分类歌单与官方排行榜。
        </p>
        <button type="button" onClick={() => openLoginModal('discover')} className="action-button">
          获取官方网易云音源
        </button>
      </section>
    );
  }

  return (
    <div className="flex flex-col gap-9">
      {feed && feed.categories.length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setSelectedCategory(null)}
            className={`rounded-full px-3.5 py-1 text-[12.5px] font-medium ${
              selectedCategory === null
                ? 'bg-[var(--mx-accent)] text-white'
                : 'bg-[var(--mx-group-fill)] text-[var(--mx-muted)] hover:text-[var(--mx-text)]'
            }`}
          >
            全部
          </button>
          {feed.categories.slice(0, 12).map((cat) => (
            <button
              key={cat.id}
              type="button"
              onClick={() => setSelectedCategory(cat.id)}
              className={`rounded-full px-3.5 py-1 text-[12.5px] font-medium ${
                selectedCategory === cat.id
                  ? 'bg-[var(--mx-accent)] text-white'
                  : 'bg-[var(--mx-group-fill)] text-[var(--mx-muted)] hover:text-[var(--mx-text)]'
              }`}
            >
              {cat.title}
            </button>
          ))}
        </div>
      )}

      {error && (
        <div role="alert" className="flex items-center justify-between rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">
          <span>发现页加载失败：{error}</span>
          <button type="button" onClick={() => void loadDiscover(selectedCategory)} className="rounded-full bg-[var(--mx-accent)] px-3 py-1 text-[12px] font-semibold text-white">
            重试
          </button>
        </div>
      )}

      {loading && !feed && toplists.length === 0 && (
        <div className="py-12 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载发现内容…</div>
      )}

      {feed?.sections.map((section) => (
        <section key={section.id}>
          <h2 className="mb-3.5 text-[23px] font-bold">{section.title}</h2>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
            {section.cards.slice(0, 18).map((card) => (
              <button
                key={card.id}
                type="button"
                onClick={() => {
                  if (card.targetKind === 'track' && card.track) {
                    playTrackList([dtoToUiTrack(card.track)], 0);
                  } else if (card.targetKind === 'playlist' || card.targetKind === 'album' || card.targetKind === 'artist') {
                    pushDetail({
                      kind: card.targetKind,
                      providerId: card.providerId,
                      contentId: card.contentId,
                      title: card.title,
                      artworkUri: card.artworkUri ?? undefined,
                    });
                  }
                }}
                className="group flex flex-col text-left"
              >
                <div className={`mb-2 flex aspect-square w-full items-center justify-center overflow-hidden bg-[var(--mx-group-fill)] ${card.targetKind === 'artist' ? 'rounded-full' : 'rounded-[9px]'}`}>
                  {card.artworkUri ? <img src={card.artworkUri} alt={card.title} className="h-full w-full object-cover transition group-hover:scale-[1.03]" /> : <Music2 size={28} className="text-[var(--mx-muted)]" />}
                </div>
                <div className="truncate text-[14px] font-medium">{card.title}</div>
                {card.subtitle && <div className="truncate text-[12px] text-[var(--mx-muted)]">{card.subtitle}</div>}
              </button>
            ))}
          </div>
        </section>
      ))}

      {toplists.length > 0 && (
        <section>
          <h2 className="mb-3.5 text-[23px] font-bold">官方排行榜</h2>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
            {toplists.slice(0, 24).map((chart) => (
              <button
                key={chart.playlistId}
                type="button"
                onClick={() =>
                  pushDetail({
                    kind: 'playlist',
                    providerId: chart.providerId,
                    contentId: chart.playlistId,
                    title: chart.title,
                    artworkUri: chart.artworkUri ?? undefined,
                  })
                }
                className="group flex flex-col text-left"
              >
                <div className="mb-2 flex aspect-square w-full items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                  {chart.artworkUri ? <img src={chart.artworkUri} alt={chart.title} className="h-full w-full object-cover transition group-hover:scale-[1.03]" /> : <Music2 size={28} className="text-[var(--mx-muted)]" />}
                </div>
                <div className="truncate text-[14px] font-medium">{chart.title}</div>
                {chart.description && <div className="truncate text-[12px] text-[var(--mx-muted)]">{chart.description}</div>}
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

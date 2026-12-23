import { useCallback, useEffect, useState } from 'react';
import { Clock, Music2, Play, Podcast, Radio, RefreshCw } from 'lucide-react';
import {
  getListeningStatsIpc,
  getPodcastDetailIpc,
  getPodcastHomeIpc,
  getRecentSongsIpc,
  getSubscribedPodcastsIpc,
  type ListeningStatsSummaryDto,
  type PodcastDetailDataDto,
  type PodcastHomeDataDto,
  type PodcastProgramItemDto,
  type PodcastSummaryDto,
  type RecentSongRecordDto,
  setPodcastSubscribedIpc,
} from '../../api/bridge';
import { LiquidSwitch } from '../../design-system/Controls';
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

export function RecentView() {
  const {
    sessions,
    localRecentTracks,
    reportHistoryEnabled,
    toggleReportHistory,
    openLoginModal,
    playTrackList,
  } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isLoggedIn =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    neteaseSession.account != null;

  const [cloudRecent, setCloudRecent] = useState<RecentSongRecordDto[]>([]);
  const [stats, setStats] = useState<ListeningStatsSummaryDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadCloud = useCallback(async () => {
    if (!isLoggedIn) return;
    setLoading(true);
    setError(null);
    try {
      const [songs, report] = await Promise.allSettled([
        getRecentSongsIpc('netease', 50),
        getListeningStatsIpc('netease', 'Week'),
      ]);
      if (songs.status === 'fulfilled') setCloudRecent(songs.value);
      else setError(String(songs.reason));
      if (report.status === 'fulfilled') setStats(report.value);
    } finally {
      setLoading(false);
    }
  }, [isLoggedIn]);

  useEffect(() => {
    setCloudRecent([]);
    setStats(null);
    if (isLoggedIn) void loadCloud();
  }, [isLoggedIn, loadCloud]);

  const cloudTracks = cloudRecent.map((r) => dtoToUiTrack(r.track));

  return (
    <div className="flex flex-col gap-8">
      <section className="flex flex-wrap items-center justify-between gap-3 rounded-[14px] bg-[var(--mx-group-fill)] px-5 py-3.5 text-[13px]">
        <div className="flex items-center gap-3">
          <Clock size={16} className="text-[var(--mx-accent)]" />
          <span>
            {stats
              ? `本周累计收听 ${stats.totalMinutes} 分钟 · 活跃 ${stats.listenedDays} 天`
              : '区分本地播放历史与云端最近播放记录'}
          </span>
        </div>
        <label className="flex cursor-pointer items-center gap-2.5 text-[12.5px] text-[var(--mx-muted)]">
          <span>允许上报云端播放时长</span>
          <LiquidSwitch checked={reportHistoryEnabled} onChange={toggleReportHistory} />
        </label>
      </section>

      <section>
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-[22px] font-bold">云端最近播放</h2>
          {isLoggedIn && (
            <button
              type="button"
              disabled={loading}
              onClick={() => void loadCloud()}
              className="inline-flex items-center gap-1 rounded-full bg-[var(--mx-group-fill)] px-3 py-1 text-[12px]"
            >
              <RefreshCw size={12} className={loading ? 'animate-spin' : ''} /> 刷新
            </button>
          )}
        </div>
        {!isLoggedIn ? (
          <div className="flex items-center justify-between rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
            <span>登录网易云音乐后可同步云端最近播放与听歌统计。</span>
            <button type="button" onClick={() => openLoginModal('recent')} className="action-button">
              登录网易云音乐
            </button>
          </div>
        ) : error ? (
          <div role="alert" className="rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">
            {error}
          </div>
        ) : cloudTracks.length === 0 ? (
          <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
            {loading ? '正在加载云端播放记录…' : '暂无云端最近播放记录。'}
          </div>
        ) : (
          <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
            {cloudTracks.map((track, idx) => (
              <button
                key={`cloud:${track.id}@${idx}`}
                type="button"
                onClick={() => playTrackList(cloudTracks, idx)}
                className="flex items-center gap-3 rounded-[8px] px-3 py-2 text-left hover:bg-[var(--mx-group-fill)]"
              >
                <span className="tabular-nums w-6 text-center text-[12px] text-[var(--mx-muted)]">{idx + 1}</span>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px]">{track.title}</div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
                </div>
                {cloudRecent[idx]?.playCount != null && (
                  <span className="tabular-nums text-[12px] text-[var(--mx-muted)]">{cloudRecent[idx].playCount} 次</span>
                )}
                <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
              </button>
            ))}
          </div>
        )}
      </section>

      <section>
        <h2 className="mb-3 text-[22px] font-bold">本地最近播放</h2>
        {localRecentTracks.length === 0 ? (
          <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-5 text-[13.5px] text-[var(--mx-muted)]">
            本会话尚未播放本地音乐。
          </div>
        ) : (
          <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
            {localRecentTracks.map((track, idx) => (
              <button
                key={`local:${track.id}@${idx}`}
                type="button"
                onClick={() => playTrackList(localRecentTracks, idx)}
                className="flex items-center gap-3 rounded-[8px] px-3 py-2 text-left hover:bg-[var(--mx-group-fill)]"
              >
                <span className="tabular-nums w-6 text-center text-[12px] text-[var(--mx-muted)]">{idx + 1}</span>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px]">{track.title}</div>
                  <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
                </div>
                <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
              </button>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

export function RadioView() {
  const { installedSources, openLoginModal, pushDetail } = usePlayerStore();
  const neteaseEnabled = installedSources.some((s) => s.providerId === 'netease' && s.enabled);
  const [home, setHome] = useState<PodcastHomeDataDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!neteaseEnabled) return;
    let cancelled = false;
    setLoading(true);
    setError(null);
    void getPodcastHomeIpc('netease')
      .then((res) => { if (!cancelled) setHome(res); })
      .catch((err) => { if (!cancelled) setError(String(err)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [neteaseEnabled]);

  if (!neteaseEnabled) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Radio size={18} className="text-[var(--mx-accent)]" /> 广播与播客发现
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">启用官方网易云音源后即可浏览精选电台与播客节目。</p>
        <button type="button" onClick={() => openLoginModal('radio')} className="action-button">
          获取官方网易云音源
        </button>
      </section>
    );
  }

  const renderGrid = (title: string, items: PodcastSummaryDto[]) =>
    items.length > 0 && (
      <section>
        <h2 className="mb-3.5 text-[22px] font-bold">{title}</h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
          {items.map((p) => (
            <button
              key={p.podcastId}
              type="button"
              onClick={() => pushDetail({ kind: 'podcast', providerId: p.providerId, contentId: p.podcastId, title: p.name, artworkUri: p.artworkUri ?? undefined })}
              className="group flex flex-col text-left"
            >
              <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                {p.artworkUri ? <img src={p.artworkUri} alt={p.name} className="h-full w-full object-cover" /> : <Podcast size={28} className="text-[var(--mx-muted)]" />}
              </div>
              <div className="truncate text-[14px] font-medium">{p.name}</div>
              <div className="truncate text-[12px] text-[var(--mx-muted)]">{p.hostName ?? p.category ?? `${p.programCount} 期`}</div>
            </button>
          ))}
        </div>
      </section>
    );

  return (
    <div className="flex flex-col gap-8">
      {error && <div role="alert" className="rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">{error}</div>}
      {loading && !home ? (
        <div className="py-12 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载播客发现…</div>
      ) : (
        <>
          {renderGrid('精选播客', home?.featured ?? [])}
          {renderGrid('个性推荐播客', home?.personalized ?? [])}
          {!loading && !error && (home?.featured.length ?? 0) === 0 && (home?.personalized.length ?? 0) === 0 && (
            <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-muted)]">暂无可展示的播客推荐。</div>
          )}
        </>
      )}
    </div>
  );
}

export function PodcastsView() {
  const { sessions, openLoginModal, pushDetail } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isLoggedIn =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    neteaseSession.account != null;
  const [items, setItems] = useState<PodcastSummaryDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setItems([]);
    if (!isLoggedIn) return;
    let cancelled = false;
    setLoading(true);
    setError(null);
    void getSubscribedPodcastsIpc('netease')
      .then((list) => { if (!cancelled) setItems(list); })
      .catch((err) => { if (!cancelled) setError(String(err)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [isLoggedIn]);

  if (!isLoggedIn) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Podcast size={18} className="text-[var(--mx-accent)]" /> 订阅播客
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">登录网易云音乐后即可查看并续播你订阅的播客。</p>
        <button type="button" onClick={() => openLoginModal('podcasts')} className="action-button">
          登录网易云音乐
        </button>
      </section>
    );
  }

  return (
    <div className="flex flex-col gap-5">
      {error && <div role="alert" className="rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">{error}</div>}
      {loading ? (
        <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载订阅播客…</div>
      ) : items.length === 0 ? (
        <div className="rounded-[12px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-muted)]">暂无已订阅的播客，去“广播”页发现感兴趣的节目吧。</div>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
          {items.map((p) => (
            <button
              key={p.podcastId}
              type="button"
              onClick={() => pushDetail({ kind: 'podcast', providerId: p.providerId, contentId: p.podcastId, title: p.name, artworkUri: p.artworkUri ?? undefined })}
              className="group flex flex-col text-left"
            >
              <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                {p.artworkUri ? <img src={p.artworkUri} alt={p.name} className="h-full w-full object-cover" /> : <Podcast size={28} className="text-[var(--mx-muted)]" />}
              </div>
              <div className="truncate text-[14px] font-medium">{p.name}</div>
              <div className="truncate text-[12px] text-[var(--mx-muted)]">{p.programCount} 期节目</div>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function programToUiTrack(prog: PodcastProgramItemDto): UiTrack {
  const trackId = prog.mainSongId ?? prog.programId;
  return dtoToUiTrack({
    providerId: prog.providerId,
    trackId,
    title: prog.title,
    artists: [{ name: prog.podcastName || '播客节目' }],
    album: { title: prog.podcastName || '播客' },
    durationMs: prog.durationMs,
    artworkUri: prog.artworkUri ?? undefined,
    explicit: false,
  });
}

export function PodcastDetailView({ entry }: { entry: DetailStackEntry }) {
  const { playTrackList, reportError } = usePlayerStore();
  const [detail, setDetail] = useState<PodcastDetailDataDto | null>(null);
  const [subscribed, setSubscribed] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    void getPodcastDetailIpc(entry.providerId, entry.contentId)
      .then((res) => {
        if (!cancelled && res) {
          setDetail(res);
          setSubscribed(res.podcast.isSubscribed);
        }
      })
      .catch((err) => { if (!cancelled) setError(String(err)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [entry.providerId, entry.contentId]);

  const toggleSub = async () => {
    if (!detail) return;
    const next = !subscribed;
    setSubscribed(next);
    try {
      await setPodcastSubscribedIpc(detail.podcast.providerId, detail.podcast.podcastId, next);
    } catch (err) {
      setSubscribed(!next);
      reportError(err);
    }
  };

  if (loading && !detail) return <div className="py-16 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载播客详情…</div>;
  if (error || !detail) {
    return <div role="alert" className="rounded-[14px] bg-[var(--mx-group-fill)] p-6 text-[13.5px] text-[var(--mx-danger)]">{error ?? '暂无播客数据'}</div>;
  }

  const playable = detail.programs.map(programToUiTrack);

  return (
    <div className="flex flex-col gap-6 px-2 sm:px-4">
      <header className="flex flex-col gap-6 sm:flex-row sm:items-end">
        <div className="flex h-[180px] w-[180px] shrink-0 items-center justify-center overflow-hidden rounded-[10px] bg-[var(--mx-group-fill)]">
          {detail.podcast.artworkUri ? <img src={detail.podcast.artworkUri} alt={detail.podcast.name} className="h-full w-full object-cover" /> : <Podcast size={40} className="text-[var(--mx-muted)]" />}
        </div>
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="text-[12px] text-[var(--mx-muted)]">播客</span>
          <h1 className="mt-1 text-[28px] font-bold leading-tight">{detail.podcast.name}</h1>
          {detail.podcast.hostName && <div className="mt-1 text-[14px] font-semibold text-[var(--mx-accent)]">{detail.podcast.hostName}</div>}
          {detail.podcast.description && <p className="mt-2 line-clamp-2 text-[12.5px] text-[var(--mx-muted)]">{detail.podcast.description}</p>}
          <div className="mt-4 flex items-center gap-2.5">
            <button type="button" disabled={playable.length === 0} onClick={() => playTrackList(playable, 0)} className="inline-flex h-[34px] items-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-5 text-[13px] font-semibold text-white">
              <Play size={14} fill="currentColor" /> 播放最新节目
            </button>
            <button
              type="button"
              onClick={() => void toggleSub()}
              className={`h-[34px] rounded-full px-5 text-[13px] font-medium ${
                subscribed ? 'bg-[var(--mx-group-fill)]' : 'border border-[var(--mx-accent)] text-[var(--mx-accent)]'
              }`}
            >
              {subscribed ? '已订阅' : '订阅播客'}
            </button>
          </div>
        </div>
      </header>

      <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
        {detail.programs.map((prog, idx) => (
          <button
            key={prog.programId}
            type="button"
            onClick={() => playTrackList(playable, idx)}
            className="flex items-center gap-3 rounded-[8px] px-3 py-2 text-left hover:bg-[var(--mx-group-fill)]"
          >
            <span className="tabular-nums w-6 text-center text-[12px] text-[var(--mx-muted)]">{idx + 1}</span>
            <div className="flex h-[40px] w-[40px] shrink-0 items-center justify-center overflow-hidden rounded-[6px] bg-[var(--mx-group-fill)]">
              {prog.artworkUri ? <img src={prog.artworkUri} alt="" className="h-full w-full object-cover" /> : <Music2 size={15} className="text-[var(--mx-muted)]" />}
            </div>
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13.5px]">{prog.title}</div>
              {prog.description && <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{prog.description}</div>}
            </div>
            <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(prog.durationMs)}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

import { useEffect, useRef, useState } from 'react';
import { Disc3, Link2, ListPlus, Mic2, Music2, Play, Search, Trash2, X } from 'lucide-react';
import {
  getSearchHotIpc,
  getSearchSuggestionsIpc,
  resolveShareLinkIpc,
  searchCatalogIpc,
  type SearchResultsPageDto,
} from '../../api/bridge';
import { dtoToUiTrack, usePlayerStore } from '../../stores/usePlayerStore';

type SearchTab = 'track' | 'playlist' | 'album' | 'artist';

const HISTORY_KEY = 'meilox.search.history';

function loadSearchHistory(): string[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    const parsed = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string').slice(0, 12) : [];
  } catch {
    return [];
  }
}

function saveSearchHistory(items: string[]) {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(items.slice(0, 12)));
  } catch {
    /* ignore */
  }
}

function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSeconds / 60);
  const s = totalSeconds % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function SearchView() {
  const {
    activeSource,
    searchQuery,
    setSearchQuery,
    playTrackList,
    insertNextInQueue,
    pushDetail,
    reportError,
  } = usePlayerStore();

  const [tab, setTab] = useState<SearchTab>('track');
  const [composing, setComposing] = useState(false);
  const [page, setPage] = useState<SearchResultsPageDto | null>(null);
  const [searching, setSearching] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hotWords, setHotWords] = useState<string[]>([]);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [history, setHistory] = useState<string[]>(loadSearchHistory);
  const [linkUrl, setLinkUrl] = useState('');
  const [resolvingLink, setResolvingLink] = useState(false);
  const requestSeqRef = useRef(0);

  useEffect(() => {
    if (activeSource === 'local') {
      setHotWords([]);
      return;
    }
    let cancelled = false;
    void getSearchHotIpc(activeSource)
      .then((words) => { if (!cancelled) setHotWords(words.slice(0, 16)); })
      .catch(() => {});
    return () => { cancelled = true; };
  }, [activeSource]);

  useEffect(() => {
    const trimmed = searchQuery.trim();
    if (!trimmed || composing || activeSource === 'local') {
      setSuggestions([]);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      void getSearchSuggestionsIpc(activeSource, trimmed)
        .then((list) => { if (!cancelled) setSuggestions(list.slice(0, 6)); })
        .catch(() => {});
    }, 180);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [searchQuery, activeSource, composing]);

  // 严格单调序号隔离：连续输入时旧响应绝不覆盖新查询结果。
  useEffect(() => {
    const trimmed = searchQuery.trim();
    if (composing) return;
    const seq = ++requestSeqRef.current;
    setError(null);
    if (!trimmed) {
      setPage(null);
      setSearching(false);
      return;
    }
    setSearching(true);
    const timer = setTimeout(() => {
      void searchCatalogIpc({
        providerId: activeSource,
        query: trimmed,
        searchType: activeSource === 'local' ? 'track' : tab,
        offset: 0,
        limit: 30,
      })
        .then((res) => {
          if (seq !== requestSeqRef.current) return;
          setPage(res);
          const nextHist = [trimmed, ...history.filter((h) => h !== trimmed)].slice(0, 12);
          setHistory(nextHist);
          saveSearchHistory(nextHist);
        })
        .catch((err) => {
          if (seq === requestSeqRef.current) setError(String(err));
        })
        .finally(() => {
          if (seq === requestSeqRef.current) setSearching(false);
        });
    }, 240);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [searchQuery, activeSource, tab, composing]);

  const handleLoadMore = async () => {
    if (!page || !page.hasMore || loadingMore) return;
    const seq = requestSeqRef.current;
    setLoadingMore(true);
    setError(null);
    try {
      const more = await searchCatalogIpc({
        providerId: activeSource,
        query: searchQuery.trim(),
        searchType: activeSource === 'local' ? 'track' : tab,
        offset: page.nextOffset,
        limit: 30,
        cursor: page.nextCursor,
      });
      if (seq !== requestSeqRef.current || !more) return;
      setPage((prev) =>
        prev
          ? {
              ...more,
              tracks: [...prev.tracks, ...more.tracks],
              playlists: [...prev.playlists, ...more.playlists],
              albums: [...prev.albums, ...more.albums],
              artists: [...prev.artists, ...more.artists],
            }
          : more,
      );
    } catch (err) {
      if (seq === requestSeqRef.current) setError(String(err));
    } finally {
      if (seq === requestSeqRef.current) setLoadingMore(false);
    }
  };

  const handleResolveShareLink = async () => {
    const trimmed = linkUrl.trim();
    if (!trimmed || resolvingLink) return;
    setResolvingLink(true);
    try {
      const target = await resolveShareLinkIpc(activeSource === 'local' ? 'netease' : activeSource, trimmed);
      if (!target) {
        reportError('无法识别该分享链接或不在当前音源允许的域名范围');
        return;
      }
      if (target.kind === 'playlist' || target.kind === 'album' || target.kind === 'artist') {
        pushDetail({
          kind: target.kind,
          providerId: target.providerId,
          contentId: target.contentId,
          title: trimmed,
        });
        setLinkUrl('');
      } else {
        reportError(`已识别链接类型 ${target.kind} (${target.contentId})`);
      }
    } catch (err) {
      reportError(err);
    } finally {
      setResolvingLink(false);
    }
  };

  const uiTracks = (page?.tracks ?? []).map(dtoToUiTrack);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex w-full max-w-[520px] items-center gap-2.5 rounded-full bg-[var(--mx-group-fill)] px-4 py-2.5">
          <Search size={16} className="text-[var(--mx-muted)]" />
          <input
            type="text"
            data-search-input
            aria-label="搜索音乐"
            value={searchQuery}
            onCompositionStart={() => setComposing(true)}
            onCompositionEnd={() => setComposing(false)}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="搜索歌曲、歌单、专辑或歌手"
            className="w-full bg-transparent text-[14px] outline-none placeholder:text-[var(--mx-muted)]"
          />
          {searchQuery && (
            <button type="button" aria-label="清空搜索" onClick={() => setSearchQuery('')} className="text-[var(--mx-muted)] hover:text-[var(--mx-text)]">
              <X size={15} />
            </button>
          )}
        </label>

        {/* 四类搜索分段（原版最大宽 520） */}
        <div role="tablist" aria-label="搜索分类" className="inline-flex rounded-[10px] bg-[var(--mx-group-fill)] p-1 text-[13px] font-medium">
          {(
            [
              ['track', '歌曲'],
              ['playlist', '歌单'],
              ['album', '专辑'],
              ['artist', '歌手'],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={tab === key}
              onClick={() => setTab(key)}
              className={`rounded-[8px] px-3.5 py-1 transition ${
                tab === key ? 'bg-[var(--mx-accent)] text-white' : 'text-[var(--mx-muted)] hover:text-[var(--mx-text)]'
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {suggestions.length > 0 && searchQuery.trim() && (
        <div className="flex flex-wrap items-center gap-2 text-[12px]">
          <span className="text-[var(--mx-muted)]">搜索建议：</span>
          {suggestions.map((s) => (
            <button
              key={s}
              type="button"
              onClick={() => setSearchQuery(s)}
              className="rounded-full bg-[var(--mx-group-fill)] px-3 py-1 hover:bg-[var(--mx-pill-active)]"
            >
              {s}
            </button>
          ))}
        </div>
      )}

      {searchQuery.trim() ? (
        <section className="flex flex-col gap-3">
          {error && (
            <div role="alert" className="rounded-[10px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]">
              搜索失败：{error}
            </div>
          )}
          {searching && !page ? (
            <div className="py-12 text-center text-[13.5px] text-[var(--mx-muted)]">正在搜索 “{searchQuery.trim()}”…</div>
          ) : tab === 'track' ? (
            uiTracks.length === 0 ? (
              <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">没有找到匹配的歌曲</div>
            ) : (
              <div className="flex flex-col border-t border-[var(--mx-separator)] pt-2">
                {uiTracks.map((track, idx) => (
                  <div key={`${track.id}@${idx}`} className="group flex items-center gap-2 rounded-[8px] px-3 py-2 hover:bg-[var(--mx-group-fill)]">
                    <button type="button" onClick={() => playTrackList(uiTracks, idx)} className="flex min-w-0 flex-1 items-center gap-3 text-left">
                      <span className="tabular-nums w-6 text-center text-[12px] font-semibold text-[var(--mx-muted)]">{idx + 1}</span>
                      <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center overflow-hidden rounded-[6px] bg-[var(--mx-group-fill)]">
                        {track.artworkUri ? <img src={track.artworkUri} alt="" className="h-full w-full object-cover" /> : <Music2 size={16} className="text-[var(--mx-muted)]" />}
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-[13.5px]">{track.title}</div>
                        <div className="truncate text-[11.5px] text-[var(--mx-muted)]">{track.artist}</div>
                      </div>
                      <div className="hidden max-w-[180px] truncate text-[12px] text-[var(--mx-muted)] sm:block">{track.album}</div>
                      <span className="tabular-nums w-[42px] text-right text-[12px] text-[var(--mx-muted)]">{formatDuration(track.durationMs)}</span>
                    </button>
                    <button type="button" aria-label="下一首播放" onClick={() => insertNextInQueue(track)} className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--mx-muted)] opacity-0 hover:text-[var(--mx-text)] group-hover:opacity-100">
                      <ListPlus size={14} />
                    </button>
                  </div>
                ))}
              </div>
            )
          ) : tab === 'playlist' ? (
            (page?.playlists.length ?? 0) === 0 ? (
              <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">没有找到匹配的歌单</div>
            ) : (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
                {page!.playlists.map((pl) => (
                  <button
                    key={pl.playlistId}
                    type="button"
                    onClick={() => pushDetail({ kind: 'playlist', providerId: pl.providerId, contentId: pl.playlistId, title: pl.title, artworkUri: pl.artworkUri ?? undefined })}
                    className="group flex flex-col text-left"
                  >
                    <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                      {pl.artworkUri ? <img src={pl.artworkUri} alt={pl.title} className="h-full w-full object-cover" /> : <Play size={24} className="text-[var(--mx-muted)]" />}
                    </div>
                    <div className="truncate text-[14px] font-medium">{pl.title}</div>
                    <div className="truncate text-[12px] text-[var(--mx-muted)]">{pl.creatorName ?? '歌单'}</div>
                  </button>
                ))}
              </div>
            )
          ) : tab === 'album' ? (
            (page?.albums.length ?? 0) === 0 ? (
              <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">没有找到匹配的专辑</div>
            ) : (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(155px,1fr))] gap-6">
                {page!.albums.map((alb) => (
                  <button
                    key={alb.albumId}
                    type="button"
                    onClick={() => pushDetail({ kind: 'album', providerId: alb.providerId, contentId: alb.albumId, title: alb.title, artworkUri: alb.artworkUri ?? undefined })}
                    className="group flex flex-col text-left"
                  >
                    <div className="mb-2 flex aspect-square items-center justify-center overflow-hidden rounded-[9px] bg-[var(--mx-group-fill)]">
                      {alb.artworkUri ? <img src={alb.artworkUri} alt={alb.title} className="h-full w-full object-cover" /> : <Disc3 size={28} className="text-[var(--mx-muted)]" />}
                    </div>
                    <div className="truncate text-[14px] font-medium">{alb.title}</div>
                    <div className="truncate text-[12px] text-[var(--mx-muted)]">{alb.artists.map((a) => a.name).join(', ')}</div>
                  </button>
                ))}
              </div>
            )
          ) : (page?.artists.length ?? 0) === 0 ? (
            <div className="py-10 text-center text-[13.5px] text-[var(--mx-muted)]">没有找到匹配的歌手</div>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-6">
              {page!.artists.map((art) => (
                <button
                  key={art.artistId}
                  type="button"
                  onClick={() => pushDetail({ kind: 'artist', providerId: art.providerId, contentId: art.artistId, title: art.name, artworkUri: art.artworkUri ?? undefined })}
                  className="group flex flex-col items-center text-center"
                >
                  <div className="mb-2 flex aspect-square w-full items-center justify-center overflow-hidden rounded-full bg-[var(--mx-group-fill)]">
                    {art.artworkUri ? <img src={art.artworkUri} alt={art.name} className="h-full w-full object-cover" /> : <Mic2 size={28} className="text-[var(--mx-muted)]" />}
                  </div>
                  <div className="w-full truncate text-[14px] font-medium">{art.name}</div>
                </button>
              ))}
            </div>
          )}

          {page?.hasMore && (
            <div className="mt-3 flex justify-center">
              <button
                type="button"
                disabled={loadingMore}
                onClick={() => void handleLoadMore()}
                className="rounded-full bg-[var(--mx-group-fill)] px-6 py-2 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
              >
                {loadingMore ? '正在加载更多…' : '加载更多结果'}
              </button>
            </div>
          )}
        </section>
      ) : (
        <div className="flex flex-col gap-7 pt-2">
          {history.length > 0 && (
            <section>
              <div className="mb-2.5 flex items-center justify-between">
                <h2 className="text-[16px] font-semibold">最近搜索</h2>
                <button
                  type="button"
                  onClick={() => {
                    setHistory([]);
                    saveSearchHistory([]);
                  }}
                  className="inline-flex items-center gap-1 text-[12px] text-[var(--mx-muted)] hover:text-[var(--mx-danger)]"
                >
                  <Trash2 size={12} /> 清除历史
                </button>
              </div>
              <div className="flex flex-wrap gap-2">
                {history.map((item) => (
                  <button
                    key={item}
                    type="button"
                    onClick={() => setSearchQuery(item)}
                    className="rounded-full bg-[var(--mx-group-fill)] px-3.5 py-1.5 text-[13px] hover:bg-[var(--mx-pill-active)]"
                  >
                    {item}
                  </button>
                ))}
              </div>
            </section>
          )}

          {hotWords.length > 0 && (
            <section>
              <h2 className="mb-2.5 text-[16px] font-semibold">热门搜索</h2>
              <div className="flex flex-wrap gap-2">
                {hotWords.map((word) => (
                  <button
                    key={word}
                    type="button"
                    onClick={() => setSearchQuery(word)}
                    className="rounded-full bg-[var(--mx-group-fill)] px-3.5 py-1.5 text-[13px] hover:bg-[var(--mx-pill-active)]"
                  >
                    {word}
                  </button>
                ))}
              </div>
            </section>
          )}

          <section className="max-w-[520px] rounded-[14px] bg-[var(--mx-group-fill)] p-4">
            <div className="mb-2 flex items-center gap-1.5 text-[13.5px] font-semibold">
              <Link2 size={15} className="text-[var(--mx-accent)]" /> 解析分享链接直达详情
            </div>
            <div className="flex gap-2">
              <input
                type="text"
                value={linkUrl}
                onChange={(e) => setLinkUrl(e.target.value)}
                placeholder="粘贴 https://music.163.com/... 歌单、专辑或歌手链接"
                className="min-w-0 flex-1 rounded-[9px] bg-[var(--mx-canvas)] px-3 py-1.5 text-[13px] outline-none"
              />
              <button
                type="button"
                disabled={resolvingLink || !linkUrl.trim()}
                onClick={() => void handleResolveShareLink()}
                className="shrink-0 rounded-full bg-[var(--mx-accent)] px-4 py-1.5 text-[12.5px] font-semibold text-white disabled:opacity-40"
              >
                {resolvingLink ? '解析中…' : '直达'}
              </button>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}

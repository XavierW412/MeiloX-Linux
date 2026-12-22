import { useCallback, useEffect, useState } from 'react';
import {
  Cloud,
  Heart,
  Mail,
  MessageSquare,
  Monitor,
  Play,
  RefreshCw,
  Send,
  Shield,
  Trash2,
  X,
} from 'lucide-react';
import {
  type AccountDeviceDto,
  type AccountSecuritySummaryDto,
  type CloudPageDto,
  type CloudSongDto,
  type CommentPageDto,
  deleteCloudSongIpc,
  getAccountDevicesIpc,
  getCommentsIpc,
  getPrivateConversationsIpc,
  getPrivateMessagesIpc,
  getSecuritySummaryIpc,
  likeCommentIpc,
  listCloudSongsIpc,
  type PrivateConversationDto,
  type PrivateMessageDto,
  sendCommentIpc,
  sendPrivateTextIpc,
  type TrackDto,
} from '../../api/bridge';
import { dtoToUiTrack, usePlayerStore } from '../../stores/usePlayerStore';

function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 B';
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

function formatDuration(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${(s % 60).toString().padStart(2, '0')}`;
}

function formatTimestamp(ms: number): string {
  if (!ms) return '';
  const d = new Date(ms);
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleString('zh-CN', { hour12: false });
}

function cloudSongToTrackDto(song: CloudSongDto): TrackDto {
  return {
    providerId: 'netease',
    trackId: song.id,
    title: song.name,
    artists: [{ name: song.artist || '未知歌手' }],
    album: { title: song.album || '音乐云盘' },
    durationMs: song.durationMs,
    explicit: false,
    artworkUri: song.coverUrl ?? undefined,
    qualityLabel: song.bitrate >= 900 ? 'SQ' : 'CLOUD',
  };
}

export function CloudView() {
  const { sessions, openLoginModal, playTrackList, reportError } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isAuthenticated =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    neteaseSession.account != null;

  const [page, setPage] = useState<CloudPageDto | null>(null);
  const [songs, setSongs] = useState<CloudSongDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);

  const loadCloud = useCallback(async (offset = 0, append = false) => {
    if (!isAuthenticated) return;
    if (append) setLoadingMore(true);
    else setLoading(true);
    setError(null);
    try {
      const res = await listCloudSongsIpc('netease', offset, 30);
      if (!res) return;
      setPage(res);
      setSongs((prev) => (append ? [...prev, ...res.songs] : res.songs));
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
      setLoadingMore(false);
    }
  }, [isAuthenticated]);

  useEffect(() => {
    void loadCloud(0, false);
  }, [loadCloud]);

  if (!isAuthenticated) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Cloud size={18} className="text-[var(--mx-accent)]" />
          音乐云盘
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">
          登录后可查看并播放个人网易云音乐云盘曲目、查看已用空间配额。
        </p>
        <button
          type="button"
          onClick={() => openLoginModal('cloud')}
          className="rounded-full bg-[var(--mx-accent)] px-5 py-2 text-[13px] font-semibold text-white"
        >
          登录网易云音乐
        </button>
      </section>
    );
  }

  const usedRatio =
    page && page.maxSize > 0 ? Math.min(100, Math.round((page.usedSize / page.maxSize) * 100)) : 0;

  const handleDelete = async (songId: string) => {
    if (deletingId) return;
    setDeletingId(songId);
    try {
      await deleteCloudSongIpc('netease', songId);
      setSongs((prev) => prev.filter((s) => s.id !== songId));
      setConfirmDeleteId(null);
    } catch (err) {
      reportError(err);
    } finally {
      setDeletingId(null);
    }
  };

  return (
    <div className="flex flex-col gap-5 pb-6">
      <section className="flex flex-col gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Cloud size={18} className="text-[var(--mx-accent)]" />
            <span className="text-[15px] font-semibold">
              云盘曲目（{page?.count ?? songs.length} 首）
            </span>
          </div>
          <button
            type="button"
            disabled={loading}
            onClick={() => void loadCloud(0, false)}
            className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-pill-hover)] px-3.5 py-1.5 text-[12.5px] hover:bg-[var(--mx-pill-active)]"
          >
            <RefreshCw size={13} className={loading ? 'animate-spin' : ''} />
            刷新云盘
          </button>
        </div>

        {page && page.maxSize > 0 && (
          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between text-[12.5px] text-[var(--mx-muted)]">
              <span>
                已用 {formatBytes(page.usedSize)} / {formatBytes(page.maxSize)}
              </span>
              <span className="tabular-nums">{usedRatio}%</span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--mx-pill-active)]">
              <div
                className="h-full rounded-full bg-[var(--mx-accent)] transition-all"
                style={{ width: `${usedRatio}%` }}
              />
            </div>
          </div>
        )}

        <p className="text-[12px] text-[var(--mx-muted)]">
          云盘文件上传需通过原生文件选择器授予单次会话内句柄，当前 Linux 端支持云盘浏览、在线播放与显式二次确认删除；大文件分片上传建议使用网易云官方客户端完成。
        </p>
      </section>

      {error && (
        <div
          role="alert"
          className="flex items-center justify-between gap-3 rounded-[12px] bg-[var(--mx-group-fill)] px-4 py-3 text-[13px] text-[var(--mx-danger)]"
        >
          <span>加载云盘失败：{error}</span>
          <button
            type="button"
            onClick={() => void loadCloud(0, false)}
            className="rounded-full bg-[var(--mx-pill-hover)] px-3 py-1 text-[12px] text-[var(--mx-text)]"
          >
            重试
          </button>
        </div>
      )}

      {loading && songs.length === 0 ? (
        <div className="py-12 text-center text-[13.5px] text-[var(--mx-muted)]">正在加载云盘…</div>
      ) : songs.length === 0 ? (
        <div className="rounded-[14px] bg-[var(--mx-group-fill)] p-8 text-center text-[13.5px] text-[var(--mx-muted)]">
          云盘中暂无歌曲。
        </div>
      ) : (
        <div className="flex flex-col overflow-hidden rounded-[14px] bg-[var(--mx-group-fill)]">
          {songs.map((song, idx) => (
            <div
              key={`${song.id}-${idx}`}
              className="flex items-center justify-between gap-3 border-b border-[var(--mx-separator)] px-4 py-2.5 last:border-b-0 hover:bg-[var(--mx-pill-hover)]"
            >
              <button
                type="button"
                onClick={() => {
                  const list = songs.map((s) => dtoToUiTrack(cloudSongToTrackDto(s)));
                  playTrackList(list, idx);
                }}
                className="flex min-w-0 flex-1 items-center gap-3 text-left"
              >
                <Play size={14} className="shrink-0 text-[var(--mx-accent)]" />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px] font-medium">{song.name}</div>
                  <div className="truncate text-[12px] text-[var(--mx-muted)]">
                    {song.artist || '未知歌手'} · {song.album || '音乐云盘'}
                  </div>
                </div>
              </button>

              <span className="tabular-nums hidden shrink-0 text-[12px] text-[var(--mx-muted)] sm:inline">
                {formatBytes(song.fileSize)}
              </span>
              <span className="tabular-nums shrink-0 text-[12px] text-[var(--mx-muted)]">
                {formatDuration(song.durationMs)}
              </span>

              {confirmDeleteId === song.id ? (
                <div className="flex shrink-0 items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setConfirmDeleteId(null)}
                    className="rounded-full bg-[var(--mx-pill-active)] px-2.5 py-1 text-[11.5px]"
                  >
                    取消
                  </button>
                  <button
                    type="button"
                    disabled={deletingId === song.id}
                    onClick={() => void handleDelete(song.id)}
                    className="rounded-full bg-[var(--mx-danger)] px-2.5 py-1 text-[11.5px] font-semibold text-white"
                  >
                    {deletingId === song.id ? '删除中…' : '确认删除'}
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  aria-label={`删除云盘歌曲 ${song.name}`}
                  onClick={() => setConfirmDeleteId(song.id)}
                  className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[var(--mx-muted)] hover:bg-[var(--mx-pill-active)] hover:text-[var(--mx-danger)]"
                >
                  <Trash2 size={14} />
                </button>
              )}
            </div>
          ))}
        </div>
      )}

      {page?.hasMore && (
        <div className="flex justify-center">
          <button
            type="button"
            disabled={loadingMore}
            onClick={() => void loadCloud(page.nextOffset, true)}
            className="rounded-full bg-[var(--mx-group-fill)] px-5 py-2 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
          >
            {loadingMore ? '正在加载…' : '加载更多云盘歌曲'}
          </button>
        </div>
      )}
    </div>
  );
}

export function MessagesView() {
  const { sessions, openLoginModal, reportError } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isAuthenticated =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    neteaseSession.account != null;

  const [conversations, setConversations] = useState<PrivateConversationDto[]>([]);
  const [selected, setSelected] = useState<PrivateConversationDto | null>(null);
  const [messages, setMessages] = useState<PrivateMessageDto[]>([]);
  const [draft, setDraft] = useState('');
  const [loadingList, setLoadingList] = useState(false);
  const [loadingThread, setLoadingThread] = useState(false);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadConversations = useCallback(async () => {
    if (!isAuthenticated) return;
    setLoadingList(true);
    setError(null);
    try {
      const list = await getPrivateConversationsIpc('netease', 0, 30);
      setConversations(list);
      setSelected((prev) => prev ?? list[0] ?? null);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingList(false);
    }
  }, [isAuthenticated]);

  useEffect(() => {
    void loadConversations();
  }, [loadConversations]);

  useEffect(() => {
    if (!isAuthenticated || !selected) {
      setMessages([]);
      return;
    }
    let cancelled = false;
    setLoadingThread(true);
    void getPrivateMessagesIpc('netease', selected.peerId, 30)
      .then((list) => {
        if (!cancelled) setMessages(list);
      })
      .catch((err) => {
        if (!cancelled) reportError(err);
      })
      .finally(() => {
        if (!cancelled) setLoadingThread(false);
      });
    return () => {
      cancelled = true;
    };
  }, [isAuthenticated, selected, reportError]);

  if (!isAuthenticated) {
    return (
      <section className="flex flex-col items-start gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-6">
        <div className="flex items-center gap-2 text-[16px] font-semibold">
          <Mail size={18} className="text-[var(--mx-accent)]" />
          私信
        </div>
        <p className="text-[13.5px] text-[var(--mx-muted)]">登录后可查看与回复网易云音乐私信会话。</p>
        <button
          type="button"
          onClick={() => openLoginModal('messages')}
          className="rounded-full bg-[var(--mx-accent)] px-5 py-2 text-[13px] font-semibold text-white"
        >
          登录网易云音乐
        </button>
      </section>
    );
  }

  const handleSend = async () => {
    const text = draft.trim();
    if (!selected || !text || sending) return;
    setSending(true);
    try {
      await sendPrivateTextIpc('netease', selected.peerId, text);
      setDraft('');
      const refreshed = await getPrivateMessagesIpc('netease', selected.peerId, 30);
      setMessages(refreshed);
    } catch (err) {
      // 失败不自动重发，仅提示用户自行重试
      reportError(err);
    } finally {
      setSending(false);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-4 pb-6 md:grid-cols-[260px_minmax(0,1fr)]">
      <section
        aria-label="私信会话列表"
        className="flex flex-col overflow-hidden rounded-[14px] bg-[var(--mx-group-fill)]"
      >
        <div className="flex items-center justify-between border-b border-[var(--mx-separator)] px-4 py-3">
          <span className="text-[14px] font-semibold">最近会话</span>
          <button
            type="button"
            disabled={loadingList}
            onClick={() => void loadConversations()}
            aria-label="刷新私信列表"
            className="text-[var(--mx-muted)] hover:text-[var(--mx-text)]"
          >
            <RefreshCw size={14} className={loadingList ? 'animate-spin' : ''} />
          </button>
        </div>
        {error && (
          <div className="px-4 py-3 text-[12.5px] text-[var(--mx-danger)]">{error}</div>
        )}
        {conversations.length === 0 ? (
          <div className="px-4 py-8 text-center text-[13px] text-[var(--mx-muted)]">
            {loadingList ? '正在加载会话…' : '暂无私信会话'}
          </div>
        ) : (
          <div className="flex flex-col">
            {conversations.map((conv) => {
              const active = selected?.peerId === conv.peerId;
              return (
                <button
                  key={conv.id}
                  type="button"
                  onClick={() => setSelected(conv)}
                  className={`flex flex-col gap-0.5 border-b border-[var(--mx-separator)] px-4 py-3 text-left last:border-b-0 ${
                    active ? 'bg-[var(--mx-pill-active)]' : 'hover:bg-[var(--mx-pill-hover)]'
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-[13.5px] font-medium">{conv.peerName}</span>
                    {conv.unreadCount > 0 && (
                      <span className="tabular-nums rounded-full bg-[var(--mx-accent)] px-1.5 py-0.5 text-[11px] font-semibold text-white">
                        {conv.unreadCount}
                      </span>
                    )}
                  </div>
                  <span className="truncate text-[12px] text-[var(--mx-muted)]">
                    {conv.summary || '点击查看消息'}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </section>

      <section
        aria-label="私信消息详情"
        className="flex min-h-[360px] flex-col overflow-hidden rounded-[14px] bg-[var(--mx-group-fill)]"
      >
        <div className="border-b border-[var(--mx-separator)] px-4 py-3 text-[14px] font-semibold">
          {selected ? selected.peerName : '选择一个会话'}
        </div>
        <div className="flex flex-1 flex-col gap-2.5 overflow-y-auto p-4">
          {loadingThread ? (
            <div className="py-8 text-center text-[13px] text-[var(--mx-muted)]">正在加载消息…</div>
          ) : messages.length === 0 ? (
            <div className="py-8 text-center text-[13px] text-[var(--mx-muted)]">暂无消息记录</div>
          ) : (
            messages.map((msg) => (
              <div
                key={msg.id}
                className="flex flex-col gap-1 rounded-[10px] bg-[var(--mx-canvas)] px-3.5 py-2.5"
              >
                <div className="flex items-center justify-between text-[11.5px] text-[var(--mx-muted)]">
                  <span className="font-medium text-[var(--mx-text)]">{msg.fromName}</span>
                  <span>{formatTimestamp(msg.time)}</span>
                </div>
                <p className="whitespace-pre-wrap text-[13px]">{msg.text}</p>
              </div>
            ))
          )}
        </div>
        {selected && !selected.isOfficialGroup && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void handleSend();
            }}
            className="flex items-center gap-2 border-t border-[var(--mx-separator)] p-3"
          >
            <input
              type="text"
              aria-label="私信输入框"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              placeholder={`发消息给 ${selected.peerName}…`}
              className="flex-1 rounded-full bg-[var(--mx-canvas)] px-4 py-2 text-[13px] outline-none"
            />
            <button
              type="submit"
              disabled={sending || !draft.trim()}
              className="inline-flex items-center gap-1 rounded-full bg-[var(--mx-accent)] px-4 py-2 text-[12.5px] font-semibold text-white disabled:opacity-40"
            >
              <Send size={13} />
              {sending ? '发送中…' : '发送'}
            </button>
          </form>
        )}
      </section>
    </div>
  );
}

export function CommentsModal({
  providerId,
  contentType,
  contentId,
  title,
  onClose,
}: {
  providerId: string;
  contentType: 'track' | 'album' | 'playlist' | 'program';
  contentId: string;
  title: string;
  onClose: () => void;
}) {
  const { reportError } = usePlayerStore();
  const [sort, setSort] = useState<'recommended' | 'hot' | 'time'>('recommended');
  const [page, setPage] = useState<CommentPageDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState('');
  const [sending, setSending] = useState(false);

  const loadComments = useCallback(async (nextSort: 'recommended' | 'hot' | 'time', cursor?: string | null) => {
    const append = Boolean(cursor);
    if (append) setLoadingMore(true);
    else setLoading(true);
    setError(null);
    try {
      const res = await getCommentsIpc(providerId, contentType, contentId, nextSort, cursor ?? null);
      if (!res) return;
      setPage((prev) =>
        append && prev
          ? {
              ...res,
              comments: [...prev.comments, ...res.comments],
            }
          : res,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
      setLoadingMore(false);
    }
  }, [providerId, contentType, contentId]);

  useEffect(() => {
    void loadComments(sort, null);
  }, [loadComments, sort]);

  const handleLike = async (commentId: string, currentLiked: boolean) => {
    const nextLiked = !currentLiked;
    setPage((prev) =>
      prev
        ? {
            ...prev,
            comments: prev.comments.map((c) =>
              c.commentId === commentId
                ? {
                    ...c,
                    liked: nextLiked,
                    likedCount: Math.max(0, c.likedCount + (nextLiked ? 1 : -1)),
                  }
                : c,
            ),
          }
        : prev,
    );
    try {
      await likeCommentIpc(providerId, contentType, contentId, commentId, nextLiked);
    } catch (err) {
      // 失败回滚点赞计数
      setPage((prev) =>
        prev
          ? {
              ...prev,
              comments: prev.comments.map((c) =>
                c.commentId === commentId
                  ? {
                      ...c,
                      liked: currentLiked,
                      likedCount: Math.max(0, c.likedCount + (currentLiked ? 1 : -1)),
                    }
                  : c,
              ),
            }
          : prev,
      );
      reportError(err);
    }
  };

  const handleSubmit = async () => {
    const text = draft.trim();
    if (!text || sending) return;
    setSending(true);
    try {
      await sendCommentIpc(providerId, contentType, contentId, text);
      setDraft('');
      await loadComments(sort, null);
    } catch (err) {
      reportError(err);
    } finally {
      setSending(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={`评论：${title}`}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="melox-sheet flex h-[620px] max-h-[calc(100vh-32px)] w-[560px] max-w-[calc(100vw-32px)] flex-col rounded-[16px]">
        <div className="flex items-center justify-between border-b border-[var(--mx-separator)] px-5 py-4">
          <div className="min-w-0">
            <h2 className="flex items-center gap-2 text-[17px] font-bold">
              <MessageSquare size={17} className="text-[var(--mx-accent)]" />
              评论（{page?.totalCount ?? 0}）
            </h2>
            <p className="truncate text-[12px] text-[var(--mx-muted)]">{title}</p>
          </div>
          <button
            type="button"
            aria-label="关闭评论"
            onClick={onClose}
            className="flex h-8 w-8 items-center justify-center rounded-full hover:bg-[var(--mx-pill-hover)]"
          >
            <X size={16} />
          </button>
        </div>

        <div className="flex items-center gap-2 border-b border-[var(--mx-separator)] px-5 py-2.5">
          {([
            ['recommended', '推荐'],
            ['hot', '最热'],
            ['time', '最新'],
          ] as const).map(([value, label]) => (
            <button
              key={value}
              type="button"
              onClick={() => setSort(value)}
              className={`rounded-full px-3 py-1 text-[12.5px] font-medium ${
                sort === value
                  ? 'bg-[var(--mx-accent)] text-white'
                  : 'bg-[var(--mx-group-fill)] text-[var(--mx-muted)] hover:text-[var(--mx-text)]'
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex flex-1 flex-col gap-3 overflow-y-auto p-5">
          {error && (
            <div className="flex items-center justify-between rounded-[10px] bg-[var(--mx-group-fill)] px-3.5 py-2.5 text-[12.5px] text-[var(--mx-danger)]">
              <span>加载评论失败：{error}</span>
              <button
                type="button"
                onClick={() => void loadComments(sort, null)}
                className="rounded-full bg-[var(--mx-pill-active)] px-2.5 py-1 text-[11.5px] text-[var(--mx-text)]"
              >
                重试
              </button>
            </div>
          )}

          {loading ? (
            <div className="py-12 text-center text-[13px] text-[var(--mx-muted)]">正在加载评论…</div>
          ) : !page || page.comments.length === 0 ? (
            <div className="py-12 text-center text-[13px] text-[var(--mx-muted)]">暂无评论</div>
          ) : (
            <>
              {page.comments.map((c) => (
                <article
                  key={c.commentId}
                  className="flex flex-col gap-1.5 rounded-[12px] bg-[var(--mx-group-fill)] px-4 py-3"
                >
                  <div className="flex items-center justify-between gap-2 text-[12px]">
                    <span className="font-semibold">{c.nickname}</span>
                    <span className="text-[var(--mx-muted)]">
                      {c.timeStr || formatTimestamp(c.time)}
                    </span>
                  </div>
                  <p className="whitespace-pre-wrap text-[13px] leading-relaxed">{c.content}</p>
                  <div className="flex items-center justify-end gap-3 text-[12px] text-[var(--mx-muted)]">
                    {c.replyCount > 0 && <span>{c.replyCount} 条回复</span>}
                    <button
                      type="button"
                      aria-label={c.liked ? '取消点赞评论' : '点赞评论'}
                      onClick={() => void handleLike(c.commentId, c.liked)}
                      className={`inline-flex items-center gap-1 ${
                        c.liked ? 'text-[var(--mx-accent)]' : 'hover:text-[var(--mx-text)]'
                      }`}
                    >
                      <Heart size={13} fill={c.liked ? 'currentColor' : 'none'} />
                      <span className="tabular-nums">{c.likedCount}</span>
                    </button>
                  </div>
                </article>
              ))}
              {page.hasMore && (
                <button
                  type="button"
                  disabled={loadingMore}
                  onClick={() => void loadComments(sort, page.cursor)}
                  className="self-center rounded-full bg-[var(--mx-group-fill)] px-4 py-1.5 text-[12.5px] hover:bg-[var(--mx-pill-active)]"
                >
                  {loadingMore ? '加载中…' : '加载更多评论'}
                </button>
              )}
            </>
          )}
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            void handleSubmit();
          }}
          className="flex items-center gap-2 border-t border-[var(--mx-separator)] p-3.5"
        >
          <input
            type="text"
            aria-label="发表评论输入框"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            placeholder="写下你的评论…"
            className="flex-1 rounded-full bg-[var(--mx-group-fill)] px-4 py-2 text-[13px] outline-none"
          />
          <button
            type="submit"
            disabled={sending || !draft.trim()}
            className="rounded-full bg-[var(--mx-accent)] px-4 py-2 text-[12.5px] font-semibold text-white disabled:opacity-40"
          >
            {sending ? '发布中…' : '发布'}
          </button>
        </form>
      </div>
    </div>
  );
}

const RESTRICTED_ACTIONS = [
  {
    action: '短信验证码登录',
    status: '受平台限制（只读说明）',
    reason: '官方网易云源未开放无风险风控验证的桌面 SMS 下发链路',
    alternative: '使用本客户端「扫码登录」或「官方网页登录」',
  },
  {
    action: '换绑手机号 / 修改密码',
    status: '受平台限制（不可自动执行）',
    reason: '涉及短信二次核验与风控设备指纹，桌面端不伪造成功或绕过验证',
    alternative: '前往网易云音乐官方 App 或 music.163.com 账户安全页操作',
  },
  {
    action: '踢出登录设备 / 撤销第三方授权',
    status: '只读核对（不自动执行高危写入）',
    reason: '需通过官方安全中心确认，避免在 Linux 桌面端触发账号异常锁定',
    alternative: '在网易云音乐官方 App「账号和绑定设置」中执行',
  },
  {
    action: '导出原始 Cookie / 会话凭据',
    status: '安全策略禁止',
    reason: '遵循 A10 凭据隔离红线，所有会话凭据仅保存在受保护的本地密钥库中',
    alternative: '无需导出；切换账号请通过「退出登录」后重新扫码授权',
  },
];

export function SecurityCenterView() {
  const { sessions, openLoginModal } = usePlayerStore();
  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const isAuthenticated =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    neteaseSession.account != null;

  const [summary, setSummary] = useState<AccountSecuritySummaryDto | null>(null);
  const [devices, setDevices] = useState<AccountDeviceDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadSecurity = useCallback(async () => {
    if (!isAuthenticated) return;
    setLoading(true);
    setError(null);
    try {
      const [sec, devList] = await Promise.all([
        getSecuritySummaryIpc('netease'),
        getAccountDevicesIpc('netease'),
      ]);
      setSummary(sec);
      setDevices(devList);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [isAuthenticated]);

  useEffect(() => {
    void loadSecurity();
  }, [loadSecurity]);

  return (
    <div className="flex flex-col gap-5 pb-8">
      <section className="flex flex-col gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-[15px] font-semibold">
            <Shield size={17} className="text-[var(--mx-accent)]" />
            账户安全概况（只读）
          </div>
          {isAuthenticated && (
            <button
              type="button"
              disabled={loading}
              onClick={() => void loadSecurity()}
              className="inline-flex items-center gap-1 rounded-full bg-[var(--mx-pill-hover)] px-3 py-1 text-[12px]"
            >
              <RefreshCw size={12} className={loading ? 'animate-spin' : ''} />
              刷新
            </button>
          )}
        </div>

        {!isAuthenticated ? (
          <div className="flex items-center justify-between gap-3">
            <p className="text-[13px] text-[var(--mx-muted)]">
              登录后可读取脱敏手机号、登录保护状态与已登录设备列表。
            </p>
            <button
              type="button"
              onClick={() => openLoginModal('security')}
              className="shrink-0 rounded-full bg-[var(--mx-accent)] px-4 py-1.5 text-[12.5px] font-semibold text-white"
            >
              登录网易云音乐
            </button>
          </div>
        ) : error ? (
          <p className="text-[13px] text-[var(--mx-danger)]">加载安全概况失败：{error}</p>
        ) : loading && !summary ? (
          <p className="text-[13px] text-[var(--mx-muted)]">正在查询账户安全信息…</p>
        ) : summary ? (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="rounded-[10px] bg-[var(--mx-canvas)] p-3.5">
              <div className="text-[12px] text-[var(--mx-muted)]">绑定手机</div>
              <div className="mt-1 text-[14px] font-semibold">
                {summary.phoneBound ? summary.phoneMasked || '已绑定' : '未绑定'}
              </div>
            </div>
            <div className="rounded-[10px] bg-[var(--mx-canvas)] p-3.5">
              <div className="text-[12px] text-[var(--mx-muted)]">登录保护</div>
              <div className="mt-1 text-[14px] font-semibold">
                {summary.protectionEnabled == null
                  ? '源未返回'
                  : summary.protectionEnabled
                    ? '已开启'
                    : '未开启'}
              </div>
            </div>
            <div className="rounded-[10px] bg-[var(--mx-canvas)] p-3.5">
              <div className="text-[12px] text-[var(--mx-muted)]">活跃设备数</div>
              <div className="tabular-nums mt-1 text-[14px] font-semibold">
                {summary.deviceCount ?? devices.length}
              </div>
            </div>
          </div>
        ) : null}

        {summary && summary.bindings.length > 0 && (
          <div className="flex flex-wrap gap-2 pt-1">
            {summary.bindings.map((b) => (
              <span
                key={`${b.bindingType}-${b.displayName}`}
                className="rounded-full bg-[var(--mx-canvas)] px-3 py-1 text-[12px] text-[var(--mx-muted)]"
              >
                {b.displayName}：{b.bound ? '已绑定' : '未绑定'}
              </span>
            ))}
          </div>
        )}
      </section>

      {isAuthenticated && (
        <section className="flex flex-col gap-2.5 rounded-[14px] bg-[var(--mx-group-fill)] p-5">
          <div className="flex items-center gap-2 text-[15px] font-semibold">
            <Monitor size={16} className="text-[var(--mx-accent)]" />
            已登录设备（只读列表）
          </div>
          {devices.length === 0 ? (
            <p className="text-[13px] text-[var(--mx-muted)]">
              {loading ? '正在加载设备列表…' : '暂无可展示的设备记录。'}
            </p>
          ) : (
            <div className="flex flex-col overflow-hidden rounded-[10px] bg-[var(--mx-canvas)]">
              {devices.map((dev) => (
                <div
                  key={dev.key}
                  className="flex items-center justify-between gap-3 border-b border-[var(--mx-separator)] px-3.5 py-2.5 text-[13px] last:border-b-0"
                >
                  <div>
                    <div className="font-medium">
                      {dev.name} {dev.current ? '（当前设备）' : ''}
                    </div>
                    <div className="text-[12px] text-[var(--mx-muted)]">
                      {[dev.os, dev.region].filter(Boolean).join(' · ') || 'Linux / 桌面端'}
                    </div>
                  </div>
                  <span className="text-[12px] text-[var(--mx-muted)]">
                    {formatTimestamp(dev.lastActiveTime)}
                  </span>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      <section
        aria-label="Linux 平台受限操作与替代入口说明"
        className="flex flex-col gap-3 rounded-[14px] bg-[var(--mx-group-fill)] p-5"
      >
        <div className="text-[15px] font-semibold">Linux 桌面端账户操作边界与替代入口</div>
        <div className="overflow-x-auto">
          <table className="w-full border-collapse text-left text-[12.5px]">
            <thead>
              <tr className="border-b border-[var(--mx-separator)] text-[var(--mx-muted)]">
                <th className="py-2 pr-3 font-medium">操作项</th>
                <th className="py-2 pr-3 font-medium">当前状态</th>
                <th className="py-2 pr-3 font-medium">原因与依赖</th>
                <th className="py-2 font-medium">官方替代入口</th>
              </tr>
            </thead>
            <tbody>
              {RESTRICTED_ACTIONS.map((row) => (
                <tr key={row.action} className="border-b border-[var(--mx-separator)] last:border-b-0">
                  <td className="py-2.5 pr-3 font-medium">{row.action}</td>
                  <td className="py-2.5 pr-3 text-[var(--mx-accent)]">{row.status}</td>
                  <td className="py-2.5 pr-3 text-[var(--mx-muted)]">{row.reason}</td>
                  <td className="py-2.5 text-[var(--mx-muted)]">{row.alternative}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}

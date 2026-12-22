import { useState } from 'react';
import { ChevronRight, Cloud, Download, Mail, RefreshCw, Settings, User } from 'lucide-react';
import {
  fetchPlaybackState,
  logoutSourceAccountIpc,
  recheckSourceSessionIpc,
} from '../../api/bridge';
import { usePlayerStore } from '../../stores/usePlayerStore';

export function AccountModal() {
  const {
    accountModalOpen,
    setAccountModalOpen,
    openLoginModal,
    sessions,
    applySessionUpdate,
    applyCorePlayback,
    setRoute,
    reportError,
  } = usePlayerStore();

  const [confirmingLogout, setConfirmingLogout] = useState(false);
  const [loggingOut, setLoggingOut] = useState(false);
  const [rechecking, setRechecking] = useState(false);

  if (!accountModalOpen) return null;

  const neteaseSession = sessions.find((s) => s.providerId === 'netease');
  const account = neteaseSession?.account ?? null;
  const isAuthenticated =
    (neteaseSession?.status === 'authenticated' || neteaseSession?.status === 'offline_pending') &&
    account !== null;

  const handleClose = () => {
    setConfirmingLogout(false);
    setAccountModalOpen(false);
  };

  const handleNavigate = (
    target: 'cloud' | 'downloads' | 'messages' | 'security' | 'settings' | 'sources',
  ) => {
    setConfirmingLogout(false);
    setAccountModalOpen(false);
    setRoute(target);
  };

  const handleLogout = async () => {
    if (!neteaseSession) return;
    setLoggingOut(true);
    try {
      const updated = await logoutSourceAccountIpc(neteaseSession.packageId);
      if (updated) {
        applySessionUpdate(updated);
      }
      const nextPlayback = await fetchPlaybackState();
      if (nextPlayback) {
        applyCorePlayback(nextPlayback);
      }
      setConfirmingLogout(false);
      setAccountModalOpen(false);
    } catch (err) {
      reportError(err);
    } finally {
      setLoggingOut(false);
    }
  };

  const handleRecheck = async () => {
    if (!neteaseSession) return;
    setRechecking(true);
    try {
      const updated = await recheckSourceSessionIpc(neteaseSession.packageId);
      if (updated) {
        applySessionUpdate(updated);
      }
    } catch (err) {
      reportError(err);
    } finally {
      setRechecking(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="账户"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget) handleClose();
      }}
    >
      {/* 原版 DesktopAccountView：500×600，短窗限制在客户区内允许内部滚动 */}
      <div className="melox-sheet flex h-[600px] max-h-[calc(100vh-32px)] w-[500px] max-w-[calc(100vw-32px)] flex-col rounded-[16px]">
        <div className="shrink-0 px-[28px] pt-[28px] pb-[20px]">
          <h2 className="text-[28px] font-bold tracking-tight">账户</h2>
        </div>

        <div className="flex flex-1 flex-col gap-3 overflow-y-auto px-[20px]">
          {isAuthenticated ? (
            <>
              {neteaseSession?.status === 'offline_pending' && (
                <div className="flex items-center justify-between gap-2 rounded-[12px] bg-[var(--mx-group-fill)] px-3.5 py-2.5 text-[12.5px]">
                  <span className="text-[var(--mx-muted)]">
                    当前离线，恢复网络后可立即向服务端复核会话
                  </span>
                  <button
                    type="button"
                    disabled={rechecking}
                    onClick={() => void handleRecheck()}
                    className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[var(--mx-accent)] px-3 py-1 text-[12px] font-semibold text-white"
                  >
                    <RefreshCw size={12} className={rechecking ? 'animate-spin' : ''} />
                    {rechecking ? '复核中…' : '立即复核'}
                  </button>
                </div>
              )}
              <div className="overflow-hidden rounded-[12px] bg-[var(--mx-group-fill)]">
                <button
                  type="button"
                  onClick={() => handleNavigate('messages')}
                  className="flex h-[42px] w-full items-center justify-between px-3.5 text-[14px] hover:bg-[var(--mx-pill-hover)]"
                >
                  <span className="flex items-center gap-2.5">
                    <Mail size={16} className="text-[var(--mx-muted)]" />
                    私信
                  </span>
                  <ChevronRight size={15} className="text-[var(--mx-muted)]" />
                </button>
                <div className="ml-3 h-[1px] bg-[var(--mx-separator)]" />
                <button
                  type="button"
                  onClick={() => handleNavigate('cloud')}
                  className="flex h-[42px] w-full items-center justify-between px-3.5 text-[14px] hover:bg-[var(--mx-pill-hover)]"
                >
                  <span className="flex items-center gap-2.5">
                    <Cloud size={16} className="text-[var(--mx-muted)]" />
                    音乐云盘
                  </span>
                  <ChevronRight size={15} className="text-[var(--mx-muted)]" />
                </button>
                <div className="ml-3 h-[1px] bg-[var(--mx-separator)]" />
                <button
                  type="button"
                  onClick={() => handleNavigate('downloads')}
                  className="flex h-[42px] w-full items-center justify-between px-3.5 text-[14px] hover:bg-[var(--mx-pill-hover)]"
                >
                  <span className="flex items-center gap-2.5">
                    <Download size={16} className="text-[var(--mx-muted)]" />
                    下载
                  </span>
                  <ChevronRight size={15} className="text-[var(--mx-muted)]" />
                </button>
              </div>

              <div className="overflow-hidden rounded-[12px] bg-[var(--mx-group-fill)]">
                <button
                  type="button"
                  onClick={() => handleNavigate('security')}
                  className="flex h-[42px] w-full items-center justify-between px-3.5 text-[14px] hover:bg-[var(--mx-pill-hover)]"
                >
                  <span className="flex items-center gap-2.5">
                    <Settings size={16} className="text-[var(--mx-muted)]" />
                    账户设置
                  </span>
                  <ChevronRight size={15} className="text-[var(--mx-muted)]" />
                </button>
              </div>

              <div className="overflow-hidden rounded-[12px] bg-[var(--mx-group-fill)]">
                {!confirmingLogout ? (
                  <button
                    type="button"
                    onClick={() => setConfirmingLogout(true)}
                    className="flex h-[42px] w-full items-center justify-between px-3.5 text-[14px] hover:bg-[var(--mx-pill-hover)]"
                  >
                    <span className="font-medium text-[var(--mx-danger)]">退出登录</span>
                    <span className="truncate pl-4 text-[13px] text-[var(--mx-danger)]/75">
                      {account.displayName}
                    </span>
                  </button>
                ) : (
                  <div className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-[13px]">
                    <span className="text-[var(--mx-text)]">
                      确认退出「{account.displayName}」？本地音乐不受影响。
                    </span>
                    <div className="flex shrink-0 items-center gap-2">
                      <button
                        type="button"
                        onClick={() => setConfirmingLogout(false)}
                        className="rounded-full bg-[var(--mx-pill-hover)] px-3 py-1 text-[12px]"
                      >
                        取消
                      </button>
                      <button
                        type="button"
                        disabled={loggingOut}
                        onClick={() => void handleLogout()}
                        className="rounded-full bg-[var(--mx-danger)] px-3 py-1 text-[12px] font-semibold text-white"
                      >
                        {loggingOut ? '退出中…' : '确认退出'}
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </>
          ) : (
            <div className="flex flex-col items-center rounded-[12px] bg-[var(--mx-group-fill)] px-6 py-8 text-center">
              <div className="flex h-14 w-14 items-center justify-center rounded-full bg-[var(--mx-pill-active)] text-[var(--mx-muted)]">
                <User size={26} />
              </div>
              <h3 className="mt-4 text-[17px] font-semibold">登录网易云音乐</h3>
              <p className="mt-1.5 max-w-[320px] text-[13px] text-[var(--mx-muted)]">
                登录后可浏览我喜欢的音乐、自建与收藏歌单，并同步在线播放权益。本地音乐无需登录即可使用。
              </p>
              <button
                type="button"
                onClick={() => openLoginModal()}
                className="mt-5 rounded-full bg-[var(--mx-accent)] px-6 py-2 text-[13.5px] font-semibold text-white transition hover:opacity-90"
              >
                登录网易云音乐
              </button>
              <button
                type="button"
                onClick={() => handleNavigate('sources')}
                className="mt-2.5 text-[12.5px] text-[var(--mx-muted)] hover:text-[var(--mx-text)]"
              >
                管理音源插件与离线导入
              </button>
            </div>
          )}
        </div>

        {/* 右下 80×30 红底白字胶囊“完成”，距右下 16px */}
        <div className="flex shrink-0 justify-end p-4">
          <button
            type="button"
            onClick={handleClose}
            className="flex h-[30px] w-[80px] items-center justify-center rounded-full bg-[var(--mx-accent)] text-[13px] font-semibold text-white transition hover:opacity-90"
          >
            完成
          </button>
        </div>
      </div>
    </div>
  );
}

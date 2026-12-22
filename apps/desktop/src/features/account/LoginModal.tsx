import { useCallback, useEffect, useRef, useState } from 'react';
import { Globe, QrCode, RefreshCw, Smartphone } from 'lucide-react';
import {
  cancelQrLoginIpc,
  cancelWebLoginIpc,
  chooseMusicPathIpc,
  commitStagedSourceIpc,
  ensureOfficialSourceIpc,
  type EnsureSourceOutcomeDto,
  previewMeisourceFileIpc,
  type QrLoginSnapshotDto,
  type SourceInstallPreviewDto,
  startQrLoginIpc,
  startWebLoginIpc,
  subscribeLoginState,
  toggleSourceEnabledIpc,
} from '../../api/bridge';
import { usePlayerStore } from '../../stores/usePlayerStore';
import { SourceApprovalCard } from '../sources/SourceApprovalCard';

const NETEASE_PACKAGE_ID = 'org.meilox.source.netease';

type LoginTab = 'qr' | 'sms';

export function LoginModal() {
  const {
    loginModalOpen,
    closeLoginModal,
    installedSources,
    setInstalledSources,
    setActiveSource,
    setRoute,
  } = usePlayerStore();

  const [tab, setTab] = useState<LoginTab>('qr');
  const [sourceOutcome, setSourceOutcome] = useState<EnsureSourceOutcomeDto | null>(null);
  const [sourceBusy, setSourceBusy] = useState(false);
  const [qrState, setQrState] = useState<QrLoginSnapshotDto | null>(null);
  const [webAuthNotice, setWebAuthNotice] = useState<string | null>(null);
  const activeAttemptRef = useRef<number>(0);
  const completedRef = useRef<boolean>(false);

  const beginQrFlow = useCallback(async () => {
    setWebAuthNotice(null);
    try {
      const snap = await startQrLoginIpc(NETEASE_PACKAGE_ID);
      if (snap) {
        activeAttemptRef.current = snap.attemptId;
        setQrState(snap);
      } else {
        setQrState({
          attemptId: 0,
          packageId: NETEASE_PACKAGE_ID,
          stage: 'error',
          message: '当前运行在非桌面预览环境，请在 Linux 桌面端发起真实扫码登录',
          retryable: true,
        });
      }
    } catch (err) {
      setQrState({
        attemptId: activeAttemptRef.current,
        packageId: NETEASE_PACKAGE_ID,
        stage: 'error',
        message: `发起扫码失败：${String(err)}`,
        retryable: true,
      });
    }
  }, []);

  const ensureNeteaseReady = useCallback(
    async (approveSha256?: string) => {
      setSourceBusy(true);
      try {
        const outcome = await ensureOfficialSourceIpc(NETEASE_PACKAGE_ID, approveSha256);
        if (!outcome) {
          setSourceOutcome({
            status: 'offline',
            packageId: NETEASE_PACKAGE_ID,
            providerId: 'netease',
            message: '当前处于非桌面环境，无法连接官方音源注册表',
            availableActions: ['continue_local'],
            installedSources: usePlayerStore.getState().installedSources,
          });
          return;
        }
        setInstalledSources(outcome.installedSources);
        if (outcome.status === 'ready') {
          setSourceOutcome(null);
          setActiveSource('netease');
          await beginQrFlow();
        } else {
          setSourceOutcome(outcome);
        }
      } catch (err) {
        setSourceOutcome({
          status: 'failed',
          packageId: NETEASE_PACKAGE_ID,
          providerId: 'netease',
          message: `获取网易云官方音源失败：${String(err)}`,
          availableActions: ['retry', 'import_offline_file', 'continue_local'],
          installedSources: usePlayerStore.getState().installedSources,
        });
      } finally {
        setSourceBusy(false);
      }
    },
    [beginQrFlow, setActiveSource, setInstalledSources],
  );

  // 打开弹窗时仅初始化一次：注册事件监听，检查官方音源并在就绪后立即生成二维码。
  useEffect(() => {
    if (!loginModalOpen) return;
    completedRef.current = false;
    setTab('qr');
    setWebAuthNotice(null);
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void subscribeLoginState((snap) => {
      if (disposed || snap.packageId !== NETEASE_PACKAGE_ID) return;
      if (snap.attemptId < activeAttemptRef.current) return;
      activeAttemptRef.current = snap.attemptId;
      setQrState(snap);
      if (snap.stage === 'authenticated') {
        completedRef.current = true;
        setActiveSource('netease');
        closeLoginModal();
        const target = usePlayerStore.getState().returnRouteAfterLogin;
        if (target) {
          setRoute(target);
        }
      }
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });

    const alreadyReady = usePlayerStore
      .getState()
      .installedSources.some((s) => s.packageId === NETEASE_PACKAGE_ID && s.enabled);
    if (alreadyReady) {
      setSourceOutcome(null);
      void beginQrFlow();
    } else {
      void ensureNeteaseReady();
    }

    return () => {
      disposed = true;
      unlisten?.();
      if (!completedRef.current) {
        void cancelQrLoginIpc();
        void cancelWebLoginIpc();
      }
    };
  }, [loginModalOpen, beginQrFlow, ensureNeteaseReady, closeLoginModal, setActiveSource, setRoute]);

  if (!loginModalOpen) return null;

  const handleClose = () => {
    void cancelQrLoginIpc();
    void cancelWebLoginIpc();
    setSourceOutcome(null);
    setQrState(null);
    closeLoginModal();
  };

  const handleStartWebLogin = async () => {
    setWebAuthNotice('正在打开独立隐私模式的网易云官网登录窗口…');
    try {
      const label = await startWebLoginIpc(NETEASE_PACKAGE_ID);
      if (!label) {
        setWebAuthNotice('当前处于非桌面环境，请在 Linux 桌面端发起官网登录。');
      } else {
        setWebAuthNotice('已在独立隔离窗口打开网易云官网，完成登录后窗口将自动关闭并验证身份。');
      }
    } catch (err) {
      setWebAuthNotice(`官网登录启动失败：${String(err)}`);
    }
  };

  const handleApprovePreview = async (preview: SourceInstallPreviewDto) => {
    setSourceBusy(true);
    try {
      const updated = await commitStagedSourceIpc(preview.packageId, preview.sha256);
      if (updated) {
        setInstalledSources(updated);
        setSourceOutcome(null);
        setActiveSource(preview.providerId);
        await beginQrFlow();
      }
    } finally {
      setSourceBusy(false);
    }
  };

  const handleEnableSource = async (packageId: string) => {
    setSourceBusy(true);
    try {
      const updated = await toggleSourceEnabledIpc(packageId, true);
      if (updated) {
        setInstalledSources(updated);
        setSourceOutcome(null);
        setActiveSource('netease');
        await beginQrFlow();
      }
    } finally {
      setSourceBusy(false);
    }
  };

  const handleOfflineImport = async () => {
    const path = await chooseMusicPathIpc(false);
    if (!path) return;
    setSourceBusy(true);
    try {
      const preview = await previewMeisourceFileIpc(path);
      if (preview) {
        setSourceOutcome({
          status: 'needs_approval',
          packageId: preview.packageId,
          providerId: preview.providerId,
          preview,
          message: `已核验本地音源包 ${preview.name} v${preview.version}，请确认权限后安装`,
          availableActions: ['approve_and_install', 'continue_local'],
          installedSources,
        });
      }
    } catch (err) {
      setSourceOutcome({
        status: 'corrupt_package',
        packageId: NETEASE_PACKAGE_ID,
        providerId: 'netease',
        message: `本地音源包校验失败：${String(err)}`,
        availableActions: ['retry', 'import_offline_file', 'continue_local'],
        installedSources,
      });
    } finally {
      setSourceBusy(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="登录网易云音乐"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget) handleClose();
      }}
    >
      {/* 原版 DesktopLoginView：600×540 最小，680×620 理想尺寸 */}
      <div className="melox-sheet flex max-h-[calc(100vh-32px)] min-h-[500px] w-[660px] max-w-[calc(100vw-32px)] flex-col rounded-[16px]">
        <div className="flex shrink-0 items-center justify-between border-b border-[var(--mx-separator)] px-6 py-4">
          <button
            type="button"
            onClick={handleClose}
            className="text-[14px] font-medium text-[var(--mx-muted)] hover:text-[var(--mx-text)]"
          >
            取消
          </button>
          <h2 className="text-[16px] font-semibold">登录网易云音乐</h2>
          <div className="w-8" />
        </div>

        <div className="flex flex-1 flex-col items-center justify-center overflow-y-auto px-7 py-6">
          {sourceOutcome ? (
            <div className="w-full max-w-[540px]">
              <SourceApprovalCard
                outcome={sourceOutcome}
                busy={sourceBusy}
                onApprove={(preview) => void handleApprovePreview(preview)}
                onEnable={(pkg) => void handleEnableSource(pkg)}
                onRetry={() => void ensureNeteaseReady()}
                onImportOffline={() => void handleOfflineImport()}
                onContinueLocal={() => {
                  handleClose();
                  setRoute('local');
                }}
              />
            </div>
          ) : (
            <div className="flex w-full max-w-[440px] flex-col items-center">
              {/* 原版分段切换：扫码登录（默认）/ 短信登录 */}
              <div
                role="tablist"
                aria-label="登录方式"
                className="mb-6 grid w-[240px] grid-cols-2 rounded-[10px] bg-[var(--mx-group-fill)] p-1 text-[13px] font-medium"
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={tab === 'qr'}
                  onClick={() => setTab('qr')}
                  className={`flex items-center justify-center gap-1.5 rounded-[8px] py-1.5 transition ${
                    tab === 'qr'
                      ? 'bg-[var(--mx-accent)] text-white'
                      : 'text-[var(--mx-muted)] hover:text-[var(--mx-text)]'
                  }`}
                >
                  <QrCode size={14} /> 扫码登录
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={tab === 'sms'}
                  onClick={() => setTab('sms')}
                  className={`flex items-center justify-center gap-1.5 rounded-[8px] py-1.5 transition ${
                    tab === 'sms'
                      ? 'bg-[var(--mx-accent)] text-white'
                      : 'text-[var(--mx-muted)] hover:text-[var(--mx-text)]'
                  }`}
                >
                  <Smartphone size={14} /> 短信登录
                </button>
              </div>

              {tab === 'qr' ? (
                <div className="flex flex-col items-center text-center">
                  {/* 224×224 高对比白底二维码（含 16px 安静区，深浅色均保证手机扫码成功率） */}
                  <div className="relative flex h-[224px] w-[224px] items-center justify-center rounded-[14px] bg-white p-4 shadow-sm">
                    {qrState?.qrMatrix ? (
                      <svg
                        viewBox={`0 0 ${qrState.qrMatrix.size} ${qrState.qrMatrix.size}`}
                        className="h-full w-full"
                        shapeRendering="crispEdges"
                        role="img"
                        aria-label="网易云音乐扫码登录二维码"
                      >
                        <rect width="100%" height="100%" fill="#ffffff" />
                        <path d={qrState.qrMatrix.svgPath} fill="#000000" />
                      </svg>
                    ) : (
                      <div className="flex flex-col items-center gap-2 text-[#52525b]">
                        <QrCode size={36} className="opacity-40" />
                        <span className="text-[12px]">
                          {qrState?.stage === 'verifying'
                            ? '正在验证身份…'
                            : qrState?.stage === 'expired'
                              ? '二维码已过期'
                              : qrState?.stage === 'error'
                                ? '获取失败'
                                : '正在加载二维码…'}
                        </span>
                      </div>
                    )}

                    {qrState?.stage === 'waiting_confirm' && (
                      <div className="absolute inset-0 flex items-center justify-center rounded-[14px] bg-white/90 px-4 text-[13.5px] font-semibold text-[#111827]">
                        已扫码，请在手机上点击确认
                      </div>
                    )}
                  </div>

                  <p className="mt-4 text-[14px] font-medium text-[var(--mx-text)]">
                    {qrState?.message || '请使用网易云音乐 App 扫码登录'}
                  </p>
                  <p className="mt-1 text-[12px] text-[var(--mx-muted)]">
                    打开手机网易云音乐 → 右上角或侧栏扫一扫
                  </p>

                  <button
                    type="button"
                    onClick={() => void beginQrFlow()}
                    className="mt-4 inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-group-fill)] px-4 py-1.5 text-[13px] font-medium hover:bg-[var(--mx-pill-active)]"
                  >
                    <RefreshCw size={14} /> 刷新二维码
                  </button>
                </div>
              ) : (
                <div className="flex w-full flex-col items-center rounded-[12px] bg-[var(--mx-group-fill)] p-6 text-center">
                  <Smartphone size={28} className="text-[var(--mx-muted)]" />
                  <h3 className="mt-3 text-[15px] font-semibold">Linux 桌面端暂不支持短信验证码登录</h3>
                  <p className="mt-2 text-[13px] leading-relaxed text-[var(--mx-muted)]">
                    官方网易云音源的短信验证依赖移动端风控与设备 SDK，开源 Linux 桌面端不引入闭源私有二进制，也不会伪造短信验证请求。请使用手机 App 扫码登录。
                  </p>
                  <button
                    type="button"
                    onClick={() => setTab('qr')}
                    className="mt-4 rounded-full bg-[var(--mx-accent)] px-5 py-2 text-[13px] font-semibold text-white hover:opacity-90"
                  >
                    返回扫码登录
                  </button>
                </div>
              )}

              {webAuthNotice && (
                <p className="mt-4 rounded-[10px] bg-[var(--mx-group-fill)] px-3.5 py-2 text-center text-[12px] text-[var(--mx-muted)]">
                  {webAuthNotice}
                </p>
              )}
            </div>
          )}
        </div>

        <div className="flex shrink-0 items-center justify-between border-t border-[var(--mx-separator)] px-6 py-3.5 text-[12.5px]">
          <span className="text-[var(--mx-muted)]">凭据仅在本地加密保存，不写入日志</span>
          <button
            type="button"
            onClick={() => void handleStartWebLogin()}
            className="inline-flex items-center gap-1.5 font-medium text-[var(--mx-accent)] hover:underline"
          >
            <Globe size={14} /> 官网登录
          </button>
        </div>
      </div>
    </div>
  );
}

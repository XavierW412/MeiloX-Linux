import { ShieldAlert, ShieldCheck } from 'lucide-react';
import type { EnsureSourceAction, EnsureSourceOutcomeDto, SourceInstallPreviewDto } from '../../api/bridge';

interface SourceApprovalCardProps {
  outcome: EnsureSourceOutcomeDto;
  busy?: boolean;
  onApprove?: (preview: SourceInstallPreviewDto) => void;
  onEnable?: (packageId: string) => void;
  onRetry?: () => void;
  onImportOffline?: () => void;
  onContinueLocal?: () => void;
  onDismiss?: () => void;
}

export function SourceApprovalCard({
  outcome,
  busy = false,
  onApprove,
  onEnable,
  onRetry,
  onImportOffline,
  onContinueLocal,
  onDismiss,
}: SourceApprovalCardProps) {
  const preview = outcome.preview ?? null;
  const has = (action: EnsureSourceAction) => outcome.availableActions.includes(action);
  const isErrorLike =
    outcome.status === 'offline' ||
    outcome.status === 'corrupt_package' ||
    outcome.status === 'failed';

  return (
    <section
      role="region"
      aria-label="音源核验与权限确认"
      className="glass-surface rounded-[20px] p-5"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          {isErrorLike ? (
            <ShieldAlert size={18} className="mt-0.5 shrink-0 text-amber-500" />
          ) : (
            <ShieldCheck size={18} className="mt-0.5 shrink-0 text-[var(--mx-accent)]" />
          )}
          <div>
            <h2 className="text-[15px] font-semibold">
              {preview ? `${preview.name} · 安装与权限核验` : '官方音源状态'}
            </h2>
            <p className="mt-1 text-[13px] text-[var(--mx-text-muted)]">{outcome.message}</p>
          </div>
        </div>
        {onDismiss && (
          <button
            type="button"
            onClick={onDismiss}
            className="rounded-full px-2.5 py-1 text-[12px] text-[var(--mx-text-muted)] hover:bg-[var(--mx-pill-hover)]"
          >
            关闭
          </button>
        )}
      </div>

      {preview && (
        <div className="mt-4 flex flex-col gap-3 rounded-xl bg-black/[0.03] p-4 text-[12.5px] dark:bg-white/[0.04]">
          <div className="grid gap-2 sm:grid-cols-2">
            <div>
              <span className="text-[var(--mx-text-muted)]">包标识：</span>
              <span className="font-mono">{preview.packageId}</span>
            </div>
            <div>
              <span className="text-[var(--mx-text-muted)]">版本：</span>
              <span>
                {preview.existingVersion
                  ? `v${preview.existingVersion} → v${preview.version}`
                  : `v${preview.version}`}{' '}
                (API {preview.apiVersion})
              </span>
            </div>
            <div className="sm:col-span-2">
              <span className="text-[var(--mx-text-muted)]">来源：</span>
              <span className="break-all">
                {preview.origin === 'official_registry'
                  ? `官方仓库 (${preview.repository ?? 'MeiloX-Source-Registry'})`
                  : '本地离线 .meisource 文件'}
              </span>
            </div>
            <div className="sm:col-span-2">
              <span className="text-[var(--mx-text-muted)]">SHA-256：</span>
              <span className="break-all font-mono text-[11.5px]">{preview.sha256}</span>
            </div>
          </div>

          <div className="border-t border-black/5 pt-3 dark:border-white/10">
            <div className="font-medium">申请权限</div>
            <ul className="mt-1.5 flex flex-col gap-1 text-[var(--mx-text-muted)]">
              <li>
                网络白名单（{preview.permissions.network.length}）：
                {preview.permissions.network.length > 0
                  ? preview.permissions.network.join('、')
                  : '无（纯离线）'}
              </li>
              <li>
                隔离存储：{preview.permissions.storage ? '允许加密隔离存储' : '不允许写入存储'}
              </li>
              {preview.permissions.effects.length > 0 && (
                <li>宿主效果：{preview.permissions.effects.join('、')}</li>
              )}
              {preview.permissions.nativeSdks.length > 0 && (
                <li>原生协议 SDK：{preview.permissions.nativeSdks.join('、')}</li>
              )}
            </ul>
          </div>

          {preview.existingVersion &&
            (preview.permissionDiff.addedNetwork.length > 0 ||
              preview.permissionDiff.addedEffects.length > 0 ||
              preview.permissionDiff.addedNativeSdks.length > 0 ||
              preview.permissionDiff.storageChanged) && (
              <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-[12px]">
                <div className="font-semibold text-amber-700 dark:text-amber-300">
                  本次更新新增或变更权限
                </div>
                {preview.permissionDiff.addedNetwork.length > 0 && (
                  <div className="mt-1">
                    新增网络域名：{preview.permissionDiff.addedNetwork.join('、')}
                  </div>
                )}
                {preview.permissionDiff.addedEffects.length > 0 && (
                  <div className="mt-1">
                    新增宿主效果：{preview.permissionDiff.addedEffects.join('、')}
                  </div>
                )}
                {preview.permissionDiff.addedNativeSdks.length > 0 && (
                  <div className="mt-1">
                    新增原生 SDK：{preview.permissionDiff.addedNativeSdks.join('、')}
                  </div>
                )}
                {preview.permissionDiff.storageChanged && (
                  <div className="mt-1">
                    存储权限变化：
                    {preview.permissionDiff.storageChanged[0] ? '允许' : '禁用'} →{' '}
                    {preview.permissionDiff.storageChanged[1] ? '允许' : '禁用'}
                  </div>
                )}
              </div>
            )}
        </div>
      )}

      <div className="mt-4 flex flex-wrap gap-2.5">
        {has('approve_and_install') && preview && onApprove && (
          <button
            type="button"
            disabled={busy}
            onClick={() => onApprove(preview)}
            className="rounded-full bg-[var(--mx-accent)] px-4 py-2 text-[12.5px] font-semibold text-white transition hover:opacity-90 disabled:opacity-50"
          >
            {busy ? '安装中…' : '确认权限并安装'}
          </button>
        )}
        {has('enable') && onEnable && (
          <button
            type="button"
            disabled={busy}
            onClick={() => onEnable(outcome.packageId)}
            className="rounded-full bg-[var(--mx-accent)] px-4 py-2 text-[12.5px] font-semibold text-white transition hover:opacity-90 disabled:opacity-50"
          >
            重新启用
          </button>
        )}
        {has('retry') && onRetry && (
          <button
            type="button"
            disabled={busy}
            onClick={onRetry}
            className="rounded-full bg-[var(--mx-accent)] px-4 py-2 text-[12.5px] font-semibold text-white transition hover:opacity-90 disabled:opacity-50"
          >
            重试获取
          </button>
        )}
        {has('import_offline_file') && onImportOffline && (
          <button
            type="button"
            disabled={busy}
            onClick={onImportOffline}
            className="rounded-full bg-[var(--mx-pill-hover)] px-4 py-2 text-[12.5px] font-medium hover:bg-[var(--mx-pill-active)]"
          >
            从本地导入 .meisource
          </button>
        )}
        {has('continue_local') && onContinueLocal && (
          <button
            type="button"
            disabled={busy}
            onClick={onContinueLocal}
            className="rounded-full bg-[var(--mx-pill-hover)] px-4 py-2 text-[12.5px] font-medium hover:bg-[var(--mx-pill-active)]"
          >
            继续使用本地音乐
          </button>
        )}
      </div>
    </section>
  );
}

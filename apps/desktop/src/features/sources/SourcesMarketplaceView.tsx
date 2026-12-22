import { useEffect, useState } from 'react';
import {
  CheckCircle2,
  DownloadCloud,
  FileUp,
  Globe,
  Plug,
  Power,
  RefreshCw,
  ShieldCheck,
  Trash2,
} from 'lucide-react';
import {
  fetchRegistryIndexIpc,
  installMeisourceFileIpc,
  installRegistrySourceIpc,
  openPluginWebAuthIpc,
  type RegistrySourceEntryDto,
  removeSourceIpc,
  toggleSourceEnabledIpc,
} from '../../api/bridge';
import { usePlayerStore } from '../../stores/usePlayerStore';

const DEFAULT_OFFICIAL_SOURCES: RegistrySourceEntryDto[] = [
  {
    packageId: 'org.meilox.source.netease',
    providerId: 'netease',
    name: '网易云音乐',
    repository: 'https://github.com/MeiloX/MeiloX-Netease-Source',
    packagePath: 'netease.meisource',
    apiVersion: 2,
  },
  {
    packageId: 'org.meilox.qqmusic',
    providerId: 'qqmusic',
    name: 'QQ 音乐',
    repository: 'https://github.com/MeiloX/MeiloX-QQMusic-Source',
    packagePath: 'qq-music.meisource',
    apiVersion: 2,
  },
  {
    packageId: 'org.meilox.kugou',
    providerId: 'kugou',
    name: '酷狗概念版',
    repository: 'https://github.com/MeiloX/MeiloX-Kugou-Source',
    packagePath: 'kugou.meisource',
    apiVersion: 2,
  },
];

export function SourcesMarketplaceView() {
  const { installedSources, setInstalledSources, setActiveSource } = usePlayerStore();
  const [registry, setRegistry] = useState<RegistrySourceEntryDto[]>(DEFAULT_OFFICIAL_SOURCES);
  const [importPath, setImportPath] = useState('');
  const [busyId, setBusyId] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  useEffect(() => {
    void fetchRegistryIndexIpc().then((index) => {
      if (index && index.sources.length > 0) {
        setRegistry(index.sources);
      }
    });
  }, []);

  const handleInstallRegistry = async (entry: RegistrySourceEntryDto) => {
    setBusyId(entry.packageId);
    setStatusMessage(null);
    try {
      const updated = await installRegistrySourceIpc(entry);
      if (updated) {
        setInstalledSources(updated);
        setStatusMessage(`已校验 SHA-256 并安全安装 ${entry.name} (API ${entry.apiVersion})`);
      }
    } catch (err) {
      setStatusMessage(`安装失败：${String(err)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleImportLocalFile = async () => {
    if (!importPath.trim()) return;
    setBusyId('import-file');
    setStatusMessage(null);
    try {
      const updated = await installMeisourceFileIpc(importPath.trim());
      if (updated) {
        setInstalledSources(updated);
        setImportPath('');
        setStatusMessage('已导入并激活本地 .meisource 插件');
      }
    } catch (err) {
      setStatusMessage(`导入失败：${String(err)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleToggle = async (packageId: string, enabled: boolean) => {
    const updated = await toggleSourceEnabledIpc(packageId, !enabled);
    if (updated) setInstalledSources(updated);
  };

  const handleRemove = async (packageId: string) => {
    const updated = await removeSourceIpc(packageId);
    if (updated) setInstalledSources(updated);
  };

  return (
    <div className="flex flex-col gap-6">
      {statusMessage && (
        <div className="glass-surface flex items-center gap-2 rounded-2xl px-4 py-3 text-[13px] font-medium">
          <ShieldCheck size={16} className="text-[var(--mx-accent)]" />
          <span>{statusMessage}</span>
        </div>
      )}

      <section className="glass-surface rounded-[20px] p-5">
        <div className="mb-3 flex items-center justify-between">
          <div className="flex items-center gap-2 text-[15px] font-semibold">
            <FileUp size={17} className="text-[var(--mx-accent)]" />
            从本地导入 `.meisource` 音源包
          </div>
          <span className="text-[11.5px] text-[var(--mx-text-muted)]">
            QuickJS 沙箱 · 32 MiB 堆上限 · HTTPS:443 白名单
          </span>
        </div>
        <div className="flex flex-wrap gap-2.5">
          <input
            type="text"
            value={importPath}
            onChange={(e) => setImportPath(e.target.value)}
            placeholder="输入 .meisource 文件绝对路径，例如 fixtures/plugins/offline-mock.meisource"
            className="min-w-[260px] flex-1 rounded-full bg-[var(--mx-pill-hover)] px-4 py-2 text-[13px] outline-none"
          />
          <button
            type="button"
            disabled={busyId === 'import-file'}
            onClick={() => void handleImportLocalFile()}
            className="rounded-full bg-[var(--mx-accent)] px-5 py-2 text-[13px] font-semibold text-white transition hover:opacity-90 disabled:opacity-50"
          >
            核验并导入
          </button>
        </div>
      </section>

      <section className="glass-surface overflow-hidden rounded-[20px]">
        <div className="border-b border-black/5 px-5 py-3.5 text-[14px] font-semibold dark:border-white/10">
          已安装音源（{installedSources.length + 1}）
        </div>

        <div className="flex items-center justify-between px-5 py-3.5">
          <div>
            <div className="flex items-center gap-2 text-[14px] font-semibold">
              <Plug size={15} className="text-[var(--mx-accent)]" />
              本地音乐 (local)
              <span className="rounded-full bg-[var(--mx-pill-hover)] px-2 py-0.5 text-[11px] font-medium">
                宿主内置
              </span>
            </div>
            <div className="mt-0.5 text-[12px] text-[var(--mx-text-muted)]">
              不可移除 · 支持 FLAC / ALAC / MP3 / M4A / OGG / WAV 离线扫描与伴生歌词
            </div>
          </div>
          <button
            type="button"
            onClick={() => setActiveSource('local')}
            className="rounded-full bg-[var(--mx-pill-hover)] px-3.5 py-1.5 text-[12px] font-medium hover:bg-[var(--mx-pill-active)]"
          >
            设为当前源
          </button>
        </div>

        {installedSources.map((src) => (
          <div
            key={src.packageId}
            className="flex flex-wrap items-center justify-between gap-3 border-t border-black/5 px-5 py-3.5 dark:border-white/10"
          >
            <div className="min-w-0">
              <div className="flex items-center gap-2 text-[14px] font-semibold">
                <span>{src.name}</span>
                <span className="rounded-full bg-[var(--mx-pill-hover)] px-2 py-0.5 text-[11px]">
                  v{src.version} · API {src.apiVersion}
                </span>
              </div>
              <div className="mt-0.5 text-[12px] text-[var(--mx-text-muted)]">
                {src.packageId} · 授权域名：{src.networkGrants.length > 0 ? src.networkGrants.slice(0, 3).join(', ') : '纯离线'}
              </div>
            </div>
            <div className="flex items-center gap-2">
              {src.networkGrants.length > 0 && (
                <button
                  type="button"
                  onClick={() =>
                    void openPluginWebAuthIpc(
                      src.packageId,
                      `https://${src.networkGrants[0].replace(/^\*\./, '')}`,
                      `${src.name} 独立网页登录`,
                    )
                  }
                  className="flex items-center gap-1 rounded-full bg-[var(--mx-pill-hover)] px-3 py-1.5 text-[12px] font-medium hover:bg-[var(--mx-pill-active)]"
                >
                  <Globe size={13} />
                  网页登录
                </button>
              )}
              <button
                type="button"
                onClick={() => setActiveSource(src.providerId)}
                className="rounded-full bg-[var(--mx-pill-hover)] px-3 py-1.5 text-[12px] font-medium hover:bg-[var(--mx-pill-active)]"
              >
                切换浏览
              </button>
              <button
                type="button"
                aria-label={src.enabled ? '停用音源' : '启用音源'}
                onClick={() => void handleToggle(src.packageId, src.enabled)}
                className={`rounded-full p-2 transition ${
                  src.enabled
                    ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400'
                    : 'bg-[var(--mx-pill-hover)] opacity-60'
                }`}
              >
                <Power size={14} />
              </button>
              <button
                type="button"
                aria-label={`移除 ${src.name}`}
                onClick={() => void handleRemove(src.packageId)}
                className="rounded-full p-2 text-rose-500 transition hover:bg-rose-500/10"
              >
                <Trash2 size={14} />
              </button>
            </div>
          </div>
        ))}
      </section>

      <section className="glass-surface overflow-hidden rounded-[20px]">
        <div className="flex items-center justify-between border-b border-black/5 px-5 py-3.5 dark:border-white/10">
          <div className="text-[14px] font-semibold">MeiloX 官方插件市场 (MeiloX-Source-Registry)</div>
          <span className="text-[12px] text-[var(--mx-text-muted)]">
            按官方仓库 SHA-256 校验安装
          </span>
        </div>
        <div className="grid grid-cols-1 gap-3 p-4 md:grid-cols-3">
          {registry.map((entry) => {
            const installed = installedSources.some((s) => s.packageId === entry.packageId);
            const isBusy = busyId === entry.packageId;
            return (
              <div
                key={entry.packageId}
                className="flex flex-col justify-between rounded-2xl border border-black/5 bg-black/[0.02] p-4 dark:border-white/10 dark:bg-white/[0.03]"
              >
                <div>
                  <div className="flex items-center justify-between">
                    <span className="text-[15px] font-semibold">{entry.name}</span>
                    <span className="rounded-full bg-[var(--mx-pill-hover)] px-2 py-0.5 text-[11px]">
                      API {entry.apiVersion}
                    </span>
                  </div>
                  <div className="mt-1 truncate text-[12px] text-[var(--mx-text-muted)]">
                    {entry.packageId}
                  </div>
                </div>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => void handleInstallRegistry(entry)}
                  className="mt-4 flex items-center justify-center gap-1.5 rounded-full bg-[var(--mx-accent)] px-4 py-2 text-[12.5px] font-semibold text-white transition hover:opacity-90 disabled:opacity-50"
                >
                  {isBusy ? (
                    <RefreshCw size={14} className="animate-spin" />
                  ) : installed ? (
                    <CheckCircle2 size={14} />
                  ) : (
                    <DownloadCloud size={14} />
                  )}
                  {isBusy ? '下载并校验中…' : installed ? '重新安装 / 更新' : '安装插件'}
                </button>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}

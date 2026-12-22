import { useState } from 'react';
import { FolderSearch, Play, RefreshCw } from 'lucide-react';
import { chooseMusicPathIpc } from '../../api/bridge';
import { usePlayerStore } from '../../stores/usePlayerStore';

export function LocalMusicView({ showScanner = true }: { showScanner?: boolean }) {
  const { localFolders, localTracks, scanningLocal, scanLocalFolder, playTrackList, reportError } =
    usePlayerStore();
  const [folderInput, setFolderInput] = useState(localFolders[0] ?? '~/音乐');

  return (
    <div className="flex flex-col gap-5">
      {showScanner && <section className="glass-surface rounded-[20px] p-5">
        <div className="mb-3 flex items-center gap-2 text-[15px] font-semibold">
          <FolderSearch size={18} className="text-[var(--mx-accent)]" />
          本地音乐目录扫描
        </div>
        <div className="flex flex-wrap gap-2.5">
          <input
            type="text"
            value={folderInput}
            onChange={(e) => setFolderInput(e.target.value)}
            aria-label="音乐目录"
            placeholder="输入音乐目录路径"
            className="min-w-0 flex-1 rounded-full bg-[var(--mx-pill-hover)] px-4 py-2 text-[13.5px] outline-none"
          />
          <button type="button" disabled={scanningLocal} className="rounded-full bg-[var(--mx-pill-hover)] px-4 py-2 text-sm" onClick={() => {
            void chooseMusicPathIpc(true).then((path) => {
              if (path) { setFolderInput(path); void scanLocalFolder(path); }
            }).catch(reportError);
          }}>选择目录</button>
          <button
            type="button"
            disabled={scanningLocal}
            onClick={() => void scanLocalFolder(folderInput)}
            className="flex items-center gap-2 rounded-full bg-[var(--mx-accent)] px-5 py-2 text-[13.5px] font-semibold text-white transition hover:opacity-90 disabled:opacity-50"
          >
            <RefreshCw size={15} className={scanningLocal ? 'animate-spin' : ''} />
            {scanningLocal ? '扫描中…' : '扫描目录'}
          </button>
        </div>
        {localFolders.length > 0 && (
          <div className="mt-3 flex flex-wrap gap-2 text-[12px] text-[var(--mx-text-muted)]">
            {localFolders.map((dir) => (
              <span key={dir} className="rounded-full bg-[var(--mx-pill-hover)] px-3 py-1">
                {dir}
              </span>
            ))}
          </div>
        )}
      </section>}

      <section className="glass-surface overflow-hidden rounded-[20px]">
        <div className="border-b border-black/5 px-5 py-3 text-[13px] font-medium text-[var(--mx-text-muted)] dark:border-white/10">
          已索引本地曲目（{localTracks.length} 首）
        </div>
        {localTracks.length === 0 ? (
          <div className="px-5 py-10 text-center text-[13.5px] text-[var(--mx-text-muted)]">
            尚未扫描到本地 FLAC / MP3 / M4A / OGG / WAV 文件。请在上方输入目录开始扫描。
          </div>
        ) : (
          localTracks.map((track, idx) => (
            <button
              key={track.id}
              type="button"
              onClick={() => playTrackList(localTracks, idx)}
              className="flex w-full items-center justify-between px-5 py-3 text-left transition hover:bg-[var(--mx-pill-hover)]"
            >
              <div className="flex min-w-0 items-center gap-3.5">
                {track.artworkUri ? (
                  <img
                    src={track.artworkUri}
                    alt={track.title}
                    className="h-10 w-10 shrink-0 rounded-lg object-cover"
                  />
                ) : (
                  <div
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg text-white"
                    style={{
                      background: `linear-gradient(135deg, ${track.palette[0]}, ${track.palette[1]})`,
                    }}
                  >
                    <Play size={14} fill="currentColor" />
                  </div>
                )}
                <div className="min-w-0">
                  <div className="truncate text-[14px] font-semibold">{track.title}</div>
                  <div className="truncate text-[12px] text-[var(--mx-text-muted)]">
                    {track.artist} · {track.album}
                  </div>
                </div>
              </div>
              <span className="shrink-0 rounded-full bg-[var(--mx-pill-hover)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--mx-text-muted)]">
                {track.quality}
              </span>
            </button>
          ))
        )}
      </section>
    </div>
  );
}

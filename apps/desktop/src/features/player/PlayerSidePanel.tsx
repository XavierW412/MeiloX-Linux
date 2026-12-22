import { ListMusic, MessageSquareQuote, Music2, X } from 'lucide-react';
import { usePlayerStore } from '../../stores/usePlayerStore';

export function PlayerSidePanel() {
  const {
    sidePanel,
    closeSidePanel,
    tracks,
    currentIndex,
    lyrics,
    positionMs,
    seek,
    selectTrack,
  } = usePlayerStore();

  if (sidePanel === 'none') return null;

  const activeLineIndex = lyrics.lines.findIndex(
    (line, index) =>
      positionMs >= line.startMs &&
      positionMs < (lyrics.lines[index + 1]?.startMs ?? line.endMs + 2000),
  );

  return (
    <aside
      aria-label={sidePanel === 'lyrics' ? '歌词侧栏' : '播放队列侧栏'}
      className="melox-right-panel melox-right-panel-responsive flex h-full shrink-0 flex-col"
    >
      <div className="flex h-[44px] shrink-0 items-center justify-between border-b border-[var(--mx-separator)] px-4">
        <div className="flex items-center gap-2 text-[13px] font-semibold">
          {sidePanel === 'lyrics' ? (
            <>
              <MessageSquareQuote size={15} className="text-[var(--mx-accent)]" />
              <span>歌词</span>
            </>
          ) : (
            <>
              <ListMusic size={15} className="text-[var(--mx-accent)]" />
              <span>继续播放</span>
            </>
          )}
        </div>
        <button
          type="button"
          onClick={closeSidePanel}
          aria-label="关闭右侧面板"
          className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--mx-muted)] hover:bg-[var(--mx-pill-hover)]"
        >
          <X size={15} />
        </button>
      </div>

      {sidePanel === 'lyrics' ? (
        <div className="flex-1 overflow-y-auto px-5 py-6">
          {lyrics.lines.length === 0 ? (
            <div className="flex h-full items-center justify-center text-center text-[13px] text-[var(--mx-muted)]">
              暂无歌词
            </div>
          ) : (
            <div className="flex flex-col gap-4">
              {lyrics.lines.map((line, index) => {
                const distance = activeLineIndex < 0 ? 1 : Math.abs(index - activeLineIndex);
                const isCurrent = index === activeLineIndex;
                const opacity = isCurrent ? 1 : Math.max(0.28, 0.72 - distance * 0.16);
                return (
                  <button
                    key={`${line.startMs}-${index}`}
                    type="button"
                    onClick={() => seek(line.startMs)}
                    style={{ opacity }}
                    className={`text-left transition ${
                      isCurrent
                        ? 'text-[17px] font-bold text-[var(--mx-text)]'
                        : 'text-[14px] font-medium text-[var(--mx-muted)] hover:opacity-90'
                    }`}
                  >
                    <div className="leading-snug">{line.text}</div>
                    {line.translation && (
                      <div className="mt-0.5 text-[12px] font-normal opacity-80">
                        {line.translation}
                      </div>
                    )}
                  </button>
                );
              })}
            </div>
          )}
        </div>
      ) : (
        <div className="relative flex-1 overflow-y-auto px-2.5 py-2 pb-16">
          {tracks.length === 0 ? (
            <div className="flex h-full items-center justify-center text-[13px] text-[var(--mx-muted)]">
              播放队列为空
            </div>
          ) : (
            <div className="flex flex-col">
              {tracks.map((item, idx) => {
                const active = idx === currentIndex;
                return (
                  <button
                    key={`${item.id}-${idx}`}
                    type="button"
                    onClick={() => selectTrack(idx)}
                    className={`flex w-full items-center gap-2.5 rounded-lg px-2 py-[7px] text-left transition hover:bg-[var(--mx-pill-hover)] ${
                      active ? 'bg-[var(--mx-group-fill)]' : ''
                    }`}
                  >
                    <div className="flex h-[34px] w-[34px] shrink-0 items-center justify-center overflow-hidden rounded-md bg-[var(--mx-pill-hover)]">
                      {item.artworkUri ? (
                        <img
                          src={item.artworkUri}
                          alt={item.title}
                          className="h-full w-full object-cover"
                        />
                      ) : (
                        <Music2 size={14} className="text-[var(--mx-muted)]" />
                      )}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div
                        className={`truncate text-[14px] font-medium ${
                          active ? 'text-[var(--mx-accent)]' : 'text-[var(--mx-text)]'
                        }`}
                      >
                        {item.title}
                      </div>
                      <div className="truncate text-[12px] text-[var(--mx-muted)]">
                        {item.artist}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}

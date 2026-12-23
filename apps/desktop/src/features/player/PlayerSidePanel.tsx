import { useEffect, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  ListMusic,
  MessageSquareQuote,
  Music2,
  Trash2,
  X,
} from 'lucide-react';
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
    removeFromQueue,
    reorderQueue,
    clearQueue,
  } = usePlayerStore();

  const [manualScroll, setManualScroll] = useState(false);
  const lyricsContainerRef = useRef<HTMLDivElement | null>(null);

  const adjustedPos = positionMs + lyrics.offsetMs;
  const activeLineIndex = lyrics.lines.reduce(
    (acc, line, idx) => (adjustedPos >= line.startMs ? idx : acc),
    -1,
  );

  useEffect(() => {
    if (sidePanel !== 'lyrics' || manualScroll || activeLineIndex < 0) return;
    const activeEl = lyricsContainerRef.current?.querySelector<HTMLElement>('[data-active-lyric="true"]');
    if (activeEl && typeof activeEl.scrollIntoView === 'function') {
      activeEl.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }, [sidePanel, manualScroll, activeLineIndex]);

  if (sidePanel === 'none') return null;

  const resumeLyricsFollow = () => {
    setManualScroll(false);
    const activeEl = lyricsContainerRef.current?.querySelector<HTMLElement>('[data-active-lyric="true"]');
    activeEl?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  };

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
        <div className="flex items-center gap-1">
          {sidePanel === 'queue' && tracks.length > 0 && (
            <button
              type="button"
              onClick={clearQueue}
              className="rounded-full px-2 py-0.5 text-[12px] font-medium text-[var(--mx-accent)] hover:bg-[var(--mx-pill-hover)]"
            >
              清除
            </button>
          )}
          <button
            type="button"
            onClick={closeSidePanel}
            aria-label="关闭右侧面板"
            className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--mx-muted)] hover:bg-[var(--mx-pill-hover)]"
          >
            <X size={15} />
          </button>
        </div>
      </div>

      {sidePanel === 'lyrics' ? (
        <div className="relative flex-1 overflow-hidden">
          <div
            ref={lyricsContainerRef}
            onWheel={() => setManualScroll(true)}
            className="lyrics-fade-mask no-scrollbar h-full overflow-y-auto px-5 pt-[26vh] pb-[34vh]"
          >
            {lyrics.lines.length === 0 ? (
              <div className="flex h-full items-center justify-center text-center text-[13px] text-[var(--mx-muted)]">
                暂无歌词
              </div>
            ) : (
              <div className="flex flex-col gap-5">
                {lyrics.lines.map((line, index) => {
                  const distance = activeLineIndex < 0 ? 1 : Math.abs(index - activeLineIndex);
                  const isCurrent = index === activeLineIndex;
                  const opacity = isCurrent ? 1 : Math.max(0.28, 0.76 - distance * 0.16);
                  const blurPx = isCurrent ? 0 : Math.min(2.2, distance * 0.7);
                  return (
                    <button
                      key={`${line.startMs}-${index}`}
                      type="button"
                      data-active-lyric={isCurrent ? 'true' : undefined}
                      onClick={() => {
                        setManualScroll(false);
                        seek(line.startMs);
                      }}
                      style={{ opacity, filter: blurPx > 0 ? `blur(${blurPx}px)` : undefined }}
                      className={`spring-smooth text-left ${
                        isCurrent
                          ? 'scale-[1.02] text-[17.5px] font-bold text-[var(--mx-text)]'
                          : 'text-[14px] font-medium text-[var(--mx-muted)] hover:opacity-95'
                      }`}
                    >
                      <div className="leading-snug">{line.text}</div>
                      {line.translation && (
                        <div className="mt-1 text-[12px] font-normal opacity-80">
                          {line.translation}
                        </div>
                      )}
                      {line.romanization && (
                        <div className="mt-0.5 text-[11px] font-normal opacity-60">
                          {line.romanization}
                        </div>
                      )}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
          {manualScroll && lyrics.lines.length > 0 && (
            <button
              type="button"
              onClick={resumeLyricsFollow}
              className="absolute right-4 bottom-4 rounded-full bg-[var(--mx-accent)] px-3 py-1 text-[11.5px] font-semibold text-white shadow"
            >
              回到当前歌词
            </button>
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
                  <div
                    key={`${item.id}-${idx}`}
                    className={`group flex w-full items-center gap-1 rounded-lg px-2 py-[7px] transition hover:bg-[var(--mx-pill-hover)] ${
                      active ? 'bg-[var(--mx-group-fill)]' : ''
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => selectTrack(idx)}
                      className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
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
                    <div className="flex shrink-0 items-center opacity-0 transition group-hover:opacity-100 focus-within:opacity-100">
                      {idx > 0 && (
                        <button
                          type="button"
                          aria-label="上移队列项"
                          onClick={() => reorderQueue(idx, idx - 1)}
                          className="p-1 text-[var(--mx-muted)] hover:text-[var(--mx-text)]"
                        >
                          <ArrowUp size={12} />
                        </button>
                      )}
                      {idx + 1 < tracks.length && (
                        <button
                          type="button"
                          aria-label="下移队列项"
                          onClick={() => reorderQueue(idx, idx + 1)}
                          className="p-1 text-[var(--mx-muted)] hover:text-[var(--mx-text)]"
                        >
                          <ArrowDown size={12} />
                        </button>
                      )}
                      <button
                        type="button"
                        aria-label="移出播放队列"
                        onClick={() => removeFromQueue(idx)}
                        className="p-1 text-[var(--mx-muted)] hover:text-[var(--mx-danger)]"
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}

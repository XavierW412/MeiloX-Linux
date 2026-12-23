import { type MouseEvent, useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Lock, Move, Unlock, X } from 'lucide-react';
import {
  isTauriRuntime,
  setDesktopLyricsLockedIpc,
  toggleDesktopLyricsIpc,
} from '../api/bridge';
import { usePlayerStore } from '../stores/usePlayerStore';

export function DesktopLyricsWindow() {
  const { positionMs, lyrics, hydrateFromCore } = usePlayerStore();
  const [locked, setLocked] = useState(false);

  useEffect(() => {
    document.documentElement.classList.add('window-transparent');
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void hydrateFromCore().then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, [hydrateFromCore]);

  const activeDoc = lyrics;
  const adjustedPos = positionMs + activeDoc.offsetMs;
  const activeIdx =
    activeDoc.lines.length === 0
      ? -1
      : adjustedPos < activeDoc.lines[0].startMs
        ? 0
        : activeDoc.lines.reduce((acc, l, idx) => (adjustedPos >= l.startMs ? idx : acc), 0);
  const activeLine = activeIdx >= 0 ? activeDoc.lines[activeIdx] : undefined;

  const handleStartDrag = (e: MouseEvent) => {
    if (locked || e.button !== 0) return;
    if ((e.target as HTMLElement).closest('button')) return;
    if (isTauriRuntime()) {
      void getCurrentWindow().startDragging().catch(() => {});
    }
  };

  const handleToggleLock = async () => {
    const next = !locked;
    setLocked(next);
    await setDesktopLyricsLockedIpc(next).catch(() => {});
  };

  return (
    <div
      onMouseDown={handleStartDrag}
      data-tauri-drag-region={!locked ? '' : undefined}
      className="group flex h-full w-full flex-col items-center justify-center bg-transparent px-4 py-1 text-center select-none"
    >
      {/* 仅鼠标悬停时淡入极简悬浮小条；默认常态零边框、零灰框，纯文字直接悬浮桌面 */}
      <div className="mb-1.5 flex items-center gap-1 rounded-full border border-white/18 bg-black/55 px-2.5 py-0.5 text-white/90 opacity-0 backdrop-blur-xl transition-opacity duration-200 group-hover:opacity-100">
        {!locked && (
          <span className="inline-flex items-center gap-1 pr-1 text-[11px] text-white/70">
            <Move size={11} /> 拖动
          </span>
        )}
        <button
          type="button"
          aria-label={locked ? '解锁悬浮歌词' : '锁定悬浮歌词'}
          onClick={() => void handleToggleLock()}
          className="rounded-full p-1 transition hover:bg-white/20"
        >
          {locked ? <Lock size={12} /> : <Unlock size={12} />}
        </button>
        <button
          type="button"
          aria-label="关闭桌面歌词"
          onClick={() => void toggleDesktopLyricsIpc()}
          className="rounded-full p-1 transition hover:bg-white/20"
        >
          <X size={12} />
        </button>
      </div>

      <div className="desktop-lyric-text max-w-full px-4 py-1 text-[28px] font-bold leading-snug tracking-tight text-white">
        {activeLine ? (
          activeLine.syllables.length > 0 ? (
            activeLine.syllables.map((syl, idx) => {
              const progress =
                syl.durationMs <= 0
                  ? adjustedPos >= syl.startMs
                    ? 1
                    : 0
                  : Math.max(0, Math.min(1, (adjustedPos - syl.startMs) / syl.durationMs));
              const pct = (progress * 100).toFixed(1);
              return (
                <span
                  key={`${syl.startMs}-${idx}`}
                  className="inline-block whitespace-pre"
                  style={{
                    backgroundImage: `linear-gradient(90deg, #ffffff ${pct}%, rgba(255,255,255,0.62) ${pct}%)`,
                    WebkitBackgroundClip: 'text',
                    backgroundClip: 'text',
                    color: 'transparent',
                  }}
                >
                  {syl.text}
                </span>
              );
            })
          ) : (
            activeLine.text
          )
        ) : (
          '暂无歌词'
        )}
      </div>

      {activeLine?.translation && (
        <div className="desktop-lyric-sub max-w-full px-4 pb-1 text-[15px] font-medium text-white/95">
          {activeLine.translation}
        </div>
      )}
    </div>
  );
}

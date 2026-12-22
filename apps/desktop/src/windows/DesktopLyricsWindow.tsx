import { useEffect, useState } from 'react';
import { Lock, Unlock } from 'lucide-react';
import { DEFAULT_DEMO_LYRICS, usePlayerStore } from '../stores/usePlayerStore';

export function DesktopLyricsWindow() {
  const { positionMs, lyrics, hydrateFromCore } = usePlayerStore();
  const [locked, setLocked] = useState(false);

  useEffect(() => {
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    let cleanup: (() => void) | undefined;
    void hydrateFromCore().then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, [hydrateFromCore]);

  const activeDoc = lyrics.lines.length > 0 ? lyrics : DEFAULT_DEMO_LYRICS;
  const adjustedPos = positionMs + activeDoc.offsetMs;
  const activeLine =
    activeDoc.lines[
      activeDoc.lines.reduce((acc, l, idx) => (adjustedPos >= l.startMs ? idx : acc), 0)
    ] ?? activeDoc.lines[0];

  return (
    <div
      data-tauri-drag-region={!locked ? '' : undefined}
      className="group flex h-full w-full flex-col items-center justify-center rounded-2xl bg-black/45 px-6 py-3 text-center text-white backdrop-blur-xl transition hover:bg-black/60"
    >
      <div className="mb-1 flex w-full items-center justify-end opacity-0 transition group-hover:opacity-100">
        <button
          type="button"
          aria-label={locked ? '解锁悬浮歌词' : '锁定悬浮歌词'}
          onClick={() => setLocked((v) => !v)}
          className="rounded-full bg-white/15 p-1 text-white/90 hover:bg-white/25"
        >
          {locked ? <Lock size={13} /> : <Unlock size={13} />}
        </button>
      </div>
      <div className="text-[24px] font-bold tracking-tight drop-shadow-[0_2px_10px_rgba(0,0,0,0.65)]">
        {activeLine?.text ?? 'MeiloX 桌面歌词'}
      </div>
      {activeLine?.translation && (
        <div className="mt-0.5 text-[14px] font-medium text-white/85 drop-shadow">
          {activeLine.translation}
        </div>
      )}
    </div>
  );
}

import { useEffect, useRef, useState } from 'react';
import { Languages, MonitorUp, Minus, Plus, Type } from 'lucide-react';
import { type LyricLineDto, type LyricsDocumentDto, toggleDesktopLyricsIpc } from '../../api/bridge';

interface KaraokeLyricsViewProps {
  lyrics: LyricsDocumentDto;
  positionMs: number;
  onSeek: (ms: number) => void;
  onAdjustOffset: (deltaMs: number) => void;
}

function SyllableSpan({
  text,
  startMs,
  durationMs,
  positionMs,
  isActiveLine,
}: {
  text: string;
  startMs: number;
  durationMs: number;
  positionMs: number;
  isActiveLine: boolean;
}) {
  if (!isActiveLine) {
    return <span>{text}</span>;
  }
  const progress =
    durationMs <= 0
      ? positionMs >= startMs
        ? 1
        : 0
      : Math.max(0, Math.min(1, (positionMs - startMs) / durationMs));
  const pct = (progress * 100).toFixed(1);
  const lifting = progress > 0 && progress < 1;

  return (
    <span
      className="inline-block transition-transform duration-150"
      style={{
        backgroundImage: `linear-gradient(90deg, rgba(255,255,255,1) ${pct}%, rgba(255,255,255,0.42) ${pct}%)`,
        WebkitBackgroundClip: 'text',
        backgroundClip: 'text',
        color: 'transparent',
        transform: lifting ? 'translateY(-1.5px)' : 'translateY(0)',
        textShadow: lifting ? '0 0 18px rgba(255,255,255,0.35)' : 'none',
      }}
    >
      {text}
    </span>
  );
}

function InterludeDots({ progress }: { progress: number }) {
  return (
    <div
      aria-label="间奏"
      className="my-2 flex items-center gap-2.5 pl-1"
    >
      {[0, 1, 2].map((dot) => {
        const threshold = (dot + 1) / 3;
        const lit = progress >= threshold - 0.25;
        return (
          <span
            key={dot}
            className="h-3 w-3 rounded-full bg-white transition-all duration-500"
            style={{
              opacity: lit ? 0.95 : 0.32,
              transform: lit ? 'scale(1.12)' : 'scale(0.88)',
            }}
          />
        );
      })}
    </div>
  );
}

export function KaraokeLyricsView({
  lyrics,
  positionMs,
  onSeek,
  onAdjustOffset,
}: KaraokeLyricsViewProps) {
  const [showTranslation, setShowTranslation] = useState(true);
  const [showRomanization, setShowRomanization] = useState(true);
  const activeRef = useRef<HTMLButtonElement | null>(null);

  const adjustedPos = positionMs + lyrics.offsetMs;
  const activeIdx = lyrics.lines.reduce(
    (acc, line, idx) => (adjustedPos >= line.startMs ? idx : acc),
    0,
  );

  useEffect(() => {
    if (activeRef.current && typeof activeRef.current.scrollIntoView === 'function') {
      activeRef.current.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }, [activeIdx]);

  const currentLine: LyricLineDto | undefined = lyrics.lines[activeIdx];
  const nextLine: LyricLineDto | undefined = lyrics.lines[activeIdx + 1];
  const interludeGap =
    currentLine && nextLine ? nextLine.startMs - currentLine.endMs : 0;
  const inInterlude =
    Boolean(currentLine && nextLine) &&
    interludeGap >= 4_000 &&
    adjustedPos > currentLine!.endMs &&
    adjustedPos < nextLine!.startMs;
  const interludeProgress = inInterlude
    ? (adjustedPos - currentLine!.endMs) / interludeGap
    : 0;

  return (
    <div className="lyrics-panel flex h-full min-h-0 flex-col">
      <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto py-8 pr-2">
        {lyrics.lines.length === 0 && <div className="flex flex-1 items-center justify-center text-white/70 text-sm">暂无歌词</div>}
        {lyrics.lines.map((line, idx) => {
          const distance = Math.abs(idx - activeIdx);
          const active = idx === activeIdx;
          const blurPx = active ? 0 : Math.min(3.5, distance * 1.15);
          const alignClass =
            line.voice === 'duetSecondary'
              ? 'items-end text-right'
              : line.voice === 'background'
                ? 'items-start pl-4 text-left'
                : 'items-start text-left';

          return (
            <div key={`${line.startMs}-${idx}`} className="flex flex-col">
              <button
                ref={active ? activeRef : null}
                type="button"
                onClick={() => onSeek(line.startMs)}
                className={`spring-smooth flex flex-col ${alignClass}`}
                style={{
                  opacity: active ? 1 : Math.max(0.28, 0.72 - distance * 0.16),
                  filter: `blur(${blurPx}px)`,
                  transform: active ? 'scale(1.02)' : 'scale(0.98)',
                }}
              >
                <div
                  className={
                    line.voice === 'background'
                      ? 'text-[19px] font-semibold text-white/80'
                      : 'text-[28px] font-bold leading-snug tracking-tight'
                  }
                >
                  {line.syllables.length > 0 ? (
                    line.syllables.map((syl, sIdx) => (
                      <SyllableSpan
                        key={`${syl.startMs}-${sIdx}`}
                        text={syl.text}
                        startMs={syl.startMs}
                        durationMs={syl.durationMs}
                        positionMs={adjustedPos}
                        isActiveLine={active}
                      />
                    ))
                  ) : (
                    line.text
                  )}
                </div>

                {showTranslation && line.translation && (
                  <div className="mt-1 text-[16px] font-medium text-white/80">
                    {line.translation}
                  </div>
                )}
                {showRomanization && line.romanization && (
                  <div className="mt-0.5 text-[13px] text-white/55">{line.romanization}</div>
                )}
              </button>

              {active && inInterlude && <InterludeDots progress={interludeProgress} />}
            </div>
          );
        })}
      </div>

      <div className="mt-2 flex flex-wrap items-center justify-end gap-2 pt-2 text-[12px]">
        <button
          type="button"
          onClick={() => setShowTranslation((v) => !v)}
          aria-label="切换翻译歌词"
          className={`flex items-center gap-1 rounded-full px-3 py-1.5 backdrop-blur-md transition ${
            showTranslation ? 'bg-white/25 text-white' : 'bg-white/10 text-white/60'
          }`}
        >
          <Languages size={14} />
          译
        </button>
        <button
          type="button"
          onClick={() => setShowRomanization((v) => !v)}
          aria-label="切换音译罗马音"
          className={`flex items-center gap-1 rounded-full px-3 py-1.5 backdrop-blur-md transition ${
            showRomanization ? 'bg-white/25 text-white' : 'bg-white/10 text-white/60'
          }`}
        >
          <Type size={14} />
          音
        </button>
        <div className="flex items-center gap-1 rounded-full bg-white/10 px-2.5 py-1 backdrop-blur-md">
          <button
            type="button"
            aria-label="歌词提前 100ms"
            onClick={() => onAdjustOffset(-100)}
            className="rounded-full p-0.5 hover:bg-white/20"
          >
            <Minus size={13} />
          </button>
          <span className="min-w-[52px] text-center text-[11px] tabular-nums">
            {lyrics.offsetMs >= 0 ? `+${lyrics.offsetMs}` : lyrics.offsetMs}ms
          </span>
          <button
            type="button"
            aria-label="歌词延后 100ms"
            onClick={() => onAdjustOffset(100)}
            className="rounded-full p-0.5 hover:bg-white/20"
          >
            <Plus size={13} />
          </button>
        </div>
        <button
          type="button"
          onClick={() => void toggleDesktopLyricsIpc()}
          aria-label="开关桌面悬浮歌词"
          className="flex items-center gap-1 rounded-full bg-white/15 px-3 py-1.5 backdrop-blur-md transition hover:bg-white/25"
        >
          <MonitorUp size={14} />
          桌面词
        </button>
      </div>
    </div>
  );
}

import { useEffect, useRef, useState } from 'react';
import { type LyricLineDto, type LyricsDocumentDto } from '../../api/bridge';

interface KaraokeLyricsViewProps {
  lyrics: LyricsDocumentDto;
  positionMs: number;
  showTranslation: boolean;
  showRomanization: boolean;
  onSeek: (ms: number) => void;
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
      className="inline-block whitespace-pre transition-transform duration-150"
      style={{
        backgroundImage: `linear-gradient(90deg, rgba(255,255,255,1) ${pct}%, rgba(255,255,255,0.4) ${pct}%)`,
        WebkitBackgroundClip: 'text',
        backgroundClip: 'text',
        color: 'transparent',
        transform: lifting ? 'translateY(-1.5px)' : 'translateY(0)',
      }}
    >
      {text}
    </span>
  );
}

function InterludeDots({ progress }: { progress: number }) {
  return (
    <div aria-label="间奏" className="my-3 flex items-center gap-2.5 pl-1">
      {[0, 1, 2].map((dot) => {
        const threshold = (dot + 1) / 3;
        const lit = progress >= threshold - 0.25;
        return (
          <span
            key={dot}
            className="h-3 w-3 rounded-full bg-white transition-all duration-500"
            style={{
              opacity: lit ? 0.95 : 0.28,
              transform: lit ? 'scale(1.12)' : 'scale(0.86)',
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
  showTranslation,
  showRomanization,
  onSeek,
}: KaraokeLyricsViewProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const activeRef = useRef<HTMLButtonElement | null>(null);
  const [manualScroll, setManualScroll] = useState(false);
  const manualTimerRef = useRef<number | null>(null);

  const adjustedPos = positionMs + lyrics.offsetMs;
  // 开唱前保持 -1，避免错误把第一句提前强高亮或滚出可视区。
  const activeIdx =
    lyrics.lines.length === 0 || adjustedPos < lyrics.lines[0].startMs
      ? -1
      : lyrics.lines.reduce((acc, line, idx) => (adjustedPos >= line.startMs ? idx : acc), 0);

  useEffect(() => {
    if (manualScroll) return;
    if (activeIdx < 0) {
      containerRef.current?.scrollTo({ top: 0, behavior: 'smooth' });
      return;
    }
    if (activeRef.current && typeof activeRef.current.scrollIntoView === 'function') {
      activeRef.current.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }, [activeIdx, manualScroll, lyrics.sourceName, lyrics.lines.length]);

  useEffect(() => {
    return () => {
      if (manualTimerRef.current !== null) window.clearTimeout(manualTimerRef.current);
    };
  }, []);

  const handleUserScroll = () => {
    setManualScroll(true);
    if (manualTimerRef.current !== null) window.clearTimeout(manualTimerRef.current);
    manualTimerRef.current = window.setTimeout(() => {
      setManualScroll(false);
    }, 4500);
  };

  const currentLine: LyricLineDto | undefined = activeIdx >= 0 ? lyrics.lines[activeIdx] : undefined;
  const nextLine: LyricLineDto | undefined = lyrics.lines[activeIdx + 1];
  const interludeGap = currentLine && nextLine ? nextLine.startMs - currentLine.endMs : 0;
  const inInterlude =
    Boolean(currentLine && nextLine) &&
    interludeGap >= 4_000 &&
    adjustedPos > currentLine!.endMs &&
    adjustedPos < nextLine!.startMs;
  const interludeProgress = inInterlude ? (adjustedPos - currentLine!.endMs) / interludeGap : 0;

  const inIntro =
    activeIdx < 0 && lyrics.lines.length > 0 && lyrics.lines[0].startMs >= 2_500;
  const introProgress = inIntro
    ? Math.max(0, Math.min(1, adjustedPos / Math.max(1, lyrics.lines[0].startMs)))
    : 0;

  return (
    <div className="lyrics-panel relative flex h-full min-h-0 flex-col">
      <div
        ref={containerRef}
        onWheel={handleUserScroll}
        className="lyrics-fade-mask no-scrollbar flex min-h-0 flex-1 flex-col gap-9 overflow-y-auto px-7 pt-[34vh] pb-[42vh]"
      >
        {lyrics.lines.length === 0 ? (
          <div className="flex flex-1 items-center justify-start text-[18px] font-medium text-white/55">
            暂无歌词
          </div>
        ) : (
          <>
            {inIntro && <InterludeDots progress={introProgress} />}
            {lyrics.lines.map((line, idx) => {
              const focusIdx = activeIdx < 0 ? 0 : activeIdx;
              const distance = Math.abs(idx - focusIdx);
              const active = idx === activeIdx;
              const blurPx = active || manualScroll ? 0 : Math.min(3.0, distance * 0.95);
              const alignClass =
                line.voice === 'duetSecondary'
                  ? 'items-end text-right origin-right'
                  : line.voice === 'background'
                    ? 'items-start pl-4 text-left origin-left'
                    : 'items-start text-left origin-left';

              return (
                <div key={`${line.startMs}-${idx}`} className="flex flex-col">
                  <button
                    ref={active ? activeRef : null}
                    type="button"
                    onClick={() => {
                      setManualScroll(false);
                      onSeek(line.startMs);
                    }}
                    className={`spring-smooth flex w-full flex-col rounded-xl py-1 transition hover:opacity-100 ${alignClass}`}
                    style={{
                      opacity: active
                        ? 1
                        : manualScroll
                          ? 0.8
                          : Math.max(0.24, 0.68 - distance * 0.14),
                      filter: blurPx > 0 ? `blur(${blurPx}px)` : undefined,
                      transform: active ? 'scale(1.03)' : 'scale(1)',
                    }}
                  >
                    <div
                      className={
                        line.voice === 'background'
                          ? 'text-[19px] font-semibold leading-[1.35] text-white/80'
                          : 'text-[28px] font-bold leading-[1.32] tracking-[-0.015em] text-white sm:text-[31px]'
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
                      <div className="mt-1.5 text-[16px] font-medium leading-[1.45] text-white/75">
                        {line.translation}
                      </div>
                    )}
                    {showRomanization && line.romanization && (
                      <div className="mt-1 text-[13px] font-normal leading-[1.4] text-white/48">
                        {line.romanization}
                      </div>
                    )}
                  </button>

                  {active && inInterlude && <InterludeDots progress={interludeProgress} />}
                </div>
              );
            })}
          </>
        )}
      </div>
    </div>
  );
}

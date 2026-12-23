import { type ChangeEvent, type ReactNode, useState } from 'react';
import { ChevronDown } from 'lucide-react';

interface LiquidSwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  ariaLabel?: string;
  disabled?: boolean;
}

/** Apple-style translucent pill switch with crisp accessible checkbox semantics. */
export function LiquidSwitch({
  checked,
  onChange,
  ariaLabel,
  disabled = false,
}: LiquidSwitchProps) {
  return (
    <span
      className={`liquid-switch relative inline-flex h-[24px] w-[42px] shrink-0 items-center rounded-full p-[2px] transition-all duration-200 ${
        checked ? 'liquid-switch-on' : 'liquid-switch-off'
      } ${disabled ? 'opacity-45' : 'cursor-pointer'}`}
    >
      <input
        type="checkbox"
        aria-label={ariaLabel}
        checked={checked}
        disabled={disabled}
        onChange={(e: ChangeEvent<HTMLInputElement>) => onChange(e.target.checked)}
        className="peer sr-only"
      />
      <span
        aria-hidden="true"
        className={`liquid-switch-thumb pointer-events-none block h-[20px] w-[20px] rounded-full bg-white transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] ${
          checked ? 'translate-x-[18px]' : 'translate-x-0'
        }`}
      />
    </span>
  );
}

interface LiquidSelectProps {
  value: string;
  onChange: (value: string) => void;
  ariaLabel: string;
  children: ReactNode;
  className?: string;
  compact?: boolean;
}

/** Frosted glass dropdown replacing raw GTK/WebKitGTK native select chrome. */
export function LiquidSelect({
  value,
  onChange,
  ariaLabel,
  children,
  className = '',
  compact = false,
}: LiquidSelectProps) {
  return (
    <div className={`liquid-select-wrap relative inline-flex items-center ${className}`}>
      <select
        aria-label={ariaLabel}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className={`liquid-select w-full cursor-pointer appearance-none rounded-[10px] pr-8 font-medium outline-none transition ${
          compact ? 'py-1 pl-3 text-[12.5px]' : 'py-1.5 pl-3 text-[13px]'
        }`}
      >
        {children}
      </select>
      <ChevronDown
        size={compact ? 13 : 14}
        aria-hidden="true"
        className="pointer-events-none absolute right-2.5 text-[var(--mx-muted)]"
      />
    </div>
  );
}

interface LiquidSliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  onPreviewChange?: (value: number | null) => void;
  commitOnRelease?: boolean;
  ariaLabel: string;
  disabled?: boolean;
  tone?: 'accent' | 'light';
  className?: string;
}

/** Smooth glass track slider with local drag state so playback ticks never fight the user's thumb. */
export function LiquidSlider({
  value,
  min,
  max,
  step = 1,
  onChange,
  onPreviewChange,
  commitOnRelease = false,
  ariaLabel,
  disabled = false,
  tone = 'accent',
  className = '',
}: LiquidSliderProps) {
  const [draggingValue, setDraggingValue] = useState<number | null>(null);
  const effectiveValue = draggingValue ?? value;
  const span = Math.max(0.0001, max - min);
  const pct = Math.min(100, Math.max(0, ((effectiveValue - min) / span) * 100));

  const commitIfDragging = (nextVal?: number) => {
    const val = nextVal ?? draggingValue;
    setDraggingValue(null);
    onPreviewChange?.(null);
    if (val !== null) {
      onChange(val);
    }
  };

  return (
    <div
      className={`group/slider relative flex h-5 items-center select-none ${
        disabled ? 'opacity-40' : ''
      } ${className}`}
    >
      <div
        className={`relative h-[4px] w-full overflow-hidden rounded-full transition-all duration-150 group-hover/slider:h-[6px] ${
          draggingValue !== null ? 'h-[6px]' : ''
        } ${tone === 'light' ? 'bg-white/24' : 'bg-[var(--mx-pill-active)]'}`}
      >
        <div
          className={`h-full rounded-full ${
            draggingValue !== null ? '' : 'transition-[width] duration-75'
          } ${
            tone === 'light'
              ? 'bg-white shadow-[0_0_12px_rgba(255,255,255,0.5)]'
              : 'bg-[var(--mx-accent)]'
          }`}
          style={{ width: `${pct}%` }}
        />
      </div>
      <div
        aria-hidden="true"
        className={`pointer-events-none absolute top-1/2 h-3.5 w-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_2px_6px_rgba(0,0,0,0.42)] transition-transform duration-150 ${
          draggingValue !== null
            ? 'scale-120 opacity-100'
            : tone === 'light'
              ? 'opacity-95 group-hover/slider:scale-115'
              : 'scale-0 group-hover/slider:scale-100'
        }`}
        style={{ left: `${pct}%` }}
      />
      <input
        type="range"
        aria-label={ariaLabel}
        disabled={disabled}
        min={min}
        max={max}
        step={step}
        value={Math.min(max, Math.max(min, effectiveValue))}
        onPointerDown={(e) => {
          e.stopPropagation();
          if (commitOnRelease) {
            setDraggingValue(value);
          }
        }}
        onChange={(e) => {
          const next = Number(e.target.value);
          if (commitOnRelease && draggingValue !== null) {
            setDraggingValue(next);
            onPreviewChange?.(next);
          } else {
            onChange(next);
          }
        }}
        onPointerUp={(e) => {
          e.stopPropagation();
          if (commitOnRelease && draggingValue !== null) {
            commitIfDragging(Number((e.currentTarget as HTMLInputElement).value));
          }
        }}
        onPointerCancel={() => {
          if (commitOnRelease && draggingValue !== null) {
            commitIfDragging();
          }
        }}
        onBlur={() => {
          if (commitOnRelease && draggingValue !== null) {
            commitIfDragging();
          }
        }}
        className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
      />
    </div>
  );
}

interface LiquidVerticalFaderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  ariaLabel: string;
}

/** Custom vertical glass fader for the 10-band parametric EQ. */
export function LiquidVerticalFader({
  value,
  min,
  max,
  step = 1,
  onChange,
  ariaLabel,
}: LiquidVerticalFaderProps) {
  const span = Math.max(0.0001, max - min);
  const pct = Math.min(100, Math.max(0, ((value - min) / span) * 100));

  return (
    <div className="group/fader relative flex h-24 w-7 items-center justify-center select-none">
      <div className="relative h-full w-[5px] overflow-hidden rounded-full bg-[var(--mx-pill-active)]">
        <div
          className="absolute inset-x-0 bottom-0 rounded-full bg-[var(--mx-accent)] transition-[height] duration-75"
          style={{ height: `${pct}%` }}
        />
      </div>
      <div
        aria-hidden="true"
        className="pointer-events-none absolute left-1/2 h-3.5 w-3.5 -translate-x-1/2 translate-y-1/2 rounded-full border border-black/10 bg-white shadow-[0_2px_6px_rgba(0,0,0,0.28)] transition-transform duration-150 group-hover/fader:scale-115"
        style={{ bottom: `${pct}%` }}
      />
      <input
        type="range"
        aria-label={ariaLabel}
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="absolute inset-0 h-24 w-7 cursor-pointer opacity-0 [writing-mode:vertical-lr] [direction:rtl]"
      />
    </div>
  );
}

import { useEffect, useState } from 'react';
import { PictureInPicture2, Sliders, Speaker, Subtitles } from 'lucide-react';
import {
  type AudioOutputDeviceInfoDto,
  listAudioOutputDevicesIpc,
  selectAudioOutputDeviceIpc,
  toggleDesktopLyricsIpc,
  toggleMiniPlayerIpc,
} from '../../api/bridge';
import { LiquidSelect, LiquidSwitch, LiquidVerticalFader } from '../../design-system/Controls';
import { usePlayerStore } from '../../stores/usePlayerStore';

const EQ_LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];

export function SettingsView() {
  const {
    darkMode,
    reduceTransparency,
    equalizer,
    preferredQuality,
    reportHistoryEnabled,
    platformSummary,
    toggleDarkMode,
    toggleReduceTransparency,
    setEqualizer,
    setPreferredQuality,
    toggleReportHistory,
    setRoute,
    reportError,
  } = usePlayerStore();

  const [devices, setDevices] = useState<AudioOutputDeviceInfoDto[]>([]);
  const [selectedDevice, setSelectedDevice] = useState<string>('');

  useEffect(() => {
    let cancelled = false;
    void listAudioOutputDevicesIpc()
      .then((list) => {
        if (!cancelled) setDevices(list);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  const handleSelectDevice = async (name: string) => {
    setSelectedDevice(name);
    try {
      await selectAudioOutputDeviceIpc(name || null);
    } catch (err) {
      reportError(err);
    }
  };

  return (
    <div className="flex max-w-[740px] flex-col gap-5 pb-6">
      <section className="melox-glass-card rounded-[16px] p-5">
        <h2 className="mb-3.5 text-[16px] font-semibold tracking-tight">外观与液态材质</h2>
        <div className="flex flex-col text-[14px]">
          <label className="flex cursor-pointer items-center justify-between gap-4 py-3">
            <div>
              <div className="font-medium">深色模式</div>
              <div className="text-[12px] text-[var(--mx-muted)]">适配夜间沉浸听歌与暗色玻璃折射</div>
            </div>
            <LiquidSwitch checked={darkMode} onChange={toggleDarkMode} />
          </label>
          <div className="h-[1px] bg-[var(--mx-separator)]" />
          <label className="flex cursor-pointer items-center justify-between gap-4 py-3">
            <div>
              <div className="font-medium">减弱透明度（低功耗模式）</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                关闭液态毛玻璃模糊与 WebGL2 流体背景，降低 GPU 占用
              </div>
            </div>
            <LiquidSwitch checked={reduceTransparency} onChange={toggleReduceTransparency} />
          </label>
          <div className="h-[1px] bg-[var(--mx-separator)]" />
          <div className="flex flex-wrap items-center gap-2.5 pt-3.5">
            <button
              type="button"
              onClick={() => void toggleDesktopLyricsIpc()}
              className="glass-surface inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-[12.5px] font-medium transition hover:scale-[1.02]"
            >
              <Subtitles size={14} className="text-[var(--mx-accent)]" /> 切换桌面悬浮歌词
            </button>
            <button
              type="button"
              onClick={() => void toggleMiniPlayerIpc()}
              className="glass-surface inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-[12.5px] font-medium transition hover:scale-[1.02]"
            >
              <PictureInPicture2 size={14} className="text-[var(--mx-accent)]" /> 切换迷你播放器窗口
            </button>
          </div>
        </div>
      </section>

      <section className="melox-glass-card rounded-[16px] p-5">
        <div className="mb-3.5 flex items-center gap-2 text-[16px] font-semibold tracking-tight">
          <Speaker size={16} className="text-[var(--mx-accent)]" /> 播放音质与音频输出设备
        </div>
        <div className="flex flex-col text-[14px]">
          <div className="flex flex-wrap items-center justify-between gap-4 py-3">
            <div>
              <div className="font-medium">偏好在线音质</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                自动档默认优先极高音质兼顾秒开流式起播；需无损可显式切换 Lossless
              </div>
            </div>
            <LiquidSelect
              ariaLabel="偏好在线音质"
              value={preferredQuality ?? ''}
              onChange={(v) => setPreferredQuality(v || null)}
              className="min-w-[200px]"
            >
              <option value="">自动（极高优先·秒开）</option>
              <option value="lossless">无损 (Lossless)</option>
              <option value="exhigh">极高 (ExHigh)</option>
              <option value="higher">较高 (Higher)</option>
              <option value="standard">标准 (Standard)</option>
            </LiquidSelect>
          </div>

          <div className="h-[1px] bg-[var(--mx-separator)]" />

          <div className="flex flex-wrap items-center justify-between gap-4 py-3">
            <div>
              <div className="font-medium">系统音频输出设备</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                切换输出设备前先释放旧流，避免双流重叠发声
              </div>
            </div>
            <LiquidSelect
              ariaLabel="音频输出设备"
              value={selectedDevice}
              onChange={(v) => void handleSelectDevice(v)}
              className="w-[240px]"
            >
              <option value="">跟随系统默认输出</option>
              {devices.map((d) => (
                <option key={d.name} value={d.name}>
                  {d.name}
                  {d.isDefault ? '（默认）' : ''}
                </option>
              ))}
            </LiquidSelect>
          </div>

          <div className="h-[1px] bg-[var(--mx-separator)]" />

          <label className="flex cursor-pointer items-center justify-between gap-4 pt-3">
            <div>
              <div className="font-medium">允许向云端上报播放历史与时长</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                默认关闭；开启后仅上报真实播放时长，失败不阻断听歌
              </div>
            </div>
            <LiquidSwitch checked={reportHistoryEnabled} onChange={toggleReportHistory} />
          </label>
        </div>
      </section>

      <section className="melox-glass-card rounded-[16px] p-5">
        <div className="mb-4 flex items-center justify-between gap-4">
          <div className="flex items-center gap-2 text-[16px] font-semibold tracking-tight">
            <Sliders size={16} className="text-[var(--mx-accent)]" />
            10 段参量均衡器 (Rust Biquad DSP)
          </div>
          <label className="flex cursor-pointer items-center gap-2.5 text-[13px] text-[var(--mx-muted)]">
            <span>启用</span>
            <LiquidSwitch
              checked={equalizer.enabled}
              onChange={(enabled) => setEqualizer({ ...equalizer, enabled })}
            />
          </label>
        </div>
        <div className="grid grid-cols-5 gap-3 sm:grid-cols-10">
          {EQ_LABELS.map((freq, idx) => (
            <div key={freq} className="flex flex-col items-center gap-2 text-[11px]">
              <span className="tabular-nums text-[var(--mx-muted)]">
                {equalizer.gainsDb[idx] > 0 ? `+${equalizer.gainsDb[idx]}` : equalizer.gainsDb[idx]}
                dB
              </span>
              <LiquidVerticalFader
                min={-12}
                max={12}
                step={1}
                value={equalizer.gainsDb[idx]}
                ariaLabel={`${freq}Hz 增益`}
                onChange={(val) => {
                  const next = [...equalizer.gainsDb];
                  next[idx] = val;
                  setEqualizer({ ...equalizer, gainsDb: next });
                }}
              />
              <span className="font-medium">{freq}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="melox-glass-card flex flex-wrap items-center justify-between gap-3 rounded-[16px] px-5 py-4 text-[13px] text-[var(--mx-muted)]">
        <span>运行环境：{platformSummary} · 快捷键：Ctrl+K 搜索 / Space 播放暂停 / Ctrl+←→ 切歌</span>
        <div className="flex gap-3">
          <button
            type="button"
            onClick={() => setRoute('sources')}
            className="font-medium text-[var(--mx-accent)] hover:underline"
          >
            网易云音源状态与更新
          </button>
        </div>
      </section>
    </div>
  );
}

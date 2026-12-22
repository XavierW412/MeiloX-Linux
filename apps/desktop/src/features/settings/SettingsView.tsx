import { useEffect, useState } from 'react';
import { PictureInPicture2, Sliders, Speaker, Subtitles } from 'lucide-react';
import {
  type AudioOutputDeviceInfoDto,
  listAudioOutputDevicesIpc,
  selectAudioOutputDeviceIpc,
  toggleDesktopLyricsIpc,
  toggleMiniPlayerIpc,
} from '../../api/bridge';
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
      .then((list) => { if (!cancelled) setDevices(list); })
      .catch(() => {});
    return () => { cancelled = true; };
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
    <div className="flex max-w-[740px] flex-col gap-5">
      <section className="rounded-[14px] bg-[var(--mx-group-fill)] p-5">
        <h2 className="mb-4 text-[16px] font-semibold">外观与性能偏好</h2>
        <div className="flex flex-col gap-4 text-[14px]">
          <label className="flex items-center justify-between">
            <div>
              <div className="font-medium">深色模式</div>
              <div className="text-[12px] text-[var(--mx-muted)]">适配夜间沉浸听歌体验</div>
            </div>
            <input type="checkbox" checked={darkMode} onChange={toggleDarkMode} />
          </label>
          <label className="flex items-center justify-between">
            <div>
              <div className="font-medium">减弱透明度（低功耗模式）</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                关闭毛玻璃模糊与 WebGL2 流体背景，降低 GPU 占用
              </div>
            </div>
            <input type="checkbox" checked={reduceTransparency} onChange={toggleReduceTransparency} />
          </label>
          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <button
              type="button"
              onClick={() => void toggleDesktopLyricsIpc()}
              className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-pill-hover)] px-4 py-1.5 text-[12.5px] font-medium hover:bg-[var(--mx-pill-active)]"
            >
              <Subtitles size={14} /> 切换桌面悬浮歌词
            </button>
            <button
              type="button"
              onClick={() => void toggleMiniPlayerIpc()}
              className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mx-pill-hover)] px-4 py-1.5 text-[12.5px] font-medium hover:bg-[var(--mx-pill-active)]"
            >
              <PictureInPicture2 size={14} /> 切换迷你播放器窗口
            </button>
          </div>
        </div>
      </section>

      <section className="rounded-[14px] bg-[var(--mx-group-fill)] p-5">
        <div className="mb-4 flex items-center gap-2 text-[16px] font-semibold">
          <Speaker size={16} className="text-[var(--mx-accent)]" /> 播放音质与音频输出设备
        </div>
        <div className="flex flex-col gap-4 text-[14px]">
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="font-medium">偏好在线音质</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                实际播放以 `playback.qualities` 声明与账号权限为准，不伪造音质标识
              </div>
            </div>
            <select
              aria-label="偏好在线音质"
              value={preferredQuality ?? ''}
              onChange={(e) => setPreferredQuality(e.target.value || null)}
              className="rounded-lg bg-[var(--mx-canvas)] px-3 py-1.5 text-[13px] outline-none"
            >
              <option value="">自动（优先最高可用）</option>
              <option value="lossless">无损 (Lossless)</option>
              <option value="exhigh">极高 (ExHigh)</option>
              <option value="higher">较高 (Higher)</option>
              <option value="standard">标准 (Standard)</option>
            </select>
          </label>

          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="font-medium">系统音频输出设备</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                切换输出设备前先释放旧流，避免双流重叠发声
              </div>
            </div>
            <select
              aria-label="音频输出设备"
              value={selectedDevice}
              onChange={(e) => void handleSelectDevice(e.target.value)}
              className="max-w-[240px] rounded-lg bg-[var(--mx-canvas)] px-3 py-1.5 text-[13px] outline-none"
            >
              <option value="">跟随系统默认输出</option>
              {devices.map((d) => (
                <option key={d.name} value={d.name}>
                  {d.name}{d.isDefault ? '（默认）' : ''}
                </option>
              ))}
            </select>
          </label>

          <label className="flex items-center justify-between">
            <div>
              <div className="font-medium">允许向云端上报播放历史与时长</div>
              <div className="text-[12px] text-[var(--mx-muted)]">
                默认关闭；开启后仅上报真实播放时长，失败不阻断听歌
              </div>
            </div>
            <input type="checkbox" checked={reportHistoryEnabled} onChange={toggleReportHistory} />
          </label>
        </div>
      </section>

      <section className="rounded-[14px] bg-[var(--mx-group-fill)] p-5">
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2 text-[16px] font-semibold">
            <Sliders size={16} className="text-[var(--mx-accent)]" />
            10 段参量均衡器 (Rust Biquad DSP)
          </div>
          <label className="flex items-center gap-2 text-[13px]">
            <span>启用</span>
            <input
              type="checkbox"
              checked={equalizer.enabled}
              onChange={(e) => setEqualizer({ ...equalizer, enabled: e.target.checked })}
            />
          </label>
        </div>
        <div className="grid grid-cols-5 gap-3 sm:grid-cols-10">
          {EQ_LABELS.map((freq, idx) => (
            <div key={freq} className="flex flex-col items-center gap-1.5 text-[11px]">
              <span className="tabular-nums text-[var(--mx-muted)]">
                {equalizer.gainsDb[idx] > 0 ? `+${equalizer.gainsDb[idx]}` : equalizer.gainsDb[idx]}
                dB
              </span>
              <input
                type="range"
                min={-12}
                max={12}
                step={1}
                value={equalizer.gainsDb[idx]}
                aria-label={`${freq}Hz 增益`}
                onChange={(e) => {
                  const next = [...equalizer.gainsDb];
                  next[idx] = Number(e.target.value);
                  setEqualizer({ ...equalizer, gainsDb: next });
                }}
                className="h-24 w-4 cursor-pointer [writing-mode:vertical-lr] [direction:rtl] accent-[var(--mx-accent)]"
              />
              <span className="font-medium">{freq}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="flex flex-wrap items-center justify-between gap-3 rounded-[14px] bg-[var(--mx-group-fill)] px-5 py-4 text-[13px] text-[var(--mx-muted)]">
        <span>运行环境：{platformSummary} · 快捷键：Ctrl+K 搜索 / Space 播放暂停 / Ctrl+←→ 切歌</span>
        <div className="flex gap-2">
          <button type="button" onClick={() => setRoute('sources')} className="font-medium text-[var(--mx-accent)] hover:underline">
            音源插件管理
          </button>
          <button type="button" onClick={() => setRoute('local')} className="font-medium text-[var(--mx-accent)] hover:underline">
            本地音乐目录
          </button>
        </div>
      </section>
    </div>
  );
}

# MeiloX-Linux 当前里程碑

从[开发交接入口](../README.md)开始。功能依据 Android MeiloX 与实际网易云音源，外观以 MeloX Desktop 为准。下列进度以[执行计划](delivery.md)和[验收记录](verification-matrix.md)为准。

| 版本 | 用户能完成的事 | 当前状态 |
| --- | --- | --- |
| R1 | 首启、网易云登录、喜欢歌曲和歌单、真实播放、重启、退出 | 代码链 B00→B01→B02→A10→V10→A11→L10→P10→A12→A13 全部落地并通过离线/自动化验证；真实手机扫码 E02～E08 与官网登录实机闭环待验 |
| R2 | 管理个人库、推荐与搜索、播放队列和歌词，主页面复刻 | 代码链 L11→L12→D10→D11→D12→P11→P12→V11 全部落地并通过离线/自动化验证；真实账号写入核对与 V01～V08 逐图实机复核待验 |
| R3 | 云盘、下载、消息、评论、其余原版页面和平台差异 | 代码链 X10→X11→X12→X13→V12 全部落地并通过离线/自动化验证（详见 `runs/2026-12-22-R3.md`）；真实账号云盘/私信/评论与 V01～V08 实机复核待验 |
| G10 | 可安装且可复现的 Linux 候选包 | `.deb` 候选包已从 R3 源码构建并完成 SHA-256 / `dpkg-deb` / `ldd` 核验（详见 `runs/2026-12-22-R3.md`）；干净系统 `dpkg -i` 安装卸载与真机 E02～E08 / V01～V08 核销待验 |

## 初期规划存档

下表保留原 M0～M5 记录。其中 Done 是早期自报状态，缺少本轮实机证据，尤其不能据此关闭 M2 所列的扫码、网页授权与在线播放任务。旧规划中的额外平台和兼容层另行排期。

| Milestone | Scope | Verification Gate | Status |
| :--- | :--- | :--- | :--- |
| **M0** | Standard AI monorepo, `AGENTS.md`, `docs/`, CI/CD, Rust core crates foundation, Tauri v2 + React 19 Liquid Glass runnable shell | `./scripts/verify-all.sh` passes (fmt, clippy, cargo test, tsc, vitest, vite build) | Done |
| **M1** | Local music scanner (`lofty`), SQLite WAL storage + queue snapshot v3, Rust native audio playback (`symphonia` + `cpal`/PipeWire), Linux MPRIS2 D-Bus | Local FLAC/MP3 playback, GNOME media controls, queue restore after restart | Done |
| **M2** | Embedded QuickJS `.meisource` API 1/2 runtime (`rquickjs`), `netease.transport` codec, `web.auth` isolated window, QR login, `MeiloX-Source-Registry` marketplace | `offline-mock.meisource` conformance suite + live NetEase/QQ/Kugou plugin install & playback | Done |
| **M3** | Independent multi-source lyrics (`TTML`/`YRC`/`QRC`/`LRC` + `amll-ttml-db`), WebGL2 dynamic mesh fullscreen player, desktop floating lyrics window | Word-by-word sync accuracy, bilingual/romaji alignment, zero GPU usage when minimized | Done |
| **M4** | LX Music & MusicFree compatibility layer, `PlaybackResolver` auto-fallback, 10-band EQ, Gapless/AutoMix, cache & offline downloads, daily recommendations / FM / cloud / comments | Multi-source fallback & offline playback verified end-to-end | Next |
| **M5** | Profiling (<100 MB idle RAM, <1% idle CPU), Wayland/X11 & HiDPI polish, `.deb` / `.AppImage` / `.dmg` / `.msi` release packaging | Automated release pipeline & clean Ubuntu 26.04 `.deb` install test | Planned |

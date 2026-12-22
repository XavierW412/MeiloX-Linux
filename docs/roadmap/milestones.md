# MeiloX-Linux Development Roadmap & Milestones

| Milestone | Scope | Verification Gate | Status |
| :--- | :--- | :--- | :--- |
| **M0** | Standard AI monorepo, `AGENTS.md`, `docs/`, CI/CD, Rust core crates foundation, Tauri v2 + React 19 Liquid Glass runnable shell | `./scripts/verify-all.sh` passes (fmt, clippy, cargo test, tsc, vitest, vite build) | In Progress |
| **M1** | Local music scanner (`lofty`), SQLite WAL storage + queue snapshot v3, Rust native audio playback (`symphonia` + `cpal`/PipeWire), Linux MPRIS2 D-Bus | Local FLAC/MP3 playback, GNOME media controls, queue restore after restart | Next |
| **M2** | Embedded QuickJS `.meisource` API 1/2 runtime (`rquickjs`), `netease.transport` codec, `web.auth` isolated window, QR login, `MeiloX-Source-Registry` marketplace | `offline-mock.meisource` conformance suite + live NetEase/QQ/Kugou plugin install & playback | Planned |
| **M3** | Independent multi-source lyrics (`TTML`/`YRC`/`QRC`/`LRC` + `amll-ttml-db`), WebGL2 dynamic mesh fullscreen player, desktop floating lyrics window | Word-by-word sync accuracy, bilingual/romaji alignment, zero GPU usage when minimized | Planned |
| **M4** | LX Music & MusicFree compatibility layer, `PlaybackResolver` auto-fallback, 10-band EQ, Gapless/AutoMix, cache & offline downloads, daily recommendations / FM / cloud / comments | Multi-source fallback & offline playback verified end-to-end | Planned |
| **M5** | Profiling (<100 MB idle RAM, <1% idle CPU), Wayland/X11 & HiDPI polish, `.deb` / `.AppImage` / `.dmg` / `.msi` release packaging | Automated release pipeline & clean Ubuntu 26.04 `.deb` install test | Planned |

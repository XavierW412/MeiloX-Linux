<div align="center">

# [MeiloX-Linux](https://github.com/XavierW412/MeiloX-Linux)

### A Lightweight, Apple Music Liquid Glass Multi-Source Desktop Music Client for Linux & Cross-Platform

![Ubuntu / Linux](https://img.shields.io/badge/Linux-Ubuntu%2024.04%2B%20%7C%20Wayland%2FX11-E95420?logo=ubuntu&logoColor=white)
![Cross Platform](https://img.shields.io/badge/Desktop-Linux%20%7C%20macOS%20%7C%20Windows-555555)
![Rust + Tauri v2](https://img.shields.io/badge/Core-Rust%20%2B%20Tauri%20v2-DEA584?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/License-GPLv3-orange)

</div>

---

Language: [中文](./README.md) | **English**

## Overview

**MeiloX-Linux** is the Linux-first, cross-platform desktop counterpart to [MeiloX](https://github.com/MeiloX/MeiloX) (Android). Built on a **pure Rust headless core workspace** and a **Tauri v2** native desktop shell, it brings Apple Music's Liquid Glass aesthetic, dynamic album-art mesh backgrounds, word-by-word karaoke lyrics, and the `.meisource` multi-source plugin ecosystem to Ubuntu/Linux, macOS, and Windows with minimal memory and CPU footprint.

## Highlights

- **Low Resource Footprint**: Native Rust audio playback + system WebKitGTK / WKWebView / WebView2 (no bundled Chromium).
- **Apple Music Liquid Glass UI**: Floating translucent sidebar, capsule MiniPlayer, WebGL2 fluid album backdrop, and 60fps word-by-word lyrics with depth blur.
- **MeiloX `.meisource` Plugin Parity**: Sandboxed QuickJS runtime (`rquickjs`) implementing MeiloX Source Plugin API 1 & 2, compatible with [MeiloX-Source-Registry](https://github.com/MeiloX/MeiloX-Source-Registry).
- **First-Class Linux Desktop Integration**: PipeWire / ALSA audio, MPRIS2 D-Bus media controls, GNOME dark/light portal theme sync, system tray, and floating desktop lyrics.
- **Clean Open-Source Licensing**: Distributed under [GPLv3](LICENSE) with zero proprietary vendor binaries or restricted font redistributions.

## Build From Source (Ubuntu 24.04 / 26.04)

```bash
sudo apt update && sudo apt install -y \
  build-essential pkg-config libssl-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libasound2-dev libdbus-1-dev

pnpm install
./scripts/verify-all.sh
pnpm dev
```

## Acknowledgments & License

Inspired by [MeiloX](https://github.com/MeiloX/MeiloX), [Mei](https://github.com/ljyh223/Mei), [MeloX](https://github.com/youshen2/MeloX), [Glasmio](https://github.com/NEORUAA/Glasmio), and [amll-ttml-db](https://github.com/Steve-xmh/amll-ttml-db). See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

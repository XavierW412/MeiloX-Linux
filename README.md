<div align="center">

# [MeiloX-Linux](https://github.com/XavierW412/MeiloX-Linux)

### 一个精仿 Apple Music Liquid Glass 风格的多音源 Linux / 跨平台桌面音乐客户端

![Ubuntu / Linux](https://img.shields.io/badge/Linux-Ubuntu%2024.04%2B%20%7C%20Wayland%2FX11-E95420?logo=ubuntu&logoColor=white)
![Cross Platform](https://img.shields.io/badge/Desktop-Linux%20%7C%20macOS%20%7C%20Windows-555555)
![Rust + Tauri v2](https://img.shields.io/badge/Core-Rust%20%2B%20Tauri%20v2-DEA584?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/License-GPLv3-orange)
![Status](https://img.shields.io/badge/Development-Active-brightgreen)

</div>

---

Language: **中文** | [English](./README_en-US.md)

## 项目简介

**MeiloX-Linux** 是开源项目 [MeiloX](https://github.com/MeiloX/MeiloX)（Android 版）的桌面端移植与原生架构演进项目，面向 **Ubuntu / Linux 桌面环境（优先适配 GNOME / Wayland）**，同时支持扩展至 macOS 与 Windows。

项目采用 **纯 Rust 无头核心引擎（Headless Core） + Tauri v2 轻量桌面壳层** 构建，致力于在极低的内存与 CPU 占用下，将 iOS 26/27 与 macOS 风格的 **Apple Music Liquid Glass** 视觉体验、动态专辑流体背景、逐字卡拉 OK 歌词与完整的多音源插件生态带到 Linux 桌面。

项目特色：

- **极致轻量的桌面架构**：基于 Rust 原生音频解码（PipeWire / ALSA）与系统原生 WebView（WebKitGTK 4.1），无 Electron / Chromium 冗余进程，后台播放低占用；
- **Apple Music Liquid Glass 桌面美学**：悬浮毛玻璃侧边栏、底部悬浮胶囊 MiniPlayer、WebGL2 动态专辑流体背景与 60fps 景深逐字歌词；
- **兼容 MeiloX 多音源插件生态**：原生实现 `.meisource` API 1 / API 2 QuickJS 隔离沙箱规范，支持对接 [MeiloX Source Registry](https://github.com/MeiloX/MeiloX-Source-Registry) 插件市场及自定义音源；
- **原生 Linux 桌面深度集成**：支持 MPRIS2 D-Bus（GNOME 顶栏媒体卡片、锁屏控制、键盘多媒体键）、系统托盘、自动跟随系统深浅色主题与桌面悬浮歌词；
- **完全开源且 AI-Native 工程规范**：零闭源二进制依赖与受版权限制字体，遵循规范驱动开发（SDD）、强类型契约与全自动验证流水线。

> MeiloX-Linux 是非官方的个人开源项目，不隶属于各音源服务商或 Apple；项目本身不内置任何受版权保护的音频资源，音乐内容及相关版权归其权利人所有。

## 功能概览

- **多音源与插件生态**
  - 内置不可移除的 `local` 本地音乐源（支持扫描 FLAC / ALAC / MP3 / AAC / OGG / WAV 标签与内嵌封面）；
  - 兼容 `.meisource` API 1 / API 2 隔离插件规范（QuickJS 沙箱、域名白名单、独立 WebView 网页登录与扫码登录）；
  - 规划对接 [MeiloX Source Registry](https://github.com/MeiloX/MeiloX-Source-Registry) 插件市场，支持按用户顺序自动切换播放音源及 LX / MusicFree 兼容脚本导入。
- **高保真音频与播放管理**
  - 纯 Rust 音频管线，支持无损播放、无缝切歌、队列快照持久化、随机/循环播放与定时停止；
  - 规划支持 10 段参量均衡器、AutoMix 平滑过渡、边下边播分源缓存与离线下载管理。
- **独立逐字歌词体系**
  - 歌词系统独立于内容浏览源，支持 `TTML`（[amll-ttml-db](https://github.com/Steve-xmh/amll-ttml-db)）、`YRC`、`QRC` 与 `LRC` 解析；
  - 支持逐字高亮动效、原文 + 翻译 + 罗马音三轨对齐、间奏呼吸动效与桌面悬浮歌词窗口。
- **桌面端原生体验**
  - MPRIS2 D-Bus 系统媒体控制、全局快捷键、系统托盘最小化后台运行；
  - 浅色 / 深色 / 跟随系统主题、减弱透明度（Reduce Transparency）无障碍模式与后台省电自动挂起 Shader 渲染。

> 项目仍在持续迭代中，各阶段进度与验收状态详见 [路线图与里程碑](docs/roadmap/milestones.md)。

## 项目架构

核心业务完全沉淀在无 UI 依赖的 Rust Workspace Crates 中，桌面端仅作为轻量交互壳层，天然支持多端复用：

```text
apps/desktop (Tauri v2 + React 19 + TS + Tailwind v4 + WebGL2)
  └── tauri-specta 强类型 IPC 契约 & meilox-art:// 二进制封面流
        └── crates/meilox-core        顶层业务编排 (SourceRouter / PlaybackResolver / Queue)
              ├── crates/meilox-model     跨层强类型领域模型 (TrackRef / PlaylistRef / Feed)
              ├── crates/meilox-plugin    .meisource API 1/2 QuickJS 沙箱与插件市场
              ├── crates/meilox-audio     纯 Rust 音频解码、PipeWire/ALSA 输出、EQ 与缓存
              ├── crates/meilox-lyrics    独立多源逐字歌词引擎 (TTML/YRC/QRC/LRC)
              ├── crates/meilox-local     本地曲库扫描与目录热监听
              ├── crates/meilox-storage   SQLite (WAL)、队列快照 v3 与安全凭据库
              └── crates/meilox-platform  Linux MPRIS2 D-Bus / 托盘 / 桌面主题适配
```

更多工程与协议文档：
- [AI 开发交接与执行计划](docs/README.md)（网易云登录、个人音乐库、MeloX Desktop 原版复刻及实机验收）
- [系统架构总览](docs/architecture/system-overview.md)
- [AI 协作与开发规范 (AGENTS.md)](AGENTS.md)
- [架构决策记录 (ADRs)](docs/adr/0001-tech-stack-tauri-rust.md)
- [开发路线图与验收矩阵](docs/roadmap/milestones.md)

## 从源码构建（Ubuntu 24.04 / 26.04）

### 1. 安装系统依赖

```bash
sudo apt update
sudo apt install -y \
  build-essential pkg-config libssl-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libasound2-dev libdbus-1-dev
```

或运行仓库提供的环境检查与引导脚本：

```bash
./scripts/bootstrap-ubuntu.sh
```

### 2. 安装工具链与依赖

需要 Rust `stable`（>= 1.85）、Node.js（>= 20）与 `pnpm`：

```bash
pnpm install
```

### 3. 本地开发与全量验证

```bash
# 运行核心引擎测试、类型检查与插件协议一致性验证
./scripts/verify-all.sh

# 仅启动前端预览
pnpm dev

# 启动带 Rust IPC 的 Tauri 桌面开发模式
pnpm dev:tauri

# 构建 Linux .deb 与 .AppImage 安装包
./scripts/package-linux.sh
```

## 开源致谢

MeiloX-Linux 的产品方向、插件规范、视觉语言与歌词体验深受以下优秀开源项目启发，谨向原作者与所有贡献者致谢：

- [MeiloX](https://github.com/MeiloX/MeiloX)：上游 Android 版本、多音源 `.meisource` 插件架构与规范；
- [Mei](https://github.com/ljyh223/Mei)：上游基础音乐客户端理念；
- [MeloX](https://github.com/youshen2/MeloX) 的 MeloXDesktop 是 Linux 客户端的桌面界面与交互复刻基准。
- [Glasmio](https://github.com/NEORUAA/Glasmio)：Apple Liquid Glass 材质与弹簧动效设计参考；
- [amll-ttml-db](https://github.com/Steve-xmh/amll-ttml-db)：高质量逐字歌词数据与格式规范；
- [Tauri](https://github.com/tauri-apps/tauri)、[QuickJS](https://bellard.org/quickjs/) 与 [Symphonia](https://github.com/pdeljanov/Symphonia)：轻量级跨平台桌面、脚本沙箱与纯 Rust 音频解码基石。

## 许可证与第三方声明

- MeiloX-Linux 主体代码以 [GNU General Public License v3.0](LICENSE) 开源发布。
- 本仓库**不包含**任何闭源厂商动态库（`.so`）、私密协议密钥资产或受版权限制的商用字体；所有第三方开源组件与测试夹具的归属说明详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
- 参与贡献请阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [AGENTS.md](AGENTS.md)；安全漏洞报告请参考 [SECURITY.md](SECURITY.md)。

## 免责声明

本项目仅用于技术学习、架构研究与个人合法使用。用户通过第三方插件或音源访问任何在线服务时，应严格遵守当地法律法规、相关服务条款及版权要求。项目维护者不对第三方插件的行为、服务可用性或音频内容版权承担责任。

<div align="center">

**Made with Rust & Tauri v2 ♥ MeiloX-Linux**

</div>

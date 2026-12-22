# Liquid Glass Design System Specification

> 历史设计稿。现行页面、布局指标、主题和验收方法见 [MeloX Desktop 原版复刻规格](melox-desktop.md)。下方 248 px 侧栏、58 px 底栏等旧指标不再用于验收。

MeiloX-Linux adapts Apple Music (iPadOS / macOS / iOS 26–27) Liquid Glass principles to Linux & cross-platform desktops.

## Surface Tokens

- **Light Mode Glass**: `rgba(255, 255, 255, 0.64)`, `backdrop-filter: blur(28px) saturate(185%)`, hairline specular border `rgba(255, 255, 255, 0.72)`, ambient drop shadow `0 12px 32px rgba(0, 0, 0, 0.08)`.
- **Dark Mode Glass**: `rgba(28, 28, 32, 0.62)`, `backdrop-filter: blur(32px) saturate(180%)`, hairline specular border `rgba(255, 255, 255, 0.14)`, ambient drop shadow `0 18px 42px rgba(0, 0, 0, 0.42)`.
- **Reduce Transparency Mode**: Replaces backdrop blur with clean opaque surfaces (`#f5f5f7` Light / `#161618` Dark) for accessibility and ultra-low GPU overhead.
- **Accent Color**: Apple Music signature crimson `#fa2d48` (light) / `#ff375f` (dark).

## Layout Geometry

- **Floating Glass Sidebar**: 248px expanded / collapsible, rounded outer corners (`20px`), persistent search pill, main destinations (`首页`, `发现`, `媒体库`, `设置`), and collapsible Library tree (`歌曲`, `歌单`, `专辑`, `播客`, `下载`, `本地音乐`). Content scrolls smoothly beneath the translucent sidebar.
- **Floating Bottom MiniPlayer Capsule**: Centered pill (`height: 58px`, `border-radius: 9999px`) floating `18px` above the bottom edge with transport controls, artwork, title/artist, quick menu, lyrics toggle, and queue toggle.
- **Fullscreen Split Player**:
  - Background: WebGL2 fluid 4-color mesh gradient sampled from active album cover (paused automatically when minimized/hidden).
  - Left pane: Rounded album art (`16px` radius, gentle scale `0.94` when paused / `1.0` with soft elevation when playing), title/artist/favorite/menu, liquid scrubber with quality pill (`无损` / `Hi-Res`), playback & volume controls.
  - Right pane: 60fps word-by-word karaoke lyrics with active-syllable highlight/lift, translation + romanization sub-lines, interlude breathing dots (`•••`), and distance-based depth blur on inactive lines.

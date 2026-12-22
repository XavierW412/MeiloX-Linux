# System Architecture Overview

> 下图描述目标分层。现有实现差距见[源码索引](../references.md)，登录、媒体库、IPC 和播放并发的实施约定见[账号与播放架构](account-playback.md)。

## Layered Topology

MeiloX-Linux enforces a strict two-tier separation:

1. **Headless Core (`crates/*`)**: 100% platform-agnostic Rust crates owning domain models, `.meisource` plugin execution, audio decoding/DSP/output, lyric parsing, SQLite storage, local library indexing, and OS media integration.
2. **Desktop Presentation Shell (`apps/desktop`)**: Tauri v2 shell + React 19 / TypeScript / Tailwind v4 / WebGL2 Liquid Glass UI.

```text
+-------------------------------------------------------------------+
|  apps/desktop (React 19 + TS + Tailwind v4 + WebGL2 Shaders)      |
|    - GlassSidebar / Floating MiniPlayer / Fullscreen Mesh Player  |
|    - 60fps Word-by-Word Karaoke Lyrics / Source Marketplace UI    |
+-------------------------------------------------------------------+
         | Typed IPC (tauri-specta)        ^ Binary stream (meilox-art://)
         v                                 |
+-------------------------------------------------------------------+
|  apps/desktop/src-tauri (Thin Tauri v2 Adapter)                   |
|    - Command handlers, Event bus bridge, Isolated WebView windows |
+-------------------------------------------------------------------+
         |
         v
+-------------------------------------------------------------------+
|  crates/meilox-core (AppFacade / SourceRouter / PlaybackResolver) |
+-------+-------------+-------------+---------------+---------------+
        |             |             |               |
        v             v             v               v
  meilox-plugin  meilox-audio  meilox-lyrics  meilox-storage
  (QuickJS API   (Symphonia +  (TTML/YRC/     (SQLite WAL +
   1/2 Sandbox)   PipeWire)     QRC/LRC)       Secret Vault)
        |                                           |
        v                                           v
  meilox-local (lofty scanner)              meilox-platform (MPRIS2)
```

## Key Data & Control Flows

- **Catalog & Search**: UI dispatches intent -> `SourceRouter` verifies provider capabilities & revision gate -> `meilox-plugin` executes isolated QuickJS call -> bounded HTTPS network request -> typed `Page<SourceItem>` returned to UI.
- **Playback Resolution**: `PlaybackResolver` separates content provenance (`TrackRef`) from audio resolution (`AudioResource`), supporting ordered source fallback without rewriting the track's canonical identity.
- **Artwork Delivery**: Covers are cached on disk under bounded LRU budgets and served to the WebView over a custom streaming URI protocol (`meilox-art://`) — never as Base64 strings inside JSON IPC payloads.
- **Lyrics Independence**: `meilox-lyrics` resolves and aligns word-by-word lyrics independently of the active browse/content provider.

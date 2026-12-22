# ADR-0001: Rust Headless Core + Tauri v2 Desktop Shell

- **Status**: Accepted
- **Date**: 2026-12-22

## Context

MeiloX-Linux targets Ubuntu/Linux (GNOME/Wayland) first while remaining portable to macOS and Windows. It must simultaneously satisfy:
1. Apple Music iOS 26/27 Liquid Glass visual fidelity (backdrop blur, WebGL2 fluid album mesh gradients, 60fps word-by-word karaoke lyrics).
2. Low memory and CPU usage (no bundled Electron/Chromium runtime).
3. Native compatibility with `.meisource` QuickJS plugins, including isolated WebView login (`web.auth`).
4. High velocity and strong static guarantees for AI-driven development.

## Decision

Adopt a **Cargo Workspace of pure-Rust headless crates (`crates/*`)** paired with a **Tauri v2** desktop shell (`apps/desktop` using React 19, TypeScript, Tailwind CSS v4, and WebGL2).

## Consequences

- **Positive**: ~3–5x lower memory footprint and ~10x smaller installers than Electron; native `WebKitGTK 4.1` on Ubuntu; native isolated WebViews for plugin `web.auth`; full cross-platform desktop packaging; 100% reusable core engine for any future GTK4/GPUI/CLI/Web shell.
- **Mitigations**: Keep `apps/desktop/src-tauri` razor-thin; pause WebGL2 animations when the window is occluded or minimized; stream artwork over a custom URI protocol to keep WebView heap lean.

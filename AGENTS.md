# AGENTS.md — AI Engineering Charter for MeiloX-Linux

This repository is designed for **100% AI-native, spec-driven development**. Every agent working in this workspace must follow these rules strictly.

> **Active Handoff Entrypoint**: Start at [`docs/README.md`](docs/README.md) and execute tasks in dependency order from [`docs/roadmap/delivery.md`](docs/roadmap/delivery.md). Functional parity follows Android `MeiloX/MeiloX` + official NetEase `.meisource`, while desktop UI/UX replicates upstream [`youshen2/MeloX` (`MeloXDesktop`)](docs/specs/melox-desktop.md) (superseding the legacy `design-system-liquid-glass.md` layout).

## 1. Architectural Invariants (Non-Negotiable)

1. **Headless Core Separation**: All domain models, playback logic, audio decoding, QuickJS plugin execution, SQLite persistence, lyric parsing, and Linux platform hooks MUST live inside `crates/*` with **zero dependency on Tauri, React, or DOM APIs**.
2. **Thin UI Shell**: `apps/desktop/src-tauri` is strictly an adapter layer (IPC commands, event forwarding, custom `meilox-art://` streaming protocol, isolated WebView windows, tray/lyrics windows). Do not place business logic in `src-tauri` or React components.
3. **Single Source of Truth**: Playback state, active queue, position, volume, source revisions, and library state are owned by `crates/meilox-core`. Frontend stores (`apps/desktop/src/stores`) mirror Rust state via typed events and dispatch user intents.
4. **Opaque Typed Identities**: Track, album, artist, playlist, and account IDs are always `(provider_id: String, content_id: String)` opaque strings. Never coerce or hash external IDs into numeric IDs.
5. **Plugin Sandbox Safety**: Plugins in `crates/meilox-plugin` must obey `.meisource` API 1/2 limits (≤ 32 MiB heap, ≤ 1 MiB stack, ≤ 3s eval timeout, ≤ 4 HTTP hops, HTTPS:443 domain allowlist only, no raw filesystem/OS access).
6. **Clean Open-Source Hygiene**: Never commit proprietary vendor binaries (`.so`, `.dll`, `.dat`), closed-source SDK blobs, user credentials/cookies, or copyrighted commercial font files (e.g., `SF Pro` `.ttf`).
7. **Resource Efficiency**: Never serialize artwork or audio bytes as Base64 across IPC for normal playback/browsing. Stream artwork via custom URI protocol and decode audio directly in Rust. Pause/throttle WebGL2 fluid animations when the window is hidden or minimized.

## 2. Repository Map

- `docs/README.md` — Active AI development handoff entrypoint, priority rules, and starter prompt.
- `docs/references.md` — Current dirty-worktree baseline and pinned upstream source index (`MeiloX`, `MeiloX-Netease-Source`, `MeloXDesktop`, `Melodia`).
- `docs/architecture/` — System topology (`system-overview.md`) and target account/library/IPC/playback lifecycle (`account-playback.md`).
- `docs/adr/` — Architecture Decision Records; add a new ADR before introducing major dependencies or changing core boundaries.
- `docs/specs/` — Executable specifications: `melox-desktop.md` (active `MeloXDesktop` UI replication spec), `netease-session.md`, `netease-product.md`, `netease-inventory.md`, `source-plugin-api-v2.md`, and archived `design-system-liquid-glass.md`.
- `docs/roadmap/` — Phased delivery plan (`delivery.md`: `R1`–`R3`, `B00`–`G10`), executable verification matrix (`verification-matrix.md`), and milestone status (`milestones.md`).
- `crates/meilox-model` — Shared domain DTOs & error codes (`serde` + `specta`).
- `crates/meilox-storage` — SQLite WAL repository, queue snapshot v3, encrypted secret vault, artwork LRU cache.
- `crates/meilox-plugin` — QuickJS `.meisource` API 1/2 runtime, network policy, `netease.transport` codec, registry client.
- `crates/meilox-local` — Local filesystem scanner (`lofty`) and watcher (`notify`).
- `crates/meilox-audio` — Pure Rust playback engine (`symphonia`, `rubato`, `cpal`/PipeWire), EQ, cache, downloads.
- `crates/meilox-lyrics` — Independent TTML/YRC/QRC/LRC parser and word-timing aligner.
- `crates/meilox-platform` — Linux MPRIS2 D-Bus, GNOME portal theme, secret service.
- `crates/meilox-core` — Top-level `AppFacade`, `SourceRouter`, `PlaybackResolver`, `QueueManager`.
- `apps/desktop` — Tauri v2 + React 19 + TypeScript + Tailwind v4 Liquid Glass desktop client.
- `fixtures/` — Deterministic test assets (`offline-mock.meisource`, sample lyrics, audio tones).

## 3. Standard Commands & Verification Gate

Before concluding any implementation task or creating a commit, run:

```bash
./scripts/verify-all.sh
```

Individual checks:
- Rust format & lint: `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings`
- Rust unit & conformance tests: `cargo test --workspace`
- Frontend typecheck, lint & tests: `pnpm --filter @meilox/desktop typecheck && pnpm --filter @meilox/desktop test`
- Frontend production build: `pnpm --filter @meilox/desktop build`

## 4. Git & Commit Standards

- Follow **Conventional Commits**: `<type>(<scope>): <subject>` (e.g., `feat(plugin): implement API 1/2 manifest validator`, `fix(audio): prevent underrun on seek`, `docs(adr): add ADR-0001 tech stack`).
- Allowed types: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`.
- Keep commits atomic, focused, and always passing `./scripts/verify-all.sh`.
- Never force-push `main`, never commit `.env` or personal cookies, and never skip hooks (`--no-verify`).

## 5. Testing Standards for AI Agents

- **Core crates**: Every new parser, policy validator, codec, or state machine must include unit tests covering happy paths, malformed inputs, boundary limits, and security rejections.
- **Plugin compatibility**: Always verify `.meisource` runtime changes against `fixtures/plugins/offline-mock.meisource`.
- **UI**: Every core component and store should have Vitest coverage; visual changes must verify both Light & Dark modes and Reduced Transparency mode.
